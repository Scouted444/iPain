/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `dlfcn.h` (`dlopen()` and friends)

use crate::dyld::{export_c_func, FunctionExports};
use crate::mem::{ConstPtr, MutVoidPtr, Ptr};
use crate::Environment;

const RTLD_DEFAULT: MutVoidPtr = Ptr::from_bits(-2 as _);

fn is_known_library(path: &str) -> bool {
    crate::dyld::DYLIB_LIST
        .iter()
        .any(|dylib| dylib.path == path || dylib.aliases.contains(&path))
}

fn dlopen(env: &mut Environment, path: ConstPtr<u8>, _mode: i32) -> MutVoidPtr {
    if path.is_null() {
        return RTLD_DEFAULT;
    }
    if crate::abi64::is_64bit() {
        let path_string = env.mem.cstr_at_utf8(path).unwrap().to_string();
        if let Some(address) = env.load_embedded_library(&path_string) {
            return Ptr::from_bits(address);
        }
        if !is_known_library(&path_string) {
            log!("App tried to load unknown library {:?}.", path_string);
            return Ptr::null();
        }
    }
    assert!(is_known_library(env.mem.cstr_at_utf8(path).unwrap()));
    // For convenience, use the path as the handle.
    // TODO: Find out whether the handle is truly opaque on iPhone OS, and if
    // not, where it points.
    path.cast_mut().cast()
}

fn dlsym(env: &mut Environment, handle: MutVoidPtr, symbol: ConstPtr<u8>) -> MutVoidPtr {
    let is_64bit = crate::abi64::is_64bit();
    assert!(
        is_64bit
            || handle == RTLD_DEFAULT
            || is_known_library(env.mem.cstr_at_utf8(handle.cast()).unwrap())
    );
    // For some reason, the symbols passed to dlsym() don't have the leading _.
    let symbol = format!("_{}", env.mem.cstr_at_utf8(symbol).unwrap());
    if is_64bit {
        let is_image = |bin: &&crate::mach_o::MachO| {
            bin.info64.as_ref().unwrap().load_addr == handle.to_bits()
        };
        let found = match env.bins.iter().find(is_image) {
            Some(bin) => bin.exported_symbols.get(&symbol).copied(),
            None => env
                .bins
                .iter()
                .filter(|bin| !bin.info64.as_ref().unwrap().deferred)
                .find_map(|bin| bin.exported_symbols.get(&symbol).copied()),
        };
        if let Some(addr) = found {
            return Ptr::from_bits(addr);
        }
        return match env
            .dyld
            .create_proc_address(&mut env.mem, &mut env.cpu, &symbol)
        {
            Ok(addr) => Ptr::from_bits(addr.addr_with_thumb_bit()),
            Err(()) => {
                log!("App looked for unknown function {:?}.", &symbol[1..]);
                Ptr::null()
            }
        };
    }
    // TODO: error handling. dlsym() should just return NULL in this case, but
    // currently it's probably more useful to have the emulator crash if there's
    // no symbol found, since it most likely indicates a missing host function.
    // TODO: Symbol lookup should be scoped to the specific library requested,
    // where appropriate!
    let addr = env
        .dyld
        .create_proc_address(&mut env.mem, &mut env.cpu, &symbol)
        .unwrap_or_else(|_| panic!("dlsym() for unimplemented function {symbol}"));
    Ptr::from_bits(addr.addr_with_thumb_bit())
}

fn dlclose(env: &mut Environment, handle: MutVoidPtr) -> i32 {
    assert!(
        crate::abi64::is_64bit()
            || handle == RTLD_DEFAULT
            || is_known_library(env.mem.cstr_at_utf8(handle.cast()).unwrap())
    );
    0 // success
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(dlopen(_, _)),
    export_c_func!(dlsym(_, _)),
    export_c_func!(dlclose(_)),
];
