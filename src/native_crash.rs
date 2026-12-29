/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Writing to the log when iPain itself crashes.
//!
//! Part of iPain, not of upstream touchHLE.
//!
//! Panics are logged elsewhere. This is for the parts that aren't written in
//! Rust, like the processor emulation and graphics drivers. On Android, their
//! messages would otherwise be lost too.

use crate::log::get_log_file;
use std::fmt::Write;
use std::mem::{zeroed, MaybeUninit};
use std::os::fd::AsRawFd;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

const SIGNALS: [libc::c_int; 5] = [
    libc::SIGABRT,
    libc::SIGBUS,
    libc::SIGFPE,
    libc::SIGILL,
    libc::SIGSEGV,
];
static mut PREVIOUS: [MaybeUninit<libc::sigaction>; 5] = [MaybeUninit::uninit(); 5];
static LOG: AtomicI32 = AtomicI32::new(-1);

/// This has to happen before dynarmic starts, because it handles some of these
/// signals itself and only passes on the ones that it doesn't know.
pub fn install() {
    let log = get_log_file().as_raw_fd();
    LOG.store(log, Ordering::Relaxed);
    // SAFETY: These are normal uses of the system's functions. Nothing else
    // reads or changes PREVIOUS until the first handler is there.
    unsafe {
        if cfg!(target_os = "android") {
            libc::dup2(log, libc::STDOUT_FILENO);
            libc::dup2(log, libc::STDERR_FILENO);
        }
        for (i, signal) in SIGNALS.into_iter().enumerate() {
            let mut action: libc::sigaction = zeroed();
            action.sa_sigaction = handle as *const () as usize;
            action.sa_flags = libc::SA_SIGINFO | libc::SA_ONSTACK;
            let previous = (&raw mut PREVIOUS[i]).cast();
            libc::sigaction(signal, &action, previous);
        }
    }
}

/// Text without allocating memory, which may be what doesn't work anymore
struct Text {
    bytes: [u8; 512],
    length: usize,
}
impl Write for Text {
    fn write_str(&mut self, text: &str) -> std::fmt::Result {
        let rest = &mut self.bytes[self.length..];
        let count = text.len().min(rest.len());
        rest[..count].copy_from_slice(&text.as_bytes()[..count]);
        self.length += count;
        Ok(())
    }
}

extern "C" fn handle(signal: libc::c_int, info: *mut libc::siginfo_t, context: *mut libc::c_void) {
    static IS_CRASHING: AtomicBool = AtomicBool::new(false);
    if !IS_CRASHING.swap(true, Ordering::Relaxed) {
        // SAFETY: The system passes valid pointers.
        let (fault, code) = unsafe { ((*info).si_addr() as usize, code_addresses(context)) };
        let name = match signal {
            libc::SIGABRT => "it gave up, see the lines before this",
            libc::SIGBUS => "bus error",
            libc::SIGFPE => "arithmetic error",
            libc::SIGILL => "unknown processor instruction",
            _ => "bad memory access",
        };
        let mut text = Text {
            bytes: [0; 512],
            length: 0,
        };
        let _ = write!(text, "\nError: iPain itself has crashed ({name}");
        if signal != libc::SIGABRT {
            let _ = write!(text, " at {fault:#x}");
        }
        for address in code {
            let _ = write!(text, ", ");
            describe(&mut text, address);
        }
        let _ = writeln!(text, ")");
        // SAFETY: The file is never closed.
        unsafe {
            let log = LOG.load(Ordering::Relaxed);
            libc::write(log, text.bytes.as_ptr().cast(), text.length);
        }
    }
    // It happens again after this, and then whatever was there before gets it.
    if let Some(i) = SIGNALS.iter().position(|&other| other == signal) {
        // SAFETY: install() has set this.
        unsafe { libc::sigaction(signal, (&raw const PREVIOUS[i]).cast(), null_mut()) };
    }
}

/// Where the program was, and where it came from if that's easy to get
unsafe fn code_addresses(context: *mut libc::c_void) -> impl Iterator<Item = usize> {
    let context = &*context.cast::<libc::ucontext_t>();
    #[cfg(target_arch = "aarch64")]
    let addresses = [
        Some(context.uc_mcontext.pc as usize),
        Some(context.uc_mcontext.regs[30] as usize),
    ];
    #[cfg(target_arch = "x86_64")]
    let addresses = [
        Some(context.uc_mcontext.gregs[libc::REG_RIP as usize] as usize),
        None,
    ];
    #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
    let addresses = {
        let _ = context;
        [None, None]
    };
    addresses.into_iter().flatten()
}

fn describe(text: &mut Text, address: usize) {
    // SAFETY: dladdr accepts any address, and its strings stay valid.
    unsafe {
        let mut info: libc::Dl_info = zeroed();
        if libc::dladdr(address as *const _, &mut info) == 0 || info.dli_fname.is_null() {
            let _ = write!(text, "{address:#x}");
            return;
        }
        let path = std::ffi::CStr::from_ptr(info.dli_fname).to_bytes();
        let start = path.iter().rposition(|&c| c == b'/').map_or(0, |i| i + 1);
        let name = std::str::from_utf8(&path[start..]).unwrap_or("?");
        let _ = write!(text, "{name}+{:#x}", address - info.dli_fbase as usize);
    }
}
