/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
// The program is called iPain, which isn't how crates are usually written.
#![allow(non_snake_case)]

// Without this, Windows opens a terminal window together with the library.
#![cfg_attr(windows, windows_subsystem = "windows")]

// Laptops often have two graphics cards. The drivers look for these to find out
// that a program wants the faster one. See also res/exports.def.
#[cfg(windows)]
#[used]
#[no_mangle]
pub static NvOptimusEnablement: u32 = 1;
#[cfg(windows)]
#[used]
#[no_mangle]
pub static AmdPowerXpressRequestHighPerformance: u32 = 1;

fn main() -> std::process::ExitCode {
    // ... which also means that the output has to be connected by hand when it
    // is started from a terminal.
    #[cfg(windows)]
    unsafe {
        #[link(name = "kernel32")]
        extern "system" {
            fn AttachConsole(process: u32) -> i32;
        }
        const ATTACH_PARENT_PROCESS: u32 = !0;
        AttachConsole(ATTACH_PARENT_PROCESS);
    }
    // Everything else is next to the program, no matter how it was started.
    let args: Vec<String> = std::env::args().collect();
    let args = ipain::use_program_folder(args);
    match ipain::main(args.into_iter()) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(_) => std::process::ExitCode::FAILURE,
    }
}
