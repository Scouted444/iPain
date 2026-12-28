/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Blocks runtime (iOS 4+).
//!
//! Part of ipasim, not of upstream touchHLE.
//!
//! A block is a guest-memory struct laid out by the compiler. The first field
//! is an `isa` pointer, so blocks double as Objective-C objects, but unlike our
//! other objects they have no host object: they can be created on the stack
//! without the runtime ever being told.
//!
//! Resources:
//! - Clang's [Block Implementation Specification](https://clang.llvm.org/docs/Block-ABI-Apple.html)

use super::{id, nil, objc_classes, release, retain, Class, ClassExports, NSZonePtr};
use crate::abi::{CallFromHost, GuestFunction};
use crate::dyld::{export_c_func, FunctionExports};
use crate::frameworks::foundation::ns_string;
use crate::abi64::ptr_size;
use crate::mem::{guest_size_of, GuestUSize, MutPtr, MutVoidPtr, Ptr, SafeRead};
use crate::Environment;

#[repr(C, packed)]
struct BlockLayout {
    isa: Class,
    flags: u32,
    reserved: u32,
    invoke: GuestFunction,
    descriptor: MutPtr<BlockDescriptor>,
}
unsafe impl SafeRead for BlockLayout {}

#[repr(C, packed)]
struct BlockDescriptor {
    reserved: GuestUSize,
    size: GuestUSize,
    /// Only present if `BLOCK_HAS_COPY_DISPOSE` is set.
    copy: GuestFunction,
    /// Only present if `BLOCK_HAS_COPY_DISPOSE` is set.
    dispose: GuestFunction,
}
unsafe impl SafeRead for BlockDescriptor {}

/// Storage for a `__block` variable.
#[repr(C, packed)]
struct BlockByref {
    isa: MutVoidPtr,
    forwarding: MutPtr<BlockByref>,
    flags: u32,
    size: GuestUSize,
    /// Only present if `BLOCK_HAS_COPY_DISPOSE` is set.
    keep: GuestFunction,
    /// Only present if `BLOCK_HAS_COPY_DISPOSE` is set.
    destroy: GuestFunction,
}
unsafe impl SafeRead for BlockByref {}


const BLOCK_REFCOUNT_MASK: u32 = 0xfffe;
const BLOCK_NEEDS_FREE: u32 = 1 << 24;
const BLOCK_HAS_COPY_DISPOSE: u32 = 1 << 25;
const BLOCK_IS_GLOBAL: u32 = 1 << 28;

const BLOCK_FIELD_IS_OBJECT: i32 = 3;
const BLOCK_FIELD_IS_BLOCK: i32 = 7;
const BLOCK_FIELD_IS_BYREF: i32 = 8;
const BLOCK_FIELD_IS_WEAK: i32 = 16;
const BLOCK_BYREF_CALLER: i32 = 128;

/// Mapping of the data symbols the compiler uses as block `isa`s to classes.
pub fn class_for_symbol(symbol: &str) -> Option<&'static str> {
    match symbol {
        "__NSConcreteStackBlock" => Some("__NSStackBlock__"),
        "__NSConcreteMallocBlock" => Some("__NSMallocBlock__"),
        "__NSConcreteGlobalBlock" => Some("__NSGlobalBlock__"),
        _ => None,
    }
}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation NSBlock: NSObject

- (id)retain { _Block_copy(env, this) }
- (id)copy { _Block_copy(env, this) }
- (id)copyWithZone:(NSZonePtr)_zone { _Block_copy(env, this) }
- (())release { _Block_release(env, this) }
- (())dealloc {}
- (u32)retainCount { 1 }
- (id)description {
    let s = ns_string::from_rust_string(env, format!("<NSBlock: {this:?}>"));
    super::autorelease(env, s)
}

@end

@implementation __NSStackBlock__: NSBlock
// Like Apple's: retaining a stack block is a no-op, only copying moves it.
- (id)retain { this }
- (())release {}
- (id)autorelease { this }
@end

@implementation __NSMallocBlock__: NSBlock
@end

@implementation __NSGlobalBlock__: NSBlock
- (id)retain { this }
- (())release {}
- (id)autorelease { this }
@end

};

fn block_flags_ptr(object: MutVoidPtr) -> MutPtr<u32> {
    Ptr::from_bits(object.to_bits() + ptr_size())
}
fn byref_flags_ptr(object: MutVoidPtr) -> MutPtr<u32> {
    Ptr::from_bits(object.to_bits() + ptr_size() * 2)
}

pub fn _Block_copy(env: &mut Environment, block: id) -> id {
    if block == nil {
        return nil;
    }
    let block_ptr: MutPtr<BlockLayout> = block.cast();
    let BlockLayout {
        flags, descriptor, ..
    } = env.mem.read(block_ptr);

    if flags & BLOCK_NEEDS_FREE != 0 {
        env.mem
            .write(block_flags_ptr(block.cast()), flags + 2);
        return block;
    }
    if flags & BLOCK_IS_GLOBAL != 0 {
        return block;
    }

    // Only the first two fields are certain to exist.
    let size: GuestUSize = env.mem.read(descriptor.cast::<MutVoidPtr>() + 1).to_bits();
    let new: MutVoidPtr = env.mem.alloc(size);
    env.mem.memmove(new, block.cast().cast_const(), size);

    let isa = env.objc.get_known_class("__NSMallocBlock__", &mut env.mem);
    env.mem.write(new.cast::<Class>(), isa);
    env.mem.write(
        block_flags_ptr(new),
        (flags & !BLOCK_REFCOUNT_MASK) | BLOCK_NEEDS_FREE | 2,
    );
    if flags & BLOCK_HAS_COPY_DISPOSE != 0 {
        let copy = env.mem.read(descriptor).copy;
        () = copy.call_from_host(env, (new, block));
    }
    new.cast()
}

pub fn _Block_release(env: &mut Environment, block: id) {
    if block == nil {
        return;
    }
    let block_ptr: MutPtr<BlockLayout> = block.cast();
    let BlockLayout {
        flags, descriptor, ..
    } = env.mem.read(block_ptr);
    if flags & BLOCK_NEEDS_FREE == 0 {
        return;
    }
    let flags = flags - 2;
    env.mem
        .write(block_flags_ptr(block.cast()), flags);
    if flags & BLOCK_REFCOUNT_MASK != 0 {
        return;
    }
    if flags & BLOCK_HAS_COPY_DISPOSE != 0 {
        let dispose = env.mem.read(descriptor).dispose;
        () = dispose.call_from_host(env, (block,));
    }
    env.mem.free(block.cast());
}

fn byref_copy(env: &mut Environment, src: MutPtr<BlockByref>) -> MutPtr<BlockByref> {
    let forwarding: MutPtr<BlockByref> = env.mem.read(src.cast::<MutPtr<BlockByref>>() + 1);
    let flags_at = byref_flags_ptr(forwarding.cast());
    let flags: u32 = env.mem.read(flags_at);
    if flags & BLOCK_NEEDS_FREE != 0 {
        // Already on the heap
        env.mem.write(flags_at, flags + 2);
        return forwarding;
    }

    let size: GuestUSize = env.mem.read(byref_flags_ptr(src.cast()) + 1);
    let new: MutVoidPtr = env.mem.alloc(size);
    env.mem.memmove(new, src.cast().cast_const(), size);
    // One reference for the stack frame, one for the block being copied.
    env.mem.write(
        byref_flags_ptr(new),
        (flags & !BLOCK_REFCOUNT_MASK) | BLOCK_NEEDS_FREE | 4,
    );
    env.mem.write(new.cast::<MutVoidPtr>(), Ptr::null());
    env.mem.write(new.cast::<MutVoidPtr>() + 1, new);
    env.mem.write(src.cast::<MutVoidPtr>() + 1, new);
    if flags & BLOCK_HAS_COPY_DISPOSE != 0 {
        let keep = env.mem.read(src).keep;
        () = keep.call_from_host(env, (new, src.cast::<std::ffi::c_void>()));
    }
    new.cast()
}

fn byref_release(env: &mut Environment, byref: MutPtr<BlockByref>) {
    let byref: MutPtr<BlockByref> = env.mem.read(byref.cast::<MutPtr<BlockByref>>() + 1);
    let flags_at = byref_flags_ptr(byref.cast());
    let flags: u32 = env.mem.read(flags_at);
    if flags & BLOCK_NEEDS_FREE == 0 {
        return;
    }
    let flags = flags - 2;
    env.mem.write(flags_at, flags);
    if flags & BLOCK_REFCOUNT_MASK != 0 {
        return;
    }
    if flags & BLOCK_HAS_COPY_DISPOSE != 0 {
        let destroy = env.mem.read(byref).destroy;
        () = destroy.call_from_host(env, (byref.cast::<std::ffi::c_void>(),));
    }
    env.mem.free(byref.cast());
}

fn _Block_object_assign(
    env: &mut Environment,
    dest: MutPtr<MutVoidPtr>,
    object: MutVoidPtr,
    flags: i32,
) {
    let value = if flags & BLOCK_BYREF_CALLER != 0 {
        object
    } else {
        match flags & !BLOCK_FIELD_IS_WEAK {
            BLOCK_FIELD_IS_OBJECT => retain(env, object.cast()).cast(),
            BLOCK_FIELD_IS_BLOCK => _Block_copy(env, object.cast()).cast(),
            BLOCK_FIELD_IS_BYREF => byref_copy(env, object.cast()).cast(),
            _ => object,
        }
    };
    env.mem.write(dest, value);
}

fn _Block_object_dispose(env: &mut Environment, object: MutVoidPtr, flags: i32) {
    if flags & BLOCK_BYREF_CALLER != 0 || object.is_null() {
        return;
    }
    match flags & !BLOCK_FIELD_IS_WEAK {
        BLOCK_FIELD_IS_OBJECT => release(env, object.cast()),
        BLOCK_FIELD_IS_BLOCK => _Block_release(env, object.cast()),
        BLOCK_FIELD_IS_BYREF => byref_release(env, object.cast()),
        _ => (),
    }
}

fn objc_retainBlock(env: &mut Environment, block: id) -> id {
    _Block_copy(env, block)
}

/// Get the function to call to invoke a block. The first argument must be the
/// block itself.
pub fn invoke_fn(env: &mut Environment, block: id) -> GuestFunction {
    assert!(block != nil, "Attempt to invoke a nil block");
    let block_ptr: MutPtr<BlockLayout> = block.cast();
    env.mem.read(block_ptr).invoke
}

/// Invoke a block that takes no arguments and returns nothing. Does nothing if
/// it is [nil].
pub fn call_block(env: &mut Environment, block: id) {
    if block != nil {
        () = invoke_fn(env, block).call_from_host(env, (block,));
    }
}

const _: () = assert!(guest_size_of::<BlockLayout>() == 20);
const _: () = assert!(guest_size_of::<BlockByref>() == 24);


pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(_Block_copy(_)),
    export_c_func!(_Block_release(_)),
    export_c_func!(_Block_object_assign(_, _, _)),
    export_c_func!(_Block_object_dispose(_, _)),
    export_c_func!(objc_retainBlock(_)),
];
