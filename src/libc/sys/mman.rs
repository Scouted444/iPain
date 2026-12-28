/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */

use crate::abi::DotDotDot;
use crate::dyld::FunctionExports;
use crate::environment::Environment;
use crate::export_c_func;
use crate::libc::errno::{set_errno, EINVAL, ENOTSUP};
use crate::libc::posix_io;
use crate::libc::posix_io::{off_t, FileDescriptor, SEEK_SET};
use crate::abi64::LongValue;
use crate::mem::VMAllocError;
use crate::mem::{ConstPtr, GuestUSize, MutVoidPtr, PAGE_SIZE_ALIGN_MASK};
use std::collections::HashMap;

#[allow(dead_code)]
const MAP_FILE: i32 = 0x0000;
const MAP_FIXED: i32 = 0x0010;
const MAP_ANON: i32 = 0x1000;

#[derive(Default)]
pub struct State {
    /// Keeping track of `mmap` allocations
    mmap_allocations: HashMap<MutVoidPtr, GuestUSize>,
}

/// For files, our implementation of mmap is really simple:
/// it's just load entirety of file in memory!
fn mmap(
    env: &mut Environment,
    addr: MutVoidPtr,
    len: GuestUSize,
    prot: i32,
    flags: i32,
    fd: FileDescriptor,
    offset: off_t,
) -> LongValue {
    // TODO: handle errno properly
    set_errno(env, 0);

    log_dbg!(
        "mmap({:?}, {}, {}, {}, {}, {})",
        addr,
        len,
        prot,
        flags,
        fd,
        offset
    );

    if crate::abi64::is_64bit() {
        return mmap_64(env, addr, len, flags, fd, offset);
    }

    assert_eq!(offset, 0);
    let ptr = if addr.is_null() {
        env.mem.vm_alloc(None, len).unwrap()
    } else {
        match env.mem.vm_alloc(Some(addr.to_bits()), len) {
            Err(VMAllocError::AddressUnavailable) if flags & MAP_FIXED == 0 => {
                let ptr = env.mem.vm_alloc(None, len).unwrap();
                log!("Warning: mmap could not allocate at hint {addr:?}, allocated at {ptr:?}",);
                ptr
            }
            result => result.unwrap(),
        }
    };

    assert!(ptr.to_bits() & PAGE_SIZE_ALIGN_MASK == 0);

    if (flags & MAP_ANON) != 0 {
        assert_eq!(fd, -1);
    } else {
        let new_offset = posix_io::lseek(env, fd, offset, SEEK_SET);
        assert_eq!(new_offset, offset);

        let read = posix_io::read(env, fd, ptr, len);
        assert_eq!(read as u32, len);
    };

    assert!(!env.libc_state.mman.mmap_allocations.contains_key(&ptr));
    env.libc_state.mman.mmap_allocations.insert(ptr, len);

    LongValue(crate::abi64::guest_address(ptr.to_bits()) as i64)
}

const MAP_FAILED: LongValue = LongValue(-1);

fn mmap_64(
    env: &mut Environment,
    addr: MutVoidPtr,
    len: GuestUSize,
    flags: i32,
    fd: FileDescriptor,
    offset: off_t,
) -> LongValue {
    // The upper half of the size isn't available here, but that much memory
    // couldn't be allocated anyway, so apps shouldn't ask for it.
    let page_size = crate::abi64::page_size();
    if len == 0 {
        set_errno(env, EINVAL);
        return MAP_FAILED;
    }
    let size = len.next_multiple_of(page_size);
    let address = addr.to_bits();
    let ptr = if !addr.is_null() && flags & MAP_FIXED != 0 {
        // Replaces whatever was there before.
        env.mem.vm_free(addr, size);
        env.mem.vm_alloc(Some(address), size)
    } else if !addr.is_null() && address.is_multiple_of(page_size) {
        match env.mem.vm_alloc(Some(address), size) {
            Ok(ptr) => Ok(ptr),
            Err(_) => env.mem.vm_alloc_aligned(size, page_size),
        }
    } else {
        env.mem.vm_alloc_aligned(size, page_size)
    };
    let Ok(ptr) = ptr else {
        log!("Warning: not enough memory for mmap of {:#x} bytes", size);
        set_errno(env, crate::libc::errno::ENOMEM);
        return MAP_FAILED;
    };
    if flags & MAP_ANON == 0 {
        // Everything after the end of the file is zero.
        let old = posix_io::lseek(env, fd, 0, posix_io::SEEK_CUR);
        posix_io::lseek(env, fd, offset, SEEK_SET);
        let read = posix_io::read(env, fd, ptr, len);
        posix_io::lseek(env, fd, old, SEEK_SET);
        if read < 0 {
            env.mem.vm_free(ptr, size);
            return MAP_FAILED;
        }
    }
    LongValue(crate::abi64::guest_address(ptr.to_bits()) as i64)
}

fn munmap(env: &mut Environment, addr: MutVoidPtr, len: GuestUSize) -> i32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    log_dbg!("munmap({:?}, {})", addr, len);

    if len == 0 {
        set_errno(env, EINVAL);
        // TODO: should we clear allocations for `addr` here too?
        log!("Warning: munmap({:?}, {}) failed, returning -1", addr, len);
        return -1;
    }
    if crate::abi64::is_64bit() {
        env.mem.vm_free(addr, len);
        return 0;
    }
    assert_eq!(
        *env.libc_state.mman.mmap_allocations.get(&addr).unwrap(),
        len
    );
    env.mem.vm_free(addr, len);
    env.libc_state.mman.mmap_allocations.remove(&addr);
    0 // success
}

fn madvise(env: &mut Environment, addr: MutVoidPtr, len: GuestUSize, advice: i32) -> i32 {
    if crate::abi64::is_64bit() {
        return 0;
    }
    log!("TODO: madvise({:?}, {}, {}) -> -1", addr, len, advice);
    set_errno(env, ENOTSUP);
    -1
}

fn shm_open(env: &mut Environment, name: ConstPtr<u8>, oflag: i32, _dots: DotDotDot) -> i32 {
    log!(
        "TODO: shm_open({:?} '{:?}', {}, ...) -> -1",
        name,
        env.mem.cstr_at_utf8(name),
        oflag
    );
    set_errno(env, EINVAL);
    -1
}

fn mprotect(env: &mut Environment, addr: MutVoidPtr, len: GuestUSize, prot: i32) -> i32 {
    if crate::abi64::is_64bit() {
        return 0;
    }
    log!("TODO: mprotect({:?}, {}, {}) -> -1", addr, len, prot);
    set_errno(env, ENOTSUP);
    -1
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(mmap(_, _, _, _, _, _)),
    export_c_func!(munmap(_, _)),
    export_c_func!(madvise(_, _, _)),
    export_c_func!(shm_open(_, _, _)),
    export_c_func!(mprotect(_, _, _)),
];
