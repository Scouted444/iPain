/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! System calls that a 64-bit app makes directly, without the C library.
//!
//! Hardly any app needs to do that, but copy protection and libraries that
//! check for debuggers do. For most system calls, there's a function of the C
//! library that does the same, so this is mostly a list of those.
//!
//! The number of the system call is in `x16`. The number that's part of the
//! `svc` instruction is usually 0x80, but iOS doesn't look at it.

use crate::abi::{CallFromHost, GuestFunction};
use crate::Environment;

/// `ENOSYS`: there's no such system call
const ENOSYS: u64 = 78;
const CARRY_FLAG: u32 = 1 << 29;

fn function_for(number: u64) -> Option<&'static str> {
    Some(match number {
        1 => "__exit",
        3 | 396 => "_read",
        4 | 397 => "_write",
        5 | 398 => "_open",
        6 | 399 => "_close",
        10 => "_unlink",
        15 => "_chmod",
        20 => "_getpid",
        24 => "_getuid",
        25 => "_geteuid",
        33 => "_access",
        37 => "_kill",
        39 => "_getppid",
        43 => "_getegid",
        46 => "_sigaction",
        48 => "_sigprocmask",
        54 => "_ioctl",
        58 => "_readlink",
        73 => "_munmap",
        74 => "_mprotect",
        75 => "_madvise",
        92 | 406 => "_fcntl",
        97 => "_socket",
        98 | 409 => "_connect",
        116 => "_gettimeofday",
        128 => "_rename",
        136 => "_mkdir",
        137 => "_rmdir",
        169 => "_csops",
        188 | 338 => "_stat",
        189 | 339 => "_fstat",
        190 | 340 => "_lstat",
        197 => "_mmap",
        199 => "_lseek",
        202 => "_sysctl",
        274 => "_sysctlbyname",
        _ => return None,
    })
}

/// Do what the registers say, and put the result there.
pub fn handle_syscall(env: &mut Environment) {
    let x = env.cpu.x();
    let mut number = x[16];
    let mut args = [0u64; 7];
    args.copy_from_slice(&x[0..7]);
    // `syscall()`: the actual number is the first argument
    if number & 0xffff_ffff == 0 {
        number = args[0];
        args.rotate_left(1);
    }

    let result = match number & 0xffff_ffff {
        // ptrace(). There's never a debugger that it could be about.
        26 => {
            log_dbg!("ptrace({}) system call", args[0]);
            Ok(0)
        }
        number => call_function(env, number, args),
    };

    // Unlike the functions, system calls return the error.
    let cpsr = env.cpu.cpsr();
    match result {
        Ok(value) => {
            env.cpu.x_mut()[0] = value;
            env.cpu.set_cpsr(cpsr & !CARRY_FLAG);
        }
        Err(error) => {
            env.cpu.x_mut()[0] = error;
            env.cpu.set_cpsr(cpsr | CARRY_FLAG);
        }
    }
    env.cpu.x_mut()[1] = 0;
}

fn call_function(env: &mut Environment, number: u64, args: [u64; 7]) -> Result<u64, u64> {
    let function: Option<GuestFunction> = function_for(number).and_then(|symbol| {
        env.guest_symbol(symbol).or_else(|| {
            env.dyld
                .create_proc_address(&mut env.mem, &mut env.cpu, symbol)
                .ok()
        })
    });
    let Some(function) = function else {
        // Negative numbers are for Mach.
        crate::modern::report_missing(format!("system call {}", number as u32 as i32));
        return Err(ENOSYS);
    };
    let [a, b, c, d, e, f, _] = args;
    // Only the registers for the result may change.
    let before = *env.cpu.x();
    let result: u64 = function.call_from_host(env, (a, b, c, d, e, f));
    env.cpu.x_mut().copy_from_slice(&before);
    if result as u32 == u32::MAX {
        let error = crate::libc::errno::get_errno(env);
        Err(error as u32 as u64)
    } else {
        Ok(result)
    }
}
