/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Automatic Reference Counting (ARC) runtime entry points (iOS 5+).
//!
//! Part of iPain, not of upstream touchHLE.
//!
//! Resources:
//! - Clang's [ARC runtime support](https://clang.llvm.org/docs/AutomaticReferenceCounting.html#runtime-support)

use super::{
    autorelease, id, msg, msg_class, nil, release, retain, Class, ClassHostObject, ObjC, IMP, SEL,
};
use crate::abi::CallFromHost;
use crate::dyld::{export_c_func, FunctionExports};
use crate::mem::{ConstPtr, GuestISize, Mem, MutPtr, MutVoidPtr, Ptr};
use crate::Environment;
use std::collections::{HashMap, HashSet};

type NSUInteger = u32;

/// ARC-related state, part of [super::ObjC].
#[derive(Default)]
pub(super) struct State {
    /// Maps from an object to the locations of all `__weak` variables that
    /// refer to it.
    weak_refs: HashMap<id, HashSet<MutPtr<id>>>,
    /// Maps from the location of a `__weak` variable to the object.
    weak_slots: HashMap<MutPtr<id>, id>,
    /// Objects currently being deallocated whose guest memory needs to outlive
    /// the `dealloc` method, because `.cxx_destruct` must run afterwards.
    pub(super) deferred_free: HashSet<id>,
    /// New objects with C++ members that haven't been constructed yet.
    unconstructed: HashSet<id>,
    associations: HashMap<id, HashMap<u32, (id, u32)>>,
}

impl ObjC {
    /// Set every `__weak` variable referring to `object` to [nil].
    fn clear_weak_refs(&mut self, object: id, mem: &mut Mem) {
        let Some(slots) = self.arc.weak_refs.remove(&object) else {
            return;
        };
        for slot in slots {
            self.arc.weak_slots.remove(&slot);
            mem.write(slot, nil);
        }
    }

    fn unregister_weak(&mut self, slot: MutPtr<id>) {
        if let Some(old) = self.arc.weak_slots.remove(&slot) {
            if let Some(slots) = self.arc.weak_refs.get_mut(&old) {
                slots.remove(&slot);
                if slots.is_empty() {
                    self.arc.weak_refs.remove(&old);
                }
            }
        }
    }

    fn register_weak(&mut self, slot: MutPtr<id>, object: id, mem: &Mem) {
        // Blocks can't be zeroed. Swift takes care of its own objects, see
        // objc_destructInstance.
        let is_tracked = |objc: &Self| {
            objc.objects.contains_key(&object) || {
                let class = ObjC::read_isa(object, mem);
                objc.get_host_object(class)
                    .and_then(|class| class.as_any().downcast_ref())
                    .is_some_and(|class: &ClassHostObject| !class.name.contains("Block"))
            }
        };
        if object != nil && is_tracked(self) {
            self.arc.weak_slots.insert(slot, object);
            self.arc.weak_refs.entry(object).or_default().insert(slot);
        }
    }

    /// Collect the `.cxx_destruct` methods that need to run for an object, most
    /// derived class first.
    fn destructors_for(&self, object: id, mem: &Mem) -> Vec<(IMP, SEL)> {
        self.cxx_methods(".cxx_destruct", ObjC::read_isa(object, mem))
    }

    /// Remember that a new object has C++ members, see [construct_cxx_members].
    pub(super) fn note_new_object(&mut self, object: id, class: Class) {
        // Most objects are of the emulator's own classes.
        if !self.cxx_methods(".cxx_construct", class).is_empty() {
            self.arc.unconstructed.insert(object);
        }
    }

    /// Get the methods with this name of a class and all its superclasses. The
    /// compiler makes them for classes with members that need it.
    fn cxx_methods(&self, name: &str, class: Class) -> Vec<(IMP, SEL)> {
        let Some(sel) = self.lookup_selector(name) else {
            return Vec::new();
        };
        let mut res = Vec::new();
        let mut class = class;
        while class != nil {
            let Some(&ClassHostObject {
                superclass,
                ref methods,
                ..
            }) = self
                .get_host_object(class)
                .and_then(|host_obj| host_obj.as_any().downcast_ref())
            else {
                break;
            };
            if let Some(imp @ IMP::Guest(_)) = methods.get(&sel) {
                res.push((imp.clone(), sel));
            }
            class = superclass;
        }
        res
    }
}

/// If an object is new, call the constructors of the C++ objects that are part
/// of it. This is the counterpart of `.cxx_destruct`. It can't happen as part of
/// [ObjC::alloc_object], because that can't call the app.
pub fn construct_cxx_members(env: &mut Environment, object: id) -> id {
    if object == nil || !env.objc.arc.unconstructed.remove(&object) {
        return object;
    }
    let class = ObjC::read_isa(object, &env.mem);
    let constructors = env.objc.cxx_methods(".cxx_construct", class);
    // Superclasses first
    for (imp, sel) in constructors.into_iter().rev() {
        let IMP::Guest(guest_imp) = imp else {
            unreachable!()
        };
        let _: id = guest_imp.call_from_host(env, (object, sel));
    }
    object
}

/// Clear weak references to an object, and release what's associated with it.
pub(super) fn forget_object(env: &mut Environment, object: id) {
    env.objc.clear_weak_refs(object, &mut env.mem);
    env.objc.arc.unconstructed.remove(&object);
    if let Some(associated) = env.objc.arc.associations.remove(&object) {
        for (value, policy) in associated.into_values() {
            if policy != OBJC_ASSOCIATION_ASSIGN {
                release(env, value);
            }
        }
    }
}

/// Called by `-[NSObject release]` once the reference count has hit zero.
pub fn begin_dealloc(env: &mut Environment, object: id) {
    crate::modern::object_will_dealloc(env, object);
    forget_object(env, object);

    let destructors = env.objc.destructors_for(object, &env.mem);
    if destructors.is_empty() {
        () = msg![env; object dealloc];
        return;
    }

    env.objc.arc.deferred_free.insert(object);
    () = msg![env; object dealloc];
    for (imp, sel) in destructors {
        let IMP::Guest(guest_imp) = imp else {
            unreachable!()
        };
        () = guest_imp.call_from_host(env, (object, sel));
    }
    // If the object is still in the set, `dealloc` never got as far as
    // `-[NSObject dealloc]` (the app forgot to call super). Don't free it then.
    if env.objc.arc.deferred_free.remove(&object) {
        log!("Warning: dealloc for {:?} did not reach NSObject", object);
    } else {
        env.mem.free(object.cast());
    }
}

/// Retain that is safe to use from ARC'd code for any kind of object.
fn objc_retain(env: &mut Environment, object: id) -> id {
    retain(env, object)
}
fn objc_release(env: &mut Environment, object: id) {
    release(env, object)
}
fn objc_autorelease(env: &mut Environment, object: id) -> id {
    autorelease(env, object)
}
fn objc_retainAutorelease(env: &mut Environment, object: id) -> id {
    retain(env, object);
    autorelease(env, object)
}
fn objc_retainAutoreleaseReturnValue(env: &mut Environment, object: id) -> id {
    objc_retainAutorelease(env, object)
}
fn objc_autoreleaseReturnValue(env: &mut Environment, object: id) -> id {
    autorelease(env, object)
}
fn objc_retainAutoreleasedReturnValue(env: &mut Environment, object: id) -> id {
    retain(env, object)
}
fn objc_unsafeClaimAutoreleasedReturnValue(_env: &mut Environment, object: id) -> id {
    object
}

fn objc_storeStrong(env: &mut Environment, slot: MutPtr<id>, object: id) {
    let old = env.mem.read(slot);
    if old == object {
        return;
    }
    retain(env, object);
    env.mem.write(slot, object);
    release(env, old);
}

fn objc_autoreleasePoolPush(env: &mut Environment) -> id {
    msg_class![env; NSAutoreleasePool new]
}
fn objc_autoreleasePoolPop(env: &mut Environment, pool: id) {
    release(env, pool)
}

// Weak references

fn objc_initWeak(env: &mut Environment, slot: MutPtr<id>, object: id) -> id {
    // The slot is uninitialized memory at this point, but it may have been used
    // by a weak variable that was never destroyed (e.g. longjmp).
    env.objc.unregister_weak(slot);
    env.mem.write(slot, object);
    env.objc.register_weak(slot, object, &env.mem);
    object
}
fn objc_storeWeak(env: &mut Environment, slot: MutPtr<id>, object: id) -> id {
    objc_initWeak(env, slot, object)
}
fn objc_destroyWeak(env: &mut Environment, slot: MutPtr<id>) {
    env.objc.unregister_weak(slot);
}
fn objc_loadWeakRetained(env: &mut Environment, slot: MutPtr<id>) -> id {
    let object = env.mem.read(slot);
    retain(env, object)
}
fn objc_loadWeak(env: &mut Environment, slot: MutPtr<id>) -> id {
    let object = objc_loadWeakRetained(env, slot);
    autorelease(env, object)
}
fn objc_copyWeak(env: &mut Environment, to: MutPtr<id>, from: MutPtr<id>) {
    let object = env.mem.read(from);
    objc_initWeak(env, to, object);
}
fn objc_moveWeak(env: &mut Environment, to: MutPtr<id>, from: MutPtr<id>) {
    objc_copyWeak(env, to, from);
    objc_destroyWeak(env, from);
}

// Property setters specialized by newer compilers

fn set_property(env: &mut Environment, this: id, value: id, offset: GuestISize, copy: bool) {
    assert!(offset >= 4);
    let slot: MutPtr<id> = Ptr::from_bits(this.to_bits().checked_add_signed(offset).unwrap());
    let new = if value == nil {
        nil
    } else if copy {
        let zone: MutVoidPtr = Ptr::null();
        msg![env; value copyWithZone:zone]
    } else {
        retain(env, value)
    };
    let old = env.mem.read(slot);
    env.mem.write(slot, new);
    release(env, old);
}
fn objc_setProperty_atomic(
    env: &mut Environment,
    this: id,
    _cmd: SEL,
    value: id,
    offset: GuestISize,
) {
    set_property(env, this, value, offset, false)
}
fn objc_setProperty_nonatomic(
    env: &mut Environment,
    this: id,
    _cmd: SEL,
    value: id,
    offset: GuestISize,
) {
    set_property(env, this, value, offset, false)
}
fn objc_setProperty_atomic_copy(
    env: &mut Environment,
    this: id,
    _cmd: SEL,
    value: id,
    offset: GuestISize,
) {
    set_property(env, this, value, offset, true)
}
fn objc_setProperty_nonatomic_copy(
    env: &mut Environment,
    this: id,
    _cmd: SEL,
    value: id,
    offset: GuestISize,
) {
    set_property(env, this, value, offset, true)
}

// Allocation fast paths

fn objc_alloc(env: &mut Environment, class: Class) -> id {
    msg![env; class alloc]
}
fn objc_allocWithZone(env: &mut Environment, class: Class) -> id {
    let zone: MutVoidPtr = Ptr::null();
    let object: id = msg![env; class allocWithZone:zone];
    construct_cxx_members(env, object)
}
fn objc_alloc_init(env: &mut Environment, class: Class) -> id {
    let object: id = msg![env; class alloc];
    msg![env; object init]
}
fn objc_opt_new(env: &mut Environment, class: Class) -> id {
    msg![env; class new]
}
fn objc_opt_class(env: &mut Environment, object: id) -> Class {
    if object == nil {
        return nil;
    }
    msg![env; object class]
}
fn objc_opt_self(_env: &mut Environment, object: id) -> id {
    object
}
fn objc_opt_isKindOfClass(env: &mut Environment, object: id, class: Class) -> bool {
    object != nil && msg![env; object isKindOfClass:class]
}
fn objc_opt_respondsToSelector(env: &mut Environment, object: id, sel: SEL) -> bool {
    object != nil && msg![env; object respondsToSelector:sel]
}

// Associated objects

const OBJC_ASSOCIATION_ASSIGN: u32 = 0;
const OBJC_ASSOCIATION_COPY_NONATOMIC: u32 = 3;
const OBJC_ASSOCIATION_COPY: u32 = 0o1403;

fn objc_setAssociatedObject(
    env: &mut Environment,
    object: id,
    key: MutVoidPtr,
    value: id,
    policy: NSUInteger,
) {
    if object == nil {
        return;
    }
    let value = match policy {
        _ if value == nil => nil,
        OBJC_ASSOCIATION_ASSIGN => value,
        OBJC_ASSOCIATION_COPY_NONATOMIC | OBJC_ASSOCIATION_COPY => msg![env; value copy],
        _ => retain(env, value),
    };
    let table = env.objc.arc.associations.entry(object).or_default();
    let old = if value == nil {
        table.remove(&key.to_bits())
    } else {
        table.insert(key.to_bits(), (value, policy))
    };
    if let Some((old, old_policy)) = old {
        if old_policy != OBJC_ASSOCIATION_ASSIGN {
            release(env, old);
        }
    }
}
fn objc_getAssociatedObject(env: &mut Environment, object: id, key: MutVoidPtr) -> id {
    env.objc
        .arc
        .associations
        .get(&object)
        .and_then(|table| table.get(&key.to_bits()))
        .map_or(nil, |&(value, _)| value)
}

// Introspection

fn is_class(env: &Environment, object: id) -> bool {
    env.objc
        .get_host_object(object)
        .is_some_and(|host_obj| host_obj.as_any().is::<ClassHostObject>())
}
fn object_isClass(env: &mut Environment, object: id) -> bool {
    object != nil && is_class(env, object)
}
fn class_getName(env: &mut Environment, class: Class) -> ConstPtr<u8> {
    let name = if class == nil {
        "nil".to_string()
    } else {
        env.objc
            .try_get_class_name(class)
            .unwrap_or("?")
            .to_string()
    };
    if let Some(&cached) = env.objc.class_name_cstrs.get(&name) {
        return cached;
    }
    let ptr = env.mem.alloc_and_write_cstr(name.as_bytes()).cast_const();
    env.objc.class_name_cstrs.insert(name, ptr);
    ptr
}
fn object_getClassName(env: &mut Environment, object: id) -> ConstPtr<u8> {
    let class = super::object_getClass(env, object);
    class_getName(env, class)
}
fn class_isMetaClass(env: &mut Environment, class: Class) -> bool {
    class != nil
        && env
            .objc
            .get_host_object(class)
            .and_then(|host_obj| host_obj.as_any().downcast_ref::<ClassHostObject>())
            .is_some_and(|class| class.is_metaclass)
}
fn class_respondsToSelector(env: &mut Environment, class: Class, sel: SEL) -> bool {
    class != nil && env.objc.class_has_method(class, sel)
}
fn sel_getName(_env: &mut Environment, sel: SEL) -> ConstPtr<u8> {
    sel.to_ptr()
}
fn sel_isEqual(_env: &mut Environment, a: SEL, b: SEL) -> bool {
    a == b
}

fn objc_enumerationMutation(_env: &mut Environment, object: id) {
    panic!("Collection {object:?} was mutated while being enumerated");
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(objc_retain(_)),
    export_c_func!(objc_release(_)),
    export_c_func!(objc_autorelease(_)),
    export_c_func!(objc_retainAutorelease(_)),
    export_c_func!(objc_retainAutoreleaseReturnValue(_)),
    export_c_func!(objc_autoreleaseReturnValue(_)),
    export_c_func!(objc_retainAutoreleasedReturnValue(_)),
    export_c_func!(objc_unsafeClaimAutoreleasedReturnValue(_)),
    export_c_func!(objc_storeStrong(_, _)),
    export_c_func!(objc_autoreleasePoolPush()),
    export_c_func!(objc_autoreleasePoolPop(_)),
    export_c_func!(objc_initWeak(_, _)),
    export_c_func!(objc_storeWeak(_, _)),
    export_c_func!(objc_destroyWeak(_)),
    export_c_func!(objc_loadWeakRetained(_)),
    export_c_func!(objc_loadWeak(_)),
    export_c_func!(objc_copyWeak(_, _)),
    export_c_func!(objc_moveWeak(_, _)),
    export_c_func!(objc_setProperty_atomic(_, _, _, _)),
    export_c_func!(objc_setProperty_nonatomic(_, _, _, _)),
    export_c_func!(objc_setProperty_atomic_copy(_, _, _, _)),
    export_c_func!(objc_setProperty_nonatomic_copy(_, _, _, _)),
    export_c_func!(objc_alloc(_)),
    export_c_func!(objc_allocWithZone(_)),
    export_c_func!(objc_alloc_init(_)),
    export_c_func!(objc_opt_new(_)),
    export_c_func!(objc_opt_class(_)),
    export_c_func!(objc_opt_self(_)),
    export_c_func!(objc_opt_isKindOfClass(_, _)),
    export_c_func!(objc_opt_respondsToSelector(_, _)),
    export_c_func!(objc_setAssociatedObject(_, _, _, _)),
    export_c_func!(objc_getAssociatedObject(_, _)),
    export_c_func!(object_isClass(_)),
    export_c_func!(object_getClassName(_)),
    export_c_func!(class_getName(_)),
    export_c_func!(class_isMetaClass(_)),
    export_c_func!(class_respondsToSelector(_, _)),
    export_c_func!(sel_getName(_)),
    export_c_func!(sel_isEqual(_, _)),
    export_c_func!(objc_enumerationMutation(_)),
];
