/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! What happens when the screen of an Android device is turned off.
//!
//! Android then takes away the surface that's drawn on. SDL waits half a second
//! for the app to stop drawing, but some apps need longer for saving, and they
//! may draw while they do that. So `GameActivity.java` asks here whether the app
//! is done, and gives it more time. If it's still too slow, for example because
//! it's just starting, drawing has to wait until the surface is back.

use std::sync::atomic::{AtomicBool, Ordering};

static IS_ASLEEP: AtomicBool = AtomicBool::new(false);
static HAS_NO_SURFACE: AtomicBool = AtomicBool::new(false);

/// The app has done everything it wants to do before being in the background.
pub fn set_asleep(is_asleep: bool) {
    IS_ASLEEP.store(is_asleep, Ordering::SeqCst);
}

pub fn wait_for_surface() {
    if !HAS_NO_SURFACE.load(Ordering::SeqCst) {
        return;
    }
    log!("There's nothing to draw on now, waiting.");
    while HAS_NO_SURFACE.load(Ordering::SeqCst) {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

#[cfg(target_os = "android")]
#[no_mangle]
pub extern "C" fn Java_com_scouted444_ipain_GameActivity_isAsleep(
    _env: *mut std::ffi::c_void,
    _class: *mut std::ffi::c_void,
) -> u8 {
    IS_ASLEEP.load(Ordering::SeqCst) as u8
}

#[cfg(target_os = "android")]
#[no_mangle]
pub extern "C" fn Java_com_scouted444_ipain_GameActivity_setHasSurface(
    _env: *mut std::ffi::c_void,
    _class: *mut std::ffi::c_void,
    has_surface: u8,
) {
    HAS_NO_SURFACE.store(has_surface == 0, Ordering::SeqCst);
}
