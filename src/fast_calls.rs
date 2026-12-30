/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! A shortcut for small host functions that 64-bit apps call all the time.
//!
//! Part of iPain, not of upstream touchHLE.
//!
//! Normally, a call to a host function stops the CPU emulation, copies all
//! registers, finds the function, and starts everything again. That's a lot of
//! work for a function like `sinf`, and games call such functions many
//! thousands of times per frame. The functions here are called directly from the
//! emulated code instead.
//!
//! They can only do simple things: access memory and look something up. If
//! anything is unusual (a null pointer, an object that has to be deallocated, a
//! method that needs the emulator) they do nothing and return [SLOW], and then
//! the normal host function gets called. They must never panic, because there's
//! generated code between them and the code that could handle it.

use crate::environment::mutex::MutexState;
use crate::environment::ThreadId;
use crate::libc::pthread::mutex::MAGIC_MUTEX;
use crate::mem::{Mem, Ptr};
use crate::native_code::{Memory, NativeCode};
use crate::objc::ObjC;
use std::sync::atomic::{AtomicU32, Ordering};

/// What the CPU emulation knows about the rest of the emulator while it runs.
#[repr(C)]
pub struct Context {
    /// The [kind_of] each host function, by SVC ID.
    kinds: *const u8,
    kind_count: u32,
    /// System calls below this address were written by the app itself.
    code_end: u32,
    memory: *mut u8,
    /// Accesses below this address are errors.
    null_size: u32,
    thread: u32,
    objc: *mut ObjC,
    native_code: *const NativeCode,
    mem: *mut Mem,
    mutexes: *mut MutexState,
    /// The result of `pthread_self`, or 0 if it isn't known yet
    thread_object: u32,
}

impl Context {
    pub fn new(
        kinds: &[u8],
        code_end: u32,
        mem: &mut Mem,
        thread: ThreadId,
        thread_object: u32,
        objc: &mut ObjC,
        native_code: &NativeCode,
        mutexes: &mut MutexState,
    ) -> Context {
        Context {
            kinds: kinds.as_ptr(),
            kind_count: kinds.len() as u32,
            code_end,
            // SAFETY: The CPU emulation accesses it anyway.
            memory: unsafe { mem.direct_memory_access_ptr() }.cast(),
            null_size: mem.null_segment_size(),
            thread: thread as u32,
            objc,
            native_code,
            mem,
            mutexes,
            thread_object,
        }
    }
}

/// The registers that the functions here use.
#[repr(C)]
pub struct Registers {
    x: [u64; 3],
    lr: u64,
    /// The lower halves of `v0` and `v1`
    v: [u64; 2],
    pc: u64,
}

const SLOW: u32 = 0;
/// The function has been called, and there's no result.
const DONE: u32 = 1;
/// The new values of `x0`, `v0` or `pc` should be used.
const X0: u32 = DONE | 2;
const V0: u32 = DONE | 4;
const PC: u32 = DONE | 8;
/// All registers that can contain a result should be zero.
const ZERO: u32 = DONE | 16;

macro_rules! kinds {
    ($($name:ident = $symbol:literal,)*) => {
        #[allow(non_camel_case_types, clippy::upper_case_acronyms)]
        #[derive(Clone, Copy, PartialEq)]
        #[repr(u8)]
        enum Kind { None, $($name,)* }
        const KINDS: &[(&str, Kind)] = &[$(($symbol, Kind::$name),)*];
    };
}
kinds! {
    MsgSend = "_objc_msgSend",
    Retain = "_objc_retain",
    Release = "_objc_release",
    RetainAutoreleasedReturnValue = "_objc_retainAutoreleasedReturnValue",
    UnsafeClaim = "_objc_unsafeClaimAutoreleasedReturnValue",
    AutoreleaseReturnValue = "_objc_autoreleaseReturnValue",
    RetainAutoreleaseReturnValue = "_objc_retainAutoreleaseReturnValue",
    StoreStrong = "_objc_storeStrong",
    PoolPush = "_objc_autoreleasePoolPush",
    PoolPop = "_objc_autoreleasePoolPop",
    Memcpy = "_memcpy",
    Memmove = "_memmove",
    Memset = "_memset",
    Bzero = "_bzero",
    Memcmp = "_memcmp",
    Strlen = "_strlen",
    Strcmp = "_strcmp",
    Strchr = "_strchr",
    MutexLock = "_pthread_mutex_lock",
    MutexUnlock = "_pthread_mutex_unlock",
    ThreadSelf = "_pthread_self",
    Malloc = "_malloc",
    MallocSize = "_malloc_size",
    AlignedMalloc = "_posix_memalign",
    Free = "_free",
    AtomicAdd = "_OSAtomicAdd32",
    AtomicAddBarrier = "_OSAtomicAdd32Barrier",
    AtomicSwap = "_OSAtomicCompareAndSwap32",
    AtomicSwapBarrier = "_OSAtomicCompareAndSwap32Barrier",
    AtomicSwapIntBarrier = "_OSAtomicCompareAndSwapIntBarrier",
    MemoryBarrier = "_OSMemoryBarrier",
    OnceF = "_dispatch_once_f",
    Once = "_dispatch_once",
    AvailabilityCheck = "__availability_version_check",
    Sinf = "_sinf",
    Cosf = "_cosf",
    Tanf = "_tanf",
    Asinf = "_asinf",
    Acosf = "_acosf",
    Atanf = "_atanf",
    Atan2f = "_atan2f",
    Expf = "_expf",
    Exp2f = "_exp2f",
    Logf = "_logf",
    Log2f = "_log2f",
    Log10f = "_log10f",
    Powf = "_powf",
    Fmodf = "_fmodf",
    Modff = "_modff",
    Sqrtf = "_sqrtf",
    Floorf = "_floorf",
    Ceilf = "_ceilf",
    Sin = "_sin",
    Cos = "_cos",
    Tan = "_tan",
    Atan2 = "_atan2",
    Exp = "_exp",
    Log = "_log",
    Pow = "_pow",
    Fmod = "_fmod",
    Sqrt = "_sqrt",
    Floor = "_floor",
    Ceil = "_ceil",
}

/// Which of the functions here can be used for a symbol. 0 means none.
pub fn kind_of(symbol: &str) -> u8 {
    KINDS
        .iter()
        .find(|(name, _)| *name == symbol)
        .map_or(Kind::None, |&(_, kind)| kind) as u8
}

/// The version of iOS, the way `_availability_version_check` compares it. 0
/// means that it isn't known yet.
pub static IOS_VERSION: AtomicU32 = AtomicU32::new(0);

/// A cache for the methods of Objective-C classes. This is part of [ObjC], which
/// clears it whenever a class changes.
pub struct MethodCache {
    entries: Box<[CacheEntry]>,
    epoch: u32,
}
#[derive(Clone, Copy, Default)]
struct CacheEntry {
    class: u32,
    selector: u32,
    epoch: u32,
    value: u32,
}

/// Values in [MethodCache] that aren't the address of a method: `retain` and
/// `release` as implemented by `NSObject`, or something else.
pub const PLAIN_RETAIN: u32 = 1;
pub const PLAIN_RELEASE: u32 = 2;
/// Used instead of a selector for whether a class counts references like
/// `NSObject`. The value is [PLAIN_RETAIN] or [CUSTOM].
pub const REFCOUNTING: u32 = 1;
pub const CUSTOM: u32 = 3;
const LAST_SPECIAL_VALUE: u32 = CUSTOM;

impl MethodCache {
    const SIZE: usize = 8192;

    pub fn new() -> MethodCache {
        MethodCache {
            entries: vec![CacheEntry::default(); Self::SIZE].into(),
            epoch: 1,
        }
    }
    pub fn clear(&mut self) {
        self.epoch = self.epoch.wrapping_add(1);
        if self.epoch == 0 {
            self.entries.fill(CacheEntry::default());
            self.epoch = 1;
        }
    }
    #[inline(always)]
    fn index(class: u32, selector: u32) -> usize {
        let hash = (class >> 3).wrapping_mul(0x9e37_79b1) ^ selector.wrapping_mul(0x85eb_ca77);
        (hash >> 16) as usize % Self::SIZE
    }
    #[inline(always)]
    pub fn get(&self, class: u32, selector: u32) -> Option<u32> {
        let entry = &self.entries[Self::index(class, selector)];
        (entry.class == class && entry.selector == selector && entry.epoch == self.epoch)
            .then_some(entry.value)
    }
    pub fn insert(&mut self, class: u32, selector: u32, value: u32) {
        self.entries[Self::index(class, selector)] = CacheEntry {
            class,
            selector,
            epoch: self.epoch,
            value,
        };
    }
}

/// `mov x29, x29`. This is how a caller tells `objc_autoreleaseReturnValue` that
/// it's going to use `objc_retainAutoreleasedReturnValue` or
/// `objc_unsafeClaimAutoreleasedReturnValue` right away.
const HANDOFF_MARKER: u32 = 0xaa1d_03fd;

impl Context {
    /// Get the host's address for some of the guest's memory.
    #[inline(always)]
    fn pointer(&self, address: u64, size: u64) -> Option<*mut u8> {
        let low = address as u32;
        // Addresses of 64-bit apps always start with 1, see [crate::abi64].
        if address >> 32 != 1 || low < self.null_size || u64::from(low) + size > 1 << 32 {
            return None;
        }
        Some(unsafe { self.memory.add(low as usize) })
    }
    #[inline(always)]
    fn read<T: Copy>(&self, address: u64) -> Option<T> {
        let pointer = self.pointer(address, size_of::<T>() as u64)?;
        Some(unsafe { pointer.cast::<T>().read_unaligned() })
    }
    #[inline(always)]
    fn write<T: Copy>(&self, address: u64, value: T) -> Option<()> {
        let pointer = self.pointer(address, size_of::<T>() as u64)?;
        unsafe { pointer.cast::<T>().write_unaligned(value) };
        Some(())
    }
    /// The bytes from an address to the end of the memory
    fn bytes_from(&self, address: u64) -> Option<&[u8]> {
        let pointer = self.pointer(address, 1)?;
        let size = (1 << 32) - (address as u32 as usize);
        Some(unsafe { std::slice::from_raw_parts(pointer, size) })
    }
    #[allow(clippy::mut_from_ref)]
    #[inline(always)]
    fn objc(&self) -> &mut ObjC {
        // SAFETY: Nothing else uses it while the CPU emulation runs.
        unsafe { &mut *self.objc }
    }

    #[allow(clippy::mut_from_ref)]
    #[inline(always)]
    fn mem(&self) -> &mut Mem {
        // SAFETY: Nothing else uses it while the CPU emulation runs.
        unsafe { &mut *self.mem }
    }
    #[allow(clippy::mut_from_ref)]
    #[inline(always)]
    fn mutexes(&self) -> &mut MutexState {
        // SAFETY: Nothing else uses it while the CPU emulation runs.
        unsafe { &mut *self.mutexes }
    }

    #[inline(always)]
    fn is_plain(&self, object: u64) -> bool {
        self.read::<u64>(object).is_some_and(|isa| {
            self.objc().method_cache.get(isa as u32, REFCOUNTING) == Some(PLAIN_RETAIN)
        })
    }
    #[inline(always)]
    fn retain(&self, object: u64) -> Option<()> {
        if object as u32 == 0 {
            return Some(());
        }
        (self.is_plain(object) && self.objc().fast_retain(object as u32)).then_some(())
    }
    #[inline(always)]
    fn release(&self, object: u64) -> Option<()> {
        if object as u32 == 0 {
            return Some(());
        }
        (self.is_plain(object) && self.objc().fast_release(object as u32)).then_some(())
    }
    /// Whether a function that returns an object can pass it on to the caller
    /// directly, instead of using an autorelease pool.
    fn hand_off(&self, registers: &Registers) -> Option<()> {
        if registers.x[0] as u32 == 0 || self.read::<u32>(registers.lr)? != HANDOFF_MARKER {
            return None;
        }
        self.objc().threads.get_mut(self.thread as usize)?.handoff = true;
        Some(())
    }

    #[inline(always)]
    fn call(&self, kind: Kind, registers: &mut Registers) -> Option<u32> {
        let [a, b, c] = registers.x;
        let (f, g) = (
            f32::from_bits(registers.v[0] as u32),
            f32::from_bits(registers.v[1] as u32),
        );
        let (d, e) = (
            f64::from_bits(registers.v[0]),
            f64::from_bits(registers.v[1]),
        );
        let float = match kind {
            Kind::None => return None,
            Kind::MsgSend => {
                if a as u32 == 0 {
                    return Some(ZERO);
                }
                let isa = self.read::<u64>(a)? as u32;
                let value = self.objc().method_cache.get(isa, b as u32)?;
                if value > LAST_SPECIAL_VALUE {
                    registers.pc = 1 << 32 | u64::from(value);
                    return Some(PC);
                }
                match value {
                    PLAIN_RETAIN => self.objc().fast_retain(a as u32).then_some(DONE)?,
                    PLAIN_RELEASE => self.objc().fast_release(a as u32).then_some(DONE)?,
                    _ => return None,
                };
                return Some(DONE);
            }
            Kind::Retain => {
                self.retain(a)?;
                return Some(DONE);
            }
            Kind::Release => {
                self.release(a)?;
                return Some(DONE);
            }
            Kind::RetainAutoreleasedReturnValue => {
                let thread = self.objc().threads.get_mut(self.thread as usize)?;
                if !std::mem::take(&mut thread.handoff) {
                    self.retain(a)?;
                }
                return Some(DONE);
            }
            Kind::UnsafeClaim => {
                let thread = self.objc().threads.get_mut(self.thread as usize)?;
                if thread.handoff {
                    self.release(a)?;
                    thread.handoff = false;
                }
                return Some(DONE);
            }
            Kind::AutoreleaseReturnValue => {
                self.hand_off(registers)?;
                return Some(DONE);
            }
            Kind::RetainAutoreleaseReturnValue => {
                if !self.is_plain(a) {
                    return None;
                }
                self.hand_off(registers)?;
                // This can't fail, that has just been checked.
                self.retain(a);
                return Some(DONE);
            }
            Kind::StoreStrong => {
                let old = self.read::<u64>(a)?;
                if old as u32 == b as u32 {
                    return Some(DONE);
                }
                if b as u32 != 0 && !self.is_plain(b) {
                    return None;
                }
                // Releasing can fail, so it has to be first.
                self.release(old)?;
                self.retain(b);
                self.write(a, b);
                return Some(DONE);
            }
            Kind::PoolPush => {
                let token = self.objc().fast_pool_push(self.thread as usize)?;
                registers.x[0] = 1 << 32 | u64::from(token);
                return Some(X0);
            }
            Kind::PoolPop => {
                return self
                    .objc()
                    .fast_pool_pop(self.thread as usize, a as u32)
                    .then_some(DONE)
            }
            Kind::Memcpy | Kind::Memmove => {
                if c != 0 {
                    let (to, from) = (self.pointer(a, c)?, self.pointer(b, c)?);
                    // Some apps use memcpy for things that overlap.
                    unsafe { std::ptr::copy(from, to, c as usize) };
                }
                return Some(DONE);
            }
            Kind::Memset | Kind::Bzero => {
                let (value, size) = if kind == Kind::Bzero {
                    (0, b)
                } else {
                    (b as u8, c)
                };
                if size != 0 {
                    unsafe { self.pointer(a, size)?.write_bytes(value, size as usize) };
                }
                return Some(DONE);
            }
            Kind::Memcmp => {
                let mut res = 0;
                if c != 0 {
                    let (a, b) = (self.pointer(a, c)?, self.pointer(b, c)?);
                    let (a, b) = unsafe {
                        (
                            std::slice::from_raw_parts(a, c as usize),
                            std::slice::from_raw_parts(b, c as usize),
                        )
                    };
                    res = a.cmp(b) as i32;
                }
                registers.x[0] = u64::from(res as u32);
                return Some(X0);
            }
            Kind::Strlen => {
                let length = self.bytes_from(a)?.iter().position(|&byte| byte == 0)?;
                registers.x[0] = length as u64;
                return Some(X0);
            }
            Kind::Strcmp => {
                let (a, b) = (self.bytes_from(a)?, self.bytes_from(b)?);
                let mut pairs = a.iter().zip(b);
                let (a, b) = pairs.find(|&(&a, &b)| a != b || a == 0)?;
                registers.x[0] = u64::from(a.cmp(b) as i32 as u32);
                return Some(X0);
            }
            Kind::Strchr => {
                let bytes = self.bytes_from(a)?;
                let index = bytes.iter().position(|&c| c == b as u8 || c == 0)?;
                registers.x[0] = if bytes[index] == b as u8 {
                    a + index as u64
                } else {
                    0
                };
                return Some(X0);
            }
            Kind::MutexLock | Kind::MutexUnlock => {
                if self.read::<u32>(a)? != MAGIC_MUTEX {
                    return None;
                }
                let id = self.read::<u64>(a + 4)?;
                let (mutexes, thread) = (self.mutexes(), self.thread as ThreadId);
                let is_done = if kind == Kind::MutexLock {
                    mutexes.fast_lock(id, thread)
                } else {
                    mutexes.fast_unlock(id, thread)
                };
                registers.x[0] = 0;
                return is_done.then_some(X0);
            }
            Kind::ThreadSelf => {
                if self.thread_object == 0 {
                    return None;
                }
                registers.x[0] = 1 << 32 | u64::from(self.thread_object);
                return Some(X0);
            }
            Kind::Malloc => {
                let size = u32::try_from(a).ok()?;
                registers.x[0] = 1 << 32 | u64::from(self.mem().fast_alloc(size)?);
                return Some(X0);
            }
            Kind::AlignedMalloc => {
                self.pointer(a, 8)?;
                if b > 16 {
                    return None;
                }
                let address = self.mem().fast_alloc(u32::try_from(c).ok()?)?;
                self.write(a, 1 << 32 | u64::from(address));
                registers.x[0] = 0;
                return Some(X0);
            }
            Kind::MallocSize => {
                registers.x[0] = self.mem().fast_malloc_size(a as u32)?.into();
                return Some(X0);
            }
            Kind::Free => {
                if a as u32 == 0 {
                    return Some(DONE);
                }
                // Apps shouldn't do this with objects, but some do.
                if self
                    .objc()
                    .get_host_object(Ptr::from_bits(a as u32))
                    .is_some()
                {
                    return None;
                }
                self.mem().fast_free(a as u32)?;
                return Some(DONE);
            }
            Kind::AtomicAdd | Kind::AtomicAddBarrier => {
                let new = self.read::<u32>(b)?.wrapping_add(a as u32);
                self.write(b, new)?;
                registers.x[0] = u64::from(new);
                return Some(X0);
            }
            Kind::AtomicSwap | Kind::AtomicSwapBarrier | Kind::AtomicSwapIntBarrier => {
                let is_same = self.read::<u32>(c)? == a as u32;
                if is_same {
                    self.write(c, b as u32)?;
                }
                registers.x[0] = u64::from(is_same);
                return Some(X0);
            }
            Kind::MemoryBarrier => return Some(DONE),
            // This is the value once it's done, see [crate::libc::dispatch].
            Kind::OnceF | Kind::Once => return (self.read::<i32>(a)? == !0).then_some(DONE),
            Kind::AvailabilityCheck => {
                const PLATFORM_IOS: u32 = 2;
                let version = IOS_VERSION.load(Ordering::Relaxed);
                if version == 0 || a as u32 != 1 || self.read::<u32>(b)? != PLATFORM_IOS {
                    return None;
                }
                registers.x[0] = u64::from(self.read::<u32>(b + 4)? <= version);
                return Some(X0);
            }
            Kind::Sinf => f.sin(),
            Kind::Cosf => f.cos(),
            Kind::Tanf => f.tan(),
            Kind::Asinf => f.asin(),
            Kind::Acosf => f.acos(),
            Kind::Atanf => f.atan(),
            Kind::Atan2f => f.atan2(g),
            Kind::Expf => f.exp(),
            Kind::Exp2f => f.exp2(),
            Kind::Logf => f.ln(),
            Kind::Log2f => f.log2(),
            Kind::Log10f => f.log10(),
            Kind::Powf => f.powf(g),
            Kind::Fmodf => f % g,
            Kind::Modff => {
                self.write(a, f.trunc())?;
                f - f.trunc()
            }
            Kind::Sqrtf => f.sqrt(),
            Kind::Floorf => f.floor(),
            Kind::Ceilf => f.ceil(),
            _ => {
                let double = match kind {
                    Kind::Sin => d.sin(),
                    Kind::Cos => d.cos(),
                    Kind::Tan => d.tan(),
                    Kind::Atan2 => d.atan2(e),
                    Kind::Exp => d.exp(),
                    Kind::Log => d.ln(),
                    Kind::Pow => d.powf(e),
                    Kind::Fmod => d % e,
                    Kind::Sqrt => d.sqrt(),
                    Kind::Floor => d.floor(),
                    Kind::Ceil => d.ceil(),
                    _ => return None,
                };
                registers.v[0] = double.to_bits();
                return Some(V0);
            }
        };
        registers.v[0] = u64::from(float.to_bits());
        Some(V0)
    }
}

/// Called by the CPU emulation.
#[no_mangle]
extern "C" fn touchHLE_fast_call(context: &Context, kind: u8, registers: &mut Registers) -> u32 {
    // SAFETY: It's from [kind_of].
    let kind: Kind = unsafe { std::mem::transmute(kind) };
    context.call(kind, registers).unwrap_or(SLOW)
}

/// Called by the CPU emulation for the functions in [crate::native_code].
#[no_mangle]
extern "C" fn touchHLE_native_call(context: &Context, svc: u32, x: &mut [u64; 8]) -> u64 {
    // SAFETY: Nothing changes it while the CPU emulation runs.
    let native_code = unsafe { &*context.native_code };
    native_code.call(&Memory::new(context.memory, context.null_size), svc, x)
}

/// A fast hash for the addresses of objects. They are never controlled by
/// somebody who would want to slow the emulator down.
#[derive(Default, Clone, Copy)]
pub struct AddressHasher(u64);
impl std::hash::Hasher for AddressHasher {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.write_u32(byte.into());
        }
    }
    fn write_u32(&mut self, value: u32) {
        self.write_u64(value.into());
    }
    fn write_u64(&mut self, value: u64) {
        // The upper bits are the best ones, but the lower ones are used too.
        let hash = (self.0.rotate_left(5) ^ value).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        self.0 = hash ^ (hash >> 32);
    }
}
pub type AddressMap<K, V> =
    std::collections::HashMap<K, V, std::hash::BuildHasherDefault<AddressHasher>>;
