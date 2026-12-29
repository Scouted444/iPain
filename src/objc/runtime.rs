/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! The parts of the Objective-C runtime's C API that inspect or change classes.
//!
//! Part of iPain, not of upstream touchHLE. Newer apps, game engines and Swift
//! need these. Some of this is only for 64-bit apps.
//!
//! Resources:
//! - [Apple's documentation](https://developer.apple.com/documentation/objectivec/objective-c-runtime)

use super::classes::InitializationStatus;
use super::{id, nil, Class, ClassHostObject, ObjC, IMP, SEL};
use crate::abi::{CallFromHost, GuestFunction};
use crate::abi64::LongUInt;
use crate::dyld::{export_c_func, FunctionExports};
use crate::mem::{ConstPtr, ConstVoidPtr, GuestUSize, Mem, MutPtr, MutVoidPtr, Ptr};
use crate::Environment;
use std::collections::HashMap;

/// `Method` is opaque to apps. Ours has the same layout as in old versions of
/// iOS, just in case: name, type string, implementation.
type Method = MutPtr<ConstVoidPtr>;
/// `Ivar` points at the entry in the app's binary.
type Ivar = ConstPtr<ConstVoidPtr>;
/// Same for `objc_property_t`: name, attributes.
type Property = ConstPtr<ConstPtr<u8>>;
/// And `Protocol*`
type Protocol = ConstPtr<ConstVoidPtr>;

#[derive(Default)]
pub struct State {
    methods: HashMap<(Class, SEL), Method>,
    method_owners: HashMap<Method, (Class, SEL)>,
    host_imps: HashMap<usize, GuestFunction>,
    added_ivars: HashMap<Class, Vec<Ivar>>,
    added_protocols: HashMap<Class, Vec<Protocol>>,
    /// Swift's function for finding classes by name
    class_hook: Option<GuestFunction>,
    /// and for naming classes
    class_namer: Option<GuestFunction>,
}

const TYPE_UNKNOWN: &[u8] = b"@@:";

fn class_object(env: &Environment, class: Class) -> Option<&ClassHostObject> {
    env.objc
        .get_host_object(class)
        .and_then(|object| object.as_any().downcast_ref())
}

/// Address of something in the class data of a class that's part of a binary.
fn class_data_field(env: &Environment, class: Class, index: GuestUSize) -> ConstVoidPtr {
    let in_bin = env.bins.iter().any(|bin| {
        bin.info64.as_ref().is_some_and(|info| {
            (info.load_addr..bin.last_segment_end).contains(&class.to_bits())
        })
    });
    if !in_bin {
        return Ptr::null();
    }
    let data: ConstVoidPtr = env.mem.read(ConstPtr::from_bits(class.to_bits() + 32));
    env.mem
        .read(ConstPtr::from_bits((data.to_bits() & !7) + index))
}
const BASE_PROTOCOLS: GuestUSize = 40;
const IVARS: GuestUSize = 48;
const PROPERTIES: GuestUSize = 64;

/// Entries of a list that starts with their size and count
fn list_entries(mem: &Mem, list: ConstVoidPtr) -> Vec<u32> {
    if list.is_null() {
        return Vec::new();
    }
    let list: ConstPtr<u32> = list.cast();
    let (size, count) = (mem.read(list) & 0xfffc, mem.read(list + 1));
    (0..count).map(|i| list.to_bits() + 8 + i * size).collect()
}

fn protocols_of_list(mem: &Mem, list: ConstVoidPtr) -> Vec<Protocol> {
    if list.is_null() {
        return Vec::new();
    }
    let count: LongUInt = mem.read(list.cast());
    (0..count.0)
        .map(|i| mem.read(ConstPtr::from_bits(list.to_bits() + 8 + i * 8)))
        .collect()
}

/// Make a list the way that `class_copy*List` functions return it.
fn copy_list<T>(env: &mut Environment, items: &[Ptr<T, false>], count: MutPtr<u32>) -> MutVoidPtr {
    copy_addresses(env, items.iter().map(|x| x.to_bits()).collect(), count)
}
fn copy_addresses(env: &mut Environment, items: Vec<u32>, count: MutPtr<u32>) -> MutVoidPtr {
    if !count.is_null() {
        env.mem.write(count, items.len() as u32);
    }
    if items.is_empty() {
        return Ptr::null();
    }
    let list: MutPtr<ConstVoidPtr> = env.mem.calloc((items.len() as u32 + 1) * 8).cast();
    for (i, &item) in items.iter().enumerate() {
        env.mem.write(list + i as u32, Ptr::from_bits(item));
    }
    list.cast_void()
}

// === Methods ===

/// Turn a method implementation into something the app can call.
pub(super) fn imp_to_guest(env: &mut Environment, class: Class, sel: SEL) -> GuestFunction {
    let host_imp: &'static dyn super::methods::HostIMP =
        match env.objc.borrow::<ClassHostObject>(class).methods.get(&sel) {
            Some(IMP::Guest(imp)) => return *imp,
            Some(&IMP::Host(imp)) => imp,
            None => return GuestFunction::from_addr_with_thumb_bit(0),
        };
    let key = (host_imp as *const dyn super::methods::HostIMP).cast::<()>() as usize;
    // Implementations can be zero-sized, so this has to include the class.
    let key = key ^ ((class.to_bits() as usize) << 32) ^ ((sel.address() as usize) << 8);
    if let Some(&function) = env.objc.runtime.host_imps.get(&key) {
        return function;
    }
    let name: &'static str = Box::leak(
        format!(
            "-[{} {}]",
            env.objc.get_class_name(class),
            sel.as_str(&env.mem)
        )
        .into_boxed_str(),
    );
    let function = env
        .dyld
        .create_guest_function(&mut env.mem, name, host_imp);
    env.cpu
        .invalidate_cache_range(function.addr_without_thumb_bit(), 8);
    env.objc.runtime.host_imps.insert(key, function);
    function
}

fn find_method_owner(env: &Environment, mut class: Class, sel: SEL) -> Option<Class> {
    while class != nil {
        let object = class_object(env, class)?;
        if object.methods.contains_key(&sel) {
            return Some(class);
        }
        class = object.superclass;
    }
    None
}

/// Turn the Rust type of a method, like `(bool, (Ptr<objc_object>, SEL, u32))`,
/// into the kind of description that Objective-C methods have.
fn encode_types(name: &str) -> Vec<u8> {
    let mut types = Vec::new();
    let mut depth = 0;
    let mut part = String::new();
    // The parts are the return type and the arguments, at two levels.
    for c in name.chars() {
        match c {
            '<' | '[' => depth += 1,
            '>' | ']' => depth -= 1,
            _ => (),
        }
        if depth == 0 && c == '(' && part.trim().is_empty() {
            part.clear();
            part.push(' ');
            continue;
        }
        if depth == 0 && (c == ',' || c == ')') {
            if !part.trim().is_empty() {
                types.push(std::mem::take(&mut part).trim().to_string());
            } else if c == ')' && types.is_empty() {
                types.push("()".to_string());
            }
            part.clear();
            continue;
        }
        part.push(c);
    }
    let mut encoded = Vec::new();
    for part in types {
        let is_pointer = part.contains("Ptr<");
        let last = part.rsplit("::").next().unwrap_or(&part);
        encoded.extend_from_slice(match last {
            _ if is_pointer && part.contains("objc_object") => {
                if part.matches("Ptr<").count() > 1 {
                    b"^@".as_slice()
                } else {
                    b"@"
                }
            }
            _ if is_pointer => b"^v",
            "()" => b"v",
            "SEL" => b":",
            "bool" => b"B",
            "i8" => b"c",
            "u8" => b"C",
            "i16" => b"s",
            "u16" => b"S",
            // NSInteger is much more common than int.
            "i32" | "i64" => b"q",
            "u32" | "u64" => b"Q",
            "f32" | "f64" => b"d",
            "CGPoint" => b"{CGPoint=dd}",
            "CGSize" => b"{CGSize=dd}",
            "CGRect" => b"{CGRect={CGPoint=dd}{CGSize=dd}}",
            "CGAffineTransform" => b"{CGAffineTransform=dddddd}",
            "UIEdgeInsets" => b"{UIEdgeInsets=dddd}",
            "NSRange" => b"{_NSRange=QQ}",
            "GuestFunction" => b"^?",
            _ => b"^v",
        });
    }
    encoded
}

fn method_for(env: &mut Environment, class: Class, sel: SEL) -> Method {
    if let Some(&method) = env.objc.runtime.methods.get(&(class, sel)) {
        return method;
    }
    let imp = imp_to_guest(env, class, sel);
    let types = class_object(env, class)
        .unwrap()
        .guest_method_signatures
        .get(&sel)
        .copied();
    let types = types.unwrap_or_else(|| {
        let methods = &class_object(env, class).unwrap().methods;
        let types = match methods.get(&sel) {
            Some(IMP::Host(imp)) => encode_types(imp.type_info().1),
            _ => TYPE_UNKNOWN.to_vec(),
        };
        env.mem.alloc_and_write_cstr(&types).cast_const()
    });
    let method: Method = env.mem.calloc(24).cast();
    env.mem.write(method, Ptr::from_bits(sel.address()));
    env.mem.write(method + 1, types.cast_void());
    env.mem.write(method + 2, imp.to_ptr());
    env.objc.runtime.methods.insert((class, sel), method);
    env.objc.runtime.method_owners.insert(method, (class, sel));
    method
}

fn is_real_class(env: &Environment, class: Class) -> bool {
    class != nil && class_object(env, class).is_some()
}

fn class_getInstanceMethod(env: &mut Environment, class: Class, sel: SEL) -> Method {
    match find_method_owner(env, class, sel) {
        Some(owner) => method_for(env, owner, sel),
        None => Ptr::null(),
    }
}
fn class_getClassMethod(env: &mut Environment, class: Class, sel: SEL) -> Method {
    if class == nil {
        return Ptr::null();
    }
    let metaclass = ObjC::read_isa(class, &env.mem);
    class_getInstanceMethod(env, metaclass, sel)
}
fn class_addMethod(
    env: &mut Environment,
    class: Class,
    sel: SEL,
    imp: GuestFunction,
    types: ConstPtr<u8>,
) -> bool {
    if !is_real_class(env, class) {
        return false;
    }
    let object: &mut ClassHostObject = env.objc.borrow_mut(class);
    if object.methods.contains_key(&sel) {
        return false;
    }
    object.methods.insert(sel, IMP::Guest(imp));
    if !types.is_null() {
        object.guest_method_signatures.insert(sel, types);
    }
    true
}
fn set_implementation(env: &mut Environment, class: Class, sel: SEL, imp: GuestFunction) {
    env.objc
        .borrow_mut::<ClassHostObject>(class)
        .methods
        .insert(sel, IMP::Guest(imp));
    if let Some(&method) = env.objc.runtime.methods.get(&(class, sel)) {
        env.mem.write(method + 2, imp.to_ptr());
    }
}
pub(super) fn class_replaceMethod(
    env: &mut Environment,
    class: Class,
    sel: SEL,
    imp: GuestFunction,
    types: ConstPtr<u8>,
) -> GuestFunction {
    if class_addMethod(env, class, sel, imp, types) || !is_real_class(env, class) {
        return GuestFunction::from_addr_with_thumb_bit(0);
    }
    let old = imp_to_guest(env, class, sel);
    set_implementation(env, class, sel, imp);
    old
}
pub(super) fn class_getMethodImplementation(env: &mut Environment, class: Class, sel: SEL) -> GuestFunction {
    match find_method_owner(env, class, sel) {
        Some(owner) => imp_to_guest(env, owner, sel),
        None => env
            .guest_symbol("__objc_msgForward")
            .unwrap_or(GuestFunction::from_addr_with_thumb_bit(0)),
    }
}
fn method_getName(env: &mut Environment, method: Method) -> ConstVoidPtr {
    if method.is_null() {
        return Ptr::null();
    }
    env.mem.read(method)
}
fn method_getTypeEncoding(env: &mut Environment, method: Method) -> ConstVoidPtr {
    if method.is_null() {
        return Ptr::null();
    }
    env.mem.read(method + 1)
}
fn method_getImplementation(env: &mut Environment, method: Method) -> GuestFunction {
    if method.is_null() {
        return GuestFunction::from_addr_with_thumb_bit(0);
    }
    let imp = env.mem.read(method + 2);
    GuestFunction::from_addr_with_thumb_bit(imp.to_bits())
}
fn method_setImplementation(
    env: &mut Environment,
    method: Method,
    imp: GuestFunction,
) -> GuestFunction {
    let old = method_getImplementation(env, method);
    if let Some(&(class, sel)) = env.objc.runtime.method_owners.get(&method) {
        set_implementation(env, class, sel, imp);
    }
    old
}
fn method_exchangeImplementations(env: &mut Environment, a: Method, b: Method) {
    if a.is_null() || b.is_null() {
        return;
    }
    let imp = method_getImplementation(env, b);
    let imp = method_setImplementation(env, a, imp);
    method_setImplementation(env, b, imp);
}
fn class_copyMethodList(env: &mut Environment, class: Class, count: MutPtr<u32>) -> MutVoidPtr {
    let sels: Vec<SEL> = match class_object(env, class) {
        Some(object) => object.methods.keys().copied().collect(),
        None => Vec::new(),
    };
    let methods = sels
        .into_iter()
        .map(|sel| method_for(env, class, sel).to_bits())
        .collect();
    copy_addresses(env, methods, count)
}

// === Instance variables and properties ===

fn ivars_of(env: &Environment, class: Class) -> Vec<Ivar> {
    let list = class_data_field(env, class, IVARS);
    let mut ivars: Vec<Ivar> = list_entries(&env.mem, list)
        .into_iter()
        .map(Ptr::from_bits)
        .collect();
    if let Some(added) = env.objc.runtime.added_ivars.get(&class) {
        ivars.extend(added);
    }
    ivars
}
fn class_copyIvarList(env: &mut Environment, class: Class, count: MutPtr<u32>) -> MutVoidPtr {
    let ivars = if is_real_class(env, class) {
        ivars_of(env, class)
    } else {
        vec![]
    };
    copy_list(env, &ivars, count)
}
fn ivar_getName(env: &mut Environment, ivar: Ivar) -> ConstPtr<u8> {
    if ivar.is_null() {
        return Ptr::null();
    }
    env.mem.read(ivar + 1).cast()
}
fn ivar_getTypeEncoding(env: &mut Environment, ivar: Ivar) -> ConstPtr<u8> {
    if ivar.is_null() {
        return Ptr::null();
    }
    env.mem.read(ivar + 2).cast()
}
fn ivar_getOffset(env: &mut Environment, ivar: Ivar) -> i32 {
    if ivar.is_null() {
        return 0;
    }
    let offset: ConstPtr<u32> = env.mem.read(ivar).cast();
    if offset.is_null() {
        return 0;
    }
    env.mem.read(offset) as i32
}
fn class_getInstanceVariable(env: &mut Environment, class: Class, name: ConstPtr<u8>) -> Ivar {
    let name = env.mem.cstr_at(name).to_vec();
    let mut class = class;
    while is_real_class(env, class) {
        for ivar in ivars_of(env, class) {
            let ivar_name = ivar_getName(env, ivar);
            if !ivar_name.is_null() && env.mem.cstr_at(ivar_name) == name {
                return ivar;
            }
        }
        class = env.objc.get_superclass(class);
    }
    Ptr::null()
}
fn object_getIvar(env: &mut Environment, object: id, ivar: Ivar) -> id {
    if object == nil || ivar.is_null() {
        return nil;
    }
    let offset = ivar_getOffset(env, ivar) as u32;
    env.mem
        .read(ConstPtr::from_bits(object.to_bits() + offset))
}
fn object_setIvar(env: &mut Environment, object: id, ivar: Ivar, value: id) {
    if object == nil || ivar.is_null() {
        return;
    }
    let offset = ivar_getOffset(env, ivar) as u32;
    env.mem
        .write(MutPtr::from_bits(object.to_bits() + offset), value)
}
fn object_getInstanceVariable(
    env: &mut Environment,
    object: id,
    name: ConstPtr<u8>,
    out: MutPtr<id>,
) -> Ivar {
    if object == nil {
        return Ptr::null();
    }
    let class = ObjC::read_isa(object, &env.mem);
    let ivar = class_getInstanceVariable(env, class, name);
    let value = object_getIvar(env, object, ivar);
    if !out.is_null() {
        env.mem.write(out, value);
    }
    ivar
}
fn class_addIvar(
    env: &mut Environment,
    class: Class,
    name: ConstPtr<u8>,
    size: GuestUSize,
    alignment: u8,
    types: ConstPtr<u8>,
) -> bool {
    if !is_real_class(env, class) {
        return false;
    }
    let name_string = env.mem.cstr_at_utf8(name).unwrap_or_default().to_string();
    let object: &mut ClassHostObject = env.objc.borrow_mut(class);
    let offset = object.instance_size.next_multiple_of(1 << alignment);
    object.instance_size = offset + size;
    let offset_ptr = env.mem.alloc_and_write(offset);
    env.objc
        .borrow_mut::<ClassHostObject>(class)
        .ivars
        .insert(name_string, (offset_ptr.cast_const(), alignment.into()));
    let ivar: MutPtr<ConstVoidPtr> = env.mem.calloc(32).cast();
    let name = env.mem.cstr_at(name).to_vec();
    let name = env.mem.alloc_and_write_cstr(&name);
    env.mem.write(ivar, offset_ptr.cast_const().cast_void());
    env.mem.write(ivar + 1, name.cast_const().cast_void());
    env.mem.write(ivar + 2, types.cast_void());
    env.objc
        .runtime
        .added_ivars
        .entry(class)
        .or_default()
        .push(ivar.cast_const());
    true
}
fn class_copyPropertyList(env: &mut Environment, class: Class, count: MutPtr<u32>) -> MutVoidPtr {
    let properties = if is_real_class(env, class) {
        list_entries(&env.mem, class_data_field(env, class, PROPERTIES))
    } else {
        vec![]
    };
    copy_addresses(env, properties, count)
}
pub(super) fn class_getProperty(env: &mut Environment, class: Class, name: ConstPtr<u8>) -> Property {
    let name = env.mem.cstr_at(name).to_vec();
    let mut class = class;
    while is_real_class(env, class) {
        for property in list_entries(&env.mem, class_data_field(env, class, PROPERTIES)) {
            let property: Property = Ptr::from_bits(property);
            if env.mem.cstr_at(env.mem.read(property)) == name {
                return property;
            }
        }
        class = env.objc.get_superclass(class);
    }
    Ptr::null()
}
fn property_getName(env: &mut Environment, property: Property) -> ConstPtr<u8> {
    env.mem.read(property)
}
fn property_getAttributes(env: &mut Environment, property: Property) -> ConstPtr<u8> {
    if property.is_null() {
        return Ptr::null();
    }
    env.mem.read(property + 1)
}

// === Protocols ===

fn protocol_name(env: &Environment, protocol: Protocol) -> Vec<u8> {
    env.mem
        .cstr_at(env.mem.read(protocol + 1).cast::<u8>())
        .to_vec()
}
/// Protocols can exist several times, so comparing pointers isn't enough.
fn protocol_matches(env: &Environment, protocol: Protocol, name: &[u8]) -> bool {
    !protocol.is_null()
        && (protocol_name(env, protocol) == name
            || protocols_of_list(&env.mem, env.mem.read(protocol + 2))
                .into_iter()
                .any(|protocol| protocol_matches(env, protocol, name)))
}
fn class_protocols(env: &Environment, class: Class) -> Vec<Protocol> {
    let mut protocols = protocols_of_list(&env.mem, class_data_field(env, class, BASE_PROTOCOLS));
    if let Some(added) = env.objc.runtime.added_protocols.get(&class) {
        protocols.extend(added);
    }
    protocols
}
/// Categories can add protocols, too.
pub(super) fn add_category_protocols(objc: &mut ObjC, mem: &Mem, class: Class, list: ConstVoidPtr) {
    let protocols = protocols_of_list(mem, list);
    if !protocols.is_empty() {
        objc.runtime
            .added_protocols
            .entry(class)
            .or_default()
            .extend(protocols);
    }
}
/// The emulator's own classes don't say which protocols they conform to, but it
/// follows from their methods. Swift won't use a class as something that can be
/// copied otherwise, for example `NSMutableURLRequest` for its `URLRequest`.
fn conforms_because_of_methods(env: &Environment, class: Class, protocol: &[u8]) -> bool {
    let methods: &[&str] = match protocol {
        b"NSCopying" => &["copyWithZone:"],
        b"NSMutableCopying" => &["mutableCopyWithZone:"],
        b"NSCoding" => &["initWithCoder:", "encodeWithCoder:"],
        b"NSFastEnumeration" => &["countByEnumeratingWithState:objects:count:"],
        _ => return false,
    };
    methods
        .iter()
        .all(|method| env.objc.class_has_method_named(class, method))
}
/// `+[NSObject conformsToProtocol:]`
pub fn conforms_to_protocol(env: &Environment, class: Class, protocol: ConstVoidPtr) -> bool {
    if protocol.is_null() {
        return false;
    }
    let name = protocol_name(env, protocol.cast());
    if is_real_class(env, class) && conforms_because_of_methods(env, class, &name) {
        return true;
    }
    let mut class = class;
    while is_real_class(env, class) {
        if class_protocols(env, class)
            .into_iter()
            .any(|protocol| protocol_matches(env, protocol, &name))
        {
            return true;
        }
        class = env.objc.get_superclass(class);
    }
    false
}
fn class_conformsToProtocol(env: &mut Environment, class: Class, protocol: Protocol) -> bool {
    if protocol.is_null() || !is_real_class(env, class) {
        return false;
    }
    let name = protocol_name(env, protocol);
    class_protocols(env, class)
        .into_iter()
        .any(|protocol| protocol_matches(env, protocol, &name))
        || conforms_because_of_methods(env, class, &name)
}
fn class_addProtocol(env: &mut Environment, class: Class, protocol: Protocol) -> bool {
    if class_conformsToProtocol(env, class, protocol) || protocol.is_null() {
        return false;
    }
    env.objc
        .runtime
        .added_protocols
        .entry(class)
        .or_default()
        .push(protocol);
    true
}
fn class_copyProtocolList(env: &mut Environment, class: Class, count: MutPtr<u32>) -> MutVoidPtr {
    let protocols = if is_real_class(env, class) {
        class_protocols(env, class)
    } else {
        vec![]
    };
    copy_list(env, &protocols, count)
}
fn protocol_getName(env: &mut Environment, protocol: Protocol) -> ConstPtr<u8> {
    if protocol.is_null() {
        return Ptr::null();
    }
    env.mem.read(protocol + 1).cast()
}
fn protocol_conformsToProtocol(env: &mut Environment, a: Protocol, b: Protocol) -> bool {
    !a.is_null() && !b.is_null() && {
        let name = protocol_name(env, b);
        protocol_matches(env, a, &name)
    }
}
fn protocol_isEqual(env: &mut Environment, a: Protocol, b: Protocol) -> bool {
    a == b || (!a.is_null() && !b.is_null() && protocol_name(env, a) == protocol_name(env, b))
}
fn objc_getProtocol(env: &mut Environment, name: ConstPtr<u8>) -> Protocol {
    let name = env.mem.cstr_at(name).to_vec();
    for bin in &env.bins {
        let Some(list) = bin.get_section("__objc_protolist") else {
            continue;
        };
        for i in 0..list.size / 8 {
            let protocol: Protocol = env.mem.read(ConstPtr::from_bits(list.addr + i * 8));
            if protocol_name(env, protocol) == name {
                return protocol;
            }
        }
    }
    Ptr::null()
}

// === Classes and objects ===

pub(super) fn objc_lookUpClass(env: &mut Environment, name: ConstPtr<u8>) -> Class {
    let name = env.mem.cstr_at_utf8(name).unwrap_or_default().to_string();
    look_up_class(env, &name)
}
/// Get a class if it exists.
pub fn look_up_class(env: &mut Environment, name: &str) -> Class {
    if !ObjC::is_class_available(name) && !env.objc.classes.contains_key(name) {
        // Swift can find classes that nobody has used yet.
        let Some(hook) = env.objc.runtime.class_hook else {
            return nil;
        };
        let name = env.mem.alloc_and_write_cstr(name.as_bytes());
        let class: MutPtr<Class> = env.mem.alloc_and_write(nil);
        let found: bool = hook.call_from_host(env, (name, class));
        let class_ptr = class;
        let class = env.mem.read(class_ptr);
        env.mem.free(class_ptr.cast());
        env.mem.free(name.cast());
        return if found { class } else { nil };
    }
    let class = env.objc.link_class(name, false, &mut env.mem);
    if is_real_class(env, class) {
        class
    } else {
        nil
    }
}
fn objc_getMetaClass(env: &mut Environment, name: ConstPtr<u8>) -> Class {
    let class = objc_lookUpClass(env, name);
    if class == nil {
        nil
    } else {
        ObjC::read_isa(class, &env.mem)
    }
}
fn objc_getClassList(env: &mut Environment, buffer: MutPtr<Class>, size: i32) -> i32 {
    let classes = real_classes(env);
    if !buffer.is_null() {
        for (i, &class) in classes.iter().take(size as usize).enumerate() {
            env.mem.write(buffer + i as u32, class);
        }
    }
    classes.len() as i32
}
fn real_classes(env: &Environment) -> Vec<Class> {
    env.objc
        .classes
        .values()
        .copied()
        .filter(|&class| is_real_class(env, class))
        .collect()
}
fn objc_copyClassList(env: &mut Environment, count: MutPtr<u32>) -> MutVoidPtr {
    let classes = real_classes(env).iter().map(|x| x.to_bits()).collect();
    copy_addresses(env, classes, count)
}
fn objc_allocateClassPair(
    env: &mut Environment,
    superclass: Class,
    name: ConstPtr<u8>,
    extra: GuestUSize,
) -> Class {
    if objc_lookUpClass(env, name) != nil {
        return nil;
    }
    let name = env.mem.cstr_at_utf8(name).unwrap_or_default().to_string();
    let ns_object = env.objc.get_known_class("NSObject", &mut env.mem);
    let super_meta = ObjC::read_isa(superclass, &env.mem);
    let root_meta = ObjC::read_isa(ns_object, &env.mem);
    let mut create = |superclass: Class, is_metaclass: bool, isa: Class| {
        let parent: &ClassHostObject = env.objc.borrow(superclass);
        let object = ClassHostObject {
            name: name.clone(),
            is_metaclass,
            superclass,
            methods: Default::default(),
            guest_method_signatures: Default::default(),
            ivars: HashMap::new(),
            instance_start: parent.instance_size,
            instance_size: parent.instance_size,
            is_initialized: InitializationStatus::NotInitialized,
            swift_initializer: None,
        };
        let class: Class = env.mem.calloc(64 + extra).cast();
        env.mem.write(class, super::objc_object { isa });
        env.mem
            .write(MutPtr::from_bits(class.to_bits() + 8), superclass);
        env.objc.register_static_object(class, Box::new(object));
        class
    };
    let metaclass = create(super_meta, true, root_meta);
    create(superclass, false, metaclass)
}
fn objc_registerClassPair(env: &mut Environment, class: Class) {
    let name = env.objc.get_class_name(class).to_string();
    env.objc.classes.insert(name, class);
}
fn objc_disposeClassPair(_env: &mut Environment, _class: Class) {}
fn class_setSuperclass(env: &mut Environment, class: Class, superclass: Class) -> Class {
    let old = std::mem::replace(
        &mut env.objc.borrow_mut::<ClassHostObject>(class).superclass,
        superclass,
    );
    env.mem
        .write(MutPtr::from_bits(class.to_bits() + 8), superclass);
    old
}
fn object_setClass(env: &mut Environment, object: id, class: Class) -> Class {
    if object == nil {
        return nil;
    }
    let old = ObjC::read_isa(object, &env.mem);
    env.mem.write(object, super::objc_object { isa: class });
    old
}
fn class_createInstance(env: &mut Environment, class: Class, extra: GuestUSize) -> id {
    if class == nil {
        return nil;
    }
    // This is what `+[NSObject alloc]` does, regardless of any overrides that
    // the app or Swift have.
    let selector = env
        .objc
        .register_host_selector("allocWithZone:".to_string(), &mut env.mem);
    let mut last = nil;
    let mut metaclass = ObjC::read_isa(class, &env.mem);
    while let Some(object) = class_object(env, metaclass) {
        if matches!(object.methods.get(&selector), Some(IMP::Host(_))) {
            break;
        }
        last = metaclass;
        metaclass = object.superclass;
    }
    env.objc
        .borrow_mut::<ClassHostObject>(class)
        .instance_size += extra;
    let zone = MutVoidPtr::null();
    let object: id = if last == nil {
        super::msg![env; class allocWithZone:zone]
    } else {
        let arguments = env.mem.alloc_and_write(super::objc_super {
            receiver: class,
            class: last,
        });
        let object = super::msg_send_super2(env, (arguments.cast_const(), selector, zone));
        env.mem.free(arguments.cast());
        object
    };
    env.objc
        .borrow_mut::<ClassHostObject>(class)
        .instance_size -= extra;
    super::construct_cxx_members(env, object)
}
fn object_dispose(env: &mut Environment, object: id) -> id {
    if object != nil {
        env.objc.dealloc_object(object, &mut env.mem);
    }
    nil
}
/// Make an object out of some memory that belongs to somebody else.
fn objc_constructInstance(env: &mut Environment, class: Class, memory: MutPtr<super::objc_object>) -> id {
    if class != nil && !memory.is_null() {
        env.mem.write(memory, super::objc_object { isa: class });
        memory
    } else {
        nil
    }
}
/// Get rid of everything that belongs to an object, but not of the object.
fn objc_destructInstance(env: &mut Environment, object: id) -> MutVoidPtr {
    if object != nil {
        super::arc::forget_object(env, object);
    }
    object.cast()
}
fn _objc_rootAutorelease(env: &mut Environment, object: id) -> id {
    if object != nil {
        () = super::msg_class![env; NSAutoreleasePool addObject:object];
    }
    object
}
fn _ipain_set_class_hook(env: &mut Environment, hook: GuestFunction) {
    env.objc.runtime.class_hook = Some(hook);
}
fn _ipain_set_class_namer(env: &mut Environment, hook: GuestFunction) {
    env.objc.runtime.class_namer = Some(hook);
}
pub(super) fn class_namer(env: &Environment) -> Option<GuestFunction> {
    env.objc.runtime.class_namer
}
/// Swift uses this for finding out about everything it needs to know in a
/// library or app. The function gets called with the header of each of them.
fn objc_addLoadImageFunc(env: &mut Environment, function: GuestFunction) {
    let headers: Vec<u32> = env
        .bins
        .iter()
        .filter_map(|bin| Some(bin.info64.as_ref()?.load_addr))
        .collect();
    for header in headers {
        () = function.call_from_host(env, (ConstVoidPtr::from_bits(header),));
    }
}
/// For apps that generate code
fn sys_icache_invalidate(env: &mut Environment, address: MutVoidPtr, size: GuestUSize) {
    env.cpu.invalidate_cache_range(address.to_bits(), size);
}
fn class_getVersion(_env: &mut Environment, _class: Class) -> i32 {
    0
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(sys_icache_invalidate(_, _)),
    export_c_func!(objc_constructInstance(_, _)),
    export_c_func!(objc_destructInstance(_)),
    export_c_func!(_objc_rootAutorelease(_)),
    export_c_func!(objc_addLoadImageFunc(_)),
    export_c_func!(_ipain_set_class_hook(_)),
    export_c_func!(_ipain_set_class_namer(_)),
    export_c_func!(class_getInstanceMethod(_, _)),
    export_c_func!(class_getClassMethod(_, _)),
    export_c_func!(class_addMethod(_, _, _, _)),
    export_c_func!(class_copyMethodList(_, _)),
    export_c_func!(method_getName(_)),
    export_c_func!(method_getTypeEncoding(_)),
    export_c_func!(method_getImplementation(_)),
    export_c_func!(method_setImplementation(_, _)),
    export_c_func!(method_exchangeImplementations(_, _)),
    export_c_func!(class_copyIvarList(_, _)),
    export_c_func!(class_getInstanceVariable(_, _)),
    export_c_func!(class_addIvar(_, _, _, _, _)),
    export_c_func!(ivar_getName(_)),
    export_c_func!(ivar_getTypeEncoding(_)),
    export_c_func!(ivar_getOffset(_)),
    export_c_func!(object_getIvar(_, _)),
    export_c_func!(object_setIvar(_, _, _)),
    export_c_func!(object_getInstanceVariable(_, _, _)),
    export_c_func!(class_copyPropertyList(_, _)),
    export_c_func!(property_getName(_)),
    export_c_func!(property_getAttributes(_)),
    export_c_func!(class_conformsToProtocol(_, _)),
    export_c_func!(class_addProtocol(_, _)),
    export_c_func!(class_copyProtocolList(_, _)),
    export_c_func!(protocol_getName(_)),
    export_c_func!(protocol_conformsToProtocol(_, _)),
    export_c_func!(protocol_isEqual(_, _)),
    export_c_func!(objc_getProtocol(_)),
    export_c_func!(objc_lookUpClass(_)),
    export_c_func!(objc_getMetaClass(_)),
    export_c_func!(objc_getClassList(_, _)),
    export_c_func!(objc_copyClassList(_)),
    export_c_func!(objc_allocateClassPair(_, _, _)),
    export_c_func!(objc_registerClassPair(_)),
    export_c_func!(objc_disposeClassPair(_)),
    export_c_func!(class_setSuperclass(_, _)),
    export_c_func!(object_setClass(_, _)),
    export_c_func!(class_createInstance(_, _)),
    export_c_func!(object_dispose(_)),
    export_c_func!(class_getVersion(_)),
];
