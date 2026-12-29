/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Cross-platform memory management wrappers using the host's system calls.

/// Addresses of 64-bit apps have 33 bits, but only the upper half of those is
/// real memory.
pub(super) const GUARD_BEFORE: usize = 1 << 32;
pub(super) const GUARD_AFTER: usize = 1 << 16;

/// Cross-platform memory allocation using the host's system calls.
/// Returns an address aligned to the guest's 4KB page boundaries.
///
/// - The function returns a raw pointer to allocated memory.
///   The caller is responsible for managing that memory.
/// - The returned pointer must be freed using the corresponding
///   [`free_memory`] call.
/// - There's [GUARD_BEFORE] of address space before the memory and
///   [GUARD_AFTER] after it that can't be accessed. In 64-bit mode, the code of
///   apps accesses memory directly, and this is where mistakes end up.
#[cfg(windows)]
pub(super) unsafe fn allocate_memory(size: usize) -> std::io::Result<*mut core::ffi::c_void> {
    use windows_sys::Win32::System::Memory::{
        VirtualAlloc, MEM_COMMIT, MEM_RESERVE, PAGE_NOACCESS, PAGE_READWRITE,
    };

    let reserved = unsafe {
        VirtualAlloc(
            std::ptr::null(),
            GUARD_BEFORE + size + GUARD_AFTER,
            MEM_RESERVE,
            PAGE_NOACCESS,
        )
    };
    if reserved.is_null() {
        return Err(std::io::Error::last_os_error());
    }

    let ptr = unsafe {
        VirtualAlloc(
            reserved.byte_add(GUARD_BEFORE),
            size,
            MEM_COMMIT,
            PAGE_READWRITE,
        )
    };
    if ptr.is_null() {
        return Err(std::io::Error::last_os_error());
    }
    Ok(ptr)
}

#[cfg(unix)]
pub(super) unsafe fn allocate_memory(size: usize) -> std::io::Result<*mut core::ffi::c_void> {
    use libc::{
        mmap, mprotect, sysconf, MAP_ANONYMOUS, MAP_NORESERVE, MAP_PRIVATE, PROT_NONE, PROT_READ,
        PROT_WRITE,
    };

    const PAGE_SIZE: usize = crate::mem::PAGE_SIZE as usize;
    let host_page_size = unsafe { sysconf(libc::_SC_PAGESIZE) as usize };

    assert!(
        host_page_size >= PAGE_SIZE,
        "Hosts with smaller than 4KiB pages are not supported."
    );

    let reserved = unsafe {
        mmap(
            std::ptr::null_mut(),
            GUARD_BEFORE + size + GUARD_AFTER,
            PROT_NONE,
            MAP_PRIVATE | MAP_ANONYMOUS | MAP_NORESERVE,
            -1,
            0,
        )
    };
    if reserved == libc::MAP_FAILED {
        return Err(std::io::Error::last_os_error());
    }

    let ptr = unsafe { reserved.byte_add(GUARD_BEFORE) };
    if unsafe { mprotect(ptr, size, PROT_READ | PROT_WRITE) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(ptr)
}

/// Make some memory from [allocate_memory] inaccessible. This is for the area
/// around the null pointer.
#[cfg(windows)]
pub(super) unsafe fn protect_memory(
    address: *mut core::ffi::c_void,
    size: usize,
) -> std::io::Result<()> {
    use windows_sys::Win32::System::Memory::{VirtualProtect, PAGE_NOACCESS};

    let mut old = 0;
    if unsafe { VirtualProtect(address, size, PAGE_NOACCESS, &mut old) } == 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}
#[cfg(unix)]
pub(super) unsafe fn protect_memory(
    address: *mut core::ffi::c_void,
    size: usize,
) -> std::io::Result<()> {
    if unsafe { libc::mprotect(address, size, libc::PROT_NONE) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

/// Cross-platform memory free using the host's system calls.
///
/// # Safety
/// - The address and size should match parameters and result of the
///   [`allocate_memory`] call.
#[cfg(windows)]
pub(super) unsafe fn free_memory(
    address: *mut core::ffi::c_void,
    _size: usize,
) -> std::io::Result<()> {
    use windows_sys::Win32::System::Memory::{VirtualFree, MEM_RELEASE};

    let res = unsafe { VirtualFree(address.byte_sub(GUARD_BEFORE), 0, MEM_RELEASE) };

    if res == 0 {
        return Err(std::io::Error::last_os_error());
    }

    Ok(())
}

#[cfg(unix)]
pub(super) unsafe fn free_memory(
    address: *mut core::ffi::c_void,
    size: usize,
) -> std::io::Result<()> {
    use libc::munmap;

    let res = unsafe {
        munmap(
            address.byte_sub(GUARD_BEFORE),
            GUARD_BEFORE + size + GUARD_AFTER,
        )
    };

    if res == -1 {
        return Err(std::io::Error::last_os_error());
    }

    Ok(())
}
