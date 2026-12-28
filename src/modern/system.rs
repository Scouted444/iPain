/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! What the C part of the support library (`ios_support/System.c`) needs from
//! the emulator.

use crate::dyld::{export_c_func, FunctionExports};
use crate::mem::{ConstPtr, ConstVoidPtr, GuestUSize, MutPtr, MutVoidPtr, Ptr};
use crate::Environment;

/// Get the address of a loaded library's header, and where it came from.
fn _ipain_image(
    env: &mut Environment,
    index: u32,
    name: MutPtr<u8>,
    name_size: u32,
) -> ConstVoidPtr {
    let Some(info) = env
        .bins
        .iter()
        .filter_map(|bin| bin.info64.as_ref())
        .nth(index as usize)
    else {
        return Ptr::null();
    };
    if !name.is_null() {
        let bytes = &info.path.as_bytes()[..info.path.len().min(name_size as usize - 1)];
        let out = env.mem.bytes_at_mut(name, bytes.len() as u32 + 1);
        out[..bytes.len()].copy_from_slice(bytes);
        out[bytes.len()] = 0;
    }
    Ptr::from_bits(info.load_addr)
}

fn _ipain_image_loaded(env: &mut Environment, path: ConstPtr<u8>) -> i32 {
    if path.is_null() {
        return 0;
    }
    let path = env.mem.cstr_at_utf8(path).unwrap_or_default();
    env.bins
        .iter()
        .filter_map(|bin| bin.info64.as_ref())
        .any(|info| info.path == path && !info.deferred)
        .into()
}

fn _ipain_tls_image(_env: &mut Environment, key: u32) -> ConstVoidPtr {
    Ptr::from_bits(crate::mach_o64::TLS_IMAGES.lock().unwrap()[key as usize])
}

fn _ipain_abort(env: &mut Environment, message: ConstPtr<u8>) {
    let message = env.mem.cstr_at_utf8(message).unwrap_or_default().to_string();
    panic!("{message}");
}

fn _ipain_random(env: &mut Environment, buffer: MutPtr<u8>, size: u32) {
    use std::hash::{BuildHasher, Hasher};
    // The standard library gets its keys from the operating system.
    for chunk in env.mem.bytes_at_mut(buffer, size).chunks_mut(8) {
        let random = std::collections::hash_map::RandomState::new()
            .build_hasher()
            .finish();
        chunk.copy_from_slice(&random.to_le_bytes()[..chunk.len()]);
    }
}

fn _ipain_arguments(
    env: &mut Environment,
    argc: MutPtr<i32>,
    argv: MutPtr<MutVoidPtr>,
    envp: MutPtr<MutVoidPtr>,
) {
    let path = env.bundle.executable_path().as_str().to_string();
    let variables: Vec<String> = env
        .env_vars
        .iter()
        .map(|(name, &value)| {
            let value = env.mem.cstr_at_utf8(value).unwrap_or_default();
            format!("{}={value}", String::from_utf8_lossy(name))
        })
        .collect();
    let mut all_arguments = vec![path];
    all_arguments.extend(env.app_args.iter().cloned());
    let mut list = |items: &[String]| -> MutVoidPtr {
        let array: MutPtr<MutPtr<u8>> = env.mem.calloc((items.len() as u32 + 1) * 8).cast();
        for (i, item) in items.iter().enumerate() {
            let string = env.mem.alloc_and_write_cstr(item.as_bytes());
            env.mem.write(array + i as u32, string);
        }
        array.cast_void()
    };
    let (arguments, variables) = (list(&all_arguments), list(&variables));
    env.mem.write(argc, all_arguments.len() as i32);
    env.mem.write(argv, arguments);
    env.mem.write(envp, variables);
}

fn _ipain_missing_function(env: &mut Environment, name: ConstPtr<u8>) {
    let name = env.mem.cstr_at_utf8(name).unwrap_or_default().to_string();
    super::report_missing(format!("function {name}"));
}

fn posix_memalign(
    env: &mut Environment,
    out: MutPtr<MutVoidPtr>,
    alignment: GuestUSize,
    size: GuestUSize,
) -> i32 {
    let ptr = env.mem.alloc_aligned(size, alignment);
    env.mem.write(out, ptr);
    0
}
fn aligned_alloc(env: &mut Environment, alignment: GuestUSize, size: GuestUSize) -> MutVoidPtr {
    env.mem.alloc_aligned(size, alignment)
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(_ipain_image(_, _, _)),
    export_c_func!(_ipain_tls_image(_)),
    export_c_func!(_ipain_image_loaded(_)),
    export_c_func!(_ipain_abort(_)),
    export_c_func!(_ipain_random(_, _)),
    export_c_func!(_ipain_arguments(_, _, _)),
    export_c_func!(_ipain_missing_function(_)),
    export_c_func!(posix_memalign(_, _, _)),
    export_c_func!(aligned_alloc(_, _)),
];
