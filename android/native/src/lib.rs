/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `SDLActivity` loads this as `libmain.so` and calls `SDL_main`.
#![cfg(target_os = "android")]

use std::ffi::{c_char, c_int};

#[allow(non_snake_case)]
#[no_mangle]
pub extern "C" fn SDL_main(argc: c_int, argv: *const *const c_char) -> c_int {
    ipain::android_main(argc, argv)
}
