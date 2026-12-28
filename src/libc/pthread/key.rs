/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Thread-specific data keys.

use crate::abi::GuestFunction;
use crate::dyld::{export_c_func, FunctionExports};
use crate::libc::errno::{EAGAIN, EINVAL};
use crate::mem::{ConstVoidPtr, MutPtr, MutVoidPtr, Ptr};
use crate::{Environment, ThreadId};
use std::collections::HashMap;

const PTHREAD_KEYS_MAX: i32 = 1024;
/// In 64-bit apps, smaller ones belong to the system, and system libraries use
/// them without creating them.
const FIRST_KEY_64: usize = 256;

#[derive(Default)]
pub struct State {
    /// The `pthread_key_t` value, with 1 subtracted, is the index into this
    /// vector. The tuple contains the map of thread-specific data pointers plus
    /// the destructor pointer.
    keys: Vec<Option<(HashMap<ThreadId, MutVoidPtr>, GuestFunction)>>,
}
impl State {
    fn get(env: &mut Environment) -> &mut Self {
        let state = &mut env.libc_state.pthread.key;
        if state.keys.is_empty() && crate::abi64::is_64bit() {
            let nothing = GuestFunction::from_addr_with_thumb_bit(0);
            state
                .keys
                .resize_with(FIRST_KEY_64, || Some((HashMap::new(), nothing)));
        }
        state
    }
}

type pthread_key_t = u32;

fn write_key(env: &mut Environment, key_ptr: MutPtr<pthread_key_t>, key: pthread_key_t) {
    env.mem.write(key_ptr, key);
    if crate::abi64::is_64bit() {
        env.mem.write(key_ptr + 1, 0);
    }
}

fn pthread_key_create(
    env: &mut Environment,
    key_ptr: MutPtr<pthread_key_t>,
    destructor: GuestFunction, // void (*destructor)(void *), may be NULL
) -> i32 {
    for (idx, slot) in State::get(env).keys.iter_mut().enumerate() {
        if slot.is_none() {
            let key: pthread_key_t = (idx + 1).try_into().unwrap();
            *slot = Some((HashMap::new(), destructor));
            write_key(env, key_ptr, key);
            return 0; // success, reused old slot
        }
    }
    if State::get(env).keys.len() < PTHREAD_KEYS_MAX as usize {
        let idx = State::get(env).keys.len();
        let key: pthread_key_t = (idx + 1).try_into().unwrap(); // can unwrap, PTHREAD_KEYS_MAX is small enough
        State::get(env)
            .keys
            .push(Some((HashMap::new(), destructor)));
        write_key(env, key_ptr, key);
        return 0; // success, created new slot
    }
    EAGAIN // failure, no slots left
}

fn pthread_getspecific(env: &mut Environment, key: pthread_key_t) -> MutVoidPtr {
    // Use of invalid key is undefined, panicking is fine.
    let idx: usize = key.checked_sub(1).unwrap().try_into().unwrap();
    let current_thread = env.current_thread;
    match State::get(env).keys.get(idx) {
        Some(Some((map, _))) => map.get(&current_thread).copied().unwrap_or(Ptr::null()),
        _ => Ptr::null(), // failure, NULL for a deleted key, UB for an invalid key
    }
}

fn pthread_setspecific(env: &mut Environment, key: pthread_key_t, value: ConstVoidPtr) -> i32 {
    // TODO: return error instead of panicking if key is invalid?
    let idx: usize = key.checked_sub(1).unwrap().try_into().unwrap();
    let current_thread = env.current_thread;
    match State::get(env).keys.get_mut(idx) {
        Some(Some((map, _))) => {
            map.insert(current_thread, value.cast_mut());
            0 // success
        }
        _ => EINVAL, // failure, unused key or out of bounds
    }
}

/// Set the destructor of one of the system's keys.
fn pthread_key_init_np(env: &mut Environment, key: i32, destructor: GuestFunction) -> i32 {
    match State::get(env).keys.get_mut(key as usize - 1) {
        Some(Some((_, old))) => {
            *old = destructor;
            0
        }
        _ => EINVAL,
    }
}

fn pthread_key_delete(env: &mut Environment, key: pthread_key_t) -> i32 {
    // Use of invalid key is undefined, panicking is fine.
    let idx: usize = key.checked_sub(1).unwrap().try_into().unwrap();
    match State::get(env).keys.get_mut(idx) {
        Some(slot @ Some(_)) => {
            *slot = None;
            0 // success
        }
        _ => EINVAL, // failure, unused key or out of bounds
    }
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(pthread_key_create(_, _)),
    export_c_func!(pthread_getspecific(_)),
    export_c_func!(pthread_setspecific(_, _)),
    export_c_func!(pthread_key_delete(_)),
    export_c_func!(pthread_key_init_np(_, _)),
];
