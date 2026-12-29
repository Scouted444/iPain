/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Objective-C runtime.
//!
//! Apple's [Programming with Objective-C](https://developer.apple.com/library/archive/documentation/Cocoa/Conceptual/ProgrammingWithObjectiveC/Introduction/Introduction.html)
//! is a useful introduction to the language from a user's perspective.
//! There are further resources in the child modules of this module, but they
//! are more implementation-specific.
//!
//! The strategy for this emulator will be to provide our own implementations of
//! an Objective-C runtime and libraries for it (Foundation etc). These
//! implementations will be "host code": Rust code forming part of the emulator,
//! not emulated code. The runtime will need to be able to handle classes that
//! originate from the guest app, classes defined by the host, and sometimes
//! classes that are both (considering Objective-C's support for inheritance,
//! categories and dynamic class editing).

use crate::dyld::{export_c_func, export_c_func_aliased, ConstantExports, FunctionExports, HostConstant, HostDylib};
use crate::objc::messages::ThreadInitializer;
use crate::MutexId;
use crate::fast_calls::AddressMap;
use std::collections::{HashMap, HashSet};

mod arc;
pub mod blocks;
mod classes;
mod messages;
mod methods;
mod objects;
mod properties;
pub mod runtime;
mod selectors;
mod synchronization;

pub use arc::{begin_dealloc, construct_cxx_members, create_pending_pools};
pub use classes::{objc_classes, objc_getClass, Class, ClassExports, ClassTemplate};
pub use messages::{
    autorelease, msg, msg_class, msg_send, msg_send_no_initialize, msg_send_no_type_checking,
    msg_send_super2, msg_super, objc_super, release, retain,
};
pub use methods::{is_cgfloat, HostIMP, MethodImp, IMP};
pub use objects::{
    id, impl_HostObject_with_superclass, nil, AnyHostObject, HostObject, TrivialHostObject,
};
pub use properties::todo_objc_setter;
pub use selectors::{selector, SEL};

use classes::{
    class_getInstanceSize, class_getMethodImplementation, class_getProperty, class_getSuperclass,
    class_replaceMethod, objc_readClassPair, _objc_realizeClassFromSwift, ClassHostObject, FakeClass, UnimplementedClass,
};
pub(crate) use messages::objc_msgSend;
use messages::{app_msgSend, app_msgSendSuper, app_msgSendSuper2, app_msgSend_stret, MsgSendSignature, MsgSendSuperSignature};
use methods::method_list_t;
use objects::{objc_object, object_getClass, HostObjectEntry};
use properties::{ivar_list_t, objc_copyStruct, objc_getProperty, objc_setProperty};
use selectors::sel_registerName;
use synchronization::{objc_sync_enter, objc_sync_exit};

/// Typedef for `NSZone *`. This is a [fossil type] found in the signature of
/// `allocWithZone:` and similar methods. Its value is always ignored.
///
/// [fossil type]: https://en.wiktionary.org/wiki/fossil_word
pub type NSZonePtr = crate::mem::MutVoidPtr;

/// See [ObjC::load_methods].
pub(crate) struct LoadMethod {
    pub class: Class,
    pub function: crate::abi::GuestFunction,
    pub is_category: bool,
}

/// Main type holding Objective-C runtime state.
pub struct ObjC {
    /// Known selectors (interned method name strings).
    selectors: HashMap<String, SEL>,

    /// Mapping of known (guest) object pointers to their host objects.
    ///
    /// If an object isn't in this map, we will consider it not to exist.
    objects: AddressMap<id, HostObjectEntry>,

    /// Known classes.
    ///
    /// Look at the `isa` to get the metaclass for a class.
    classes: HashMap<String, Class>,

    /// Categories of classes that aren't registered yet.
    pending_categories: HashMap<Class, Vec<crate::mem::ConstVoidPtr>>,

    /// Mutexes used in @synchronized blocks (objc_sync_enter/exit).
    sync_mutexes: HashMap<id, MutexId>,

    /// Mutexes for running the +initialize function.
    initializer_threads: HashMap<id, ThreadInitializer>,

    /// Temporary storage for optional type information when sending a message.
    /// Type information isn't part of the `objc_msgSend` ABI, so an alternative
    /// channel is needed.
    message_type_info: Option<(std::any::TypeId, &'static str)>,
    /// Which missing methods a class has been asked to add.
    resolved_methods: HashSet<(Class, SEL)>,
    /// `+load` methods that weren't called yet. A category doesn't replace the
    /// one of its class, all of them get called.
    pub(crate) load_methods: Vec<LoadMethod>,
    /// Whether the message that's about to be sent comes from the app itself.
    message_from_app: bool,

    pub(crate) method_cache: crate::fast_calls::MethodCache,
    /// By thread ID. There are only entries for threads that need it.
    pub(crate) threads: Vec<arc::ThreadState>,

    /// ARC state (weak references etc).
    arc: arc::State,
    runtime: runtime::State,
    /// Cache for `class_getName()`.
    class_name_cstrs: HashMap<String, crate::mem::ConstPtr<u8>>,
}

impl ObjC {
    pub fn new() -> ObjC {
        ObjC {
            selectors: HashMap::new(),
            objects: AddressMap::default(),
            classes: HashMap::new(),
            pending_categories: HashMap::new(),
            sync_mutexes: HashMap::new(),
            initializer_threads: HashMap::new(),
            message_type_info: None,
            message_from_app: false,
            method_cache: crate::fast_calls::MethodCache::new(),
            threads: Vec::new(),
            resolved_methods: HashSet::new(),
            load_methods: Vec::new(),
            arc: Default::default(),
            runtime: Default::default(),
            class_name_cstrs: HashMap::new(),
        }
    }
}

pub const DYLIB: HostDylib = HostDylib {
    path: "/usr/lib/libobjc.A.dylib",
    aliases: &["/usr/lib/libobjc.dylib"],
    class_exports: &[blocks::CLASSES],
    constant_exports: &[CONSTANTS],
    function_exports: &[FUNCTIONS, runtime::FUNCTIONS, arc::FUNCTIONS, blocks::FUNCTIONS],
};

const CONSTANTS: ConstantExports = &[
    // We don't use these in our Objective-C runtime, but exporting useless
    // symbols for these silences the warning about the unhandled relocation,
    // and avoids a linker error for the integration tests.
    ("__objc_empty_vtable", HostConstant::NullPtr),
    ("__objc_empty_cache", HostConstant::NullPtr),
];

const FUNCTIONS: FunctionExports = &[
    export_c_func!(class_getInstanceSize(_)),
    export_c_func!(class_getSuperclass(_)),
    export_c_func!(class_getProperty(_, _)),
    export_c_func!(class_getMethodImplementation(_, _)),
    export_c_func!(class_replaceMethod(_, _, _, _)),
    export_c_func!(objc_readClassPair(_, _)),
    export_c_func!(_objc_realizeClassFromSwift(_, _)),
    export_c_func_aliased!("objc_msgSend", app_msgSend(_, _)),
    export_c_func_aliased!("objc_msgSend_stret", app_msgSend_stret(_, _, _)),
    export_c_func_aliased!("objc_msgSendSuper", app_msgSendSuper(_, _)),
    export_c_func_aliased!("objc_msgSendSuper2", app_msgSendSuper2(_, _)),
    export_c_func!(objc_getClass(_)),
    export_c_func!(objc_getProperty(_, _, _, _)),
    export_c_func!(objc_setProperty(_, _, _, _, _, _)),
    export_c_func!(objc_copyStruct(_, _, _, _, _)),
    export_c_func!(objc_sync_enter(_)),
    export_c_func!(objc_sync_exit(_)),
    export_c_func!(object_getClass(_)),
    export_c_func!(sel_registerName(_)),
];
