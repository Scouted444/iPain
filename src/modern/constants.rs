/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Arrays, dictionaries and numbers that newer compilers put into the app
//! itself, instead of making them while the app is running.
//!
//! Resources:
//! - `CGObjCMac.cpp` in Clang has the structs.

use crate::frameworks::foundation::{ns_array, ns_dictionary, ns_value};
use crate::mem::{ConstPtr, MutPtr, Ptr};
use crate::objc::{id, AnyHostObject};
use crate::Environment;

pub fn is_constant_class(symbol: &str) -> bool {
    symbol
        .strip_prefix("_OBJC_CLASS_$_NSConstant")
        .is_some_and(|name| {
            matches!(
                name,
                "IntegerNumber" | "FloatNumber" | "DoubleNumber" | "Array" | "Dictionary"
            )
        })
}

/// Turn all of them into objects. Must happen before any code of the app runs.
pub fn register_constant_objects(env: &mut Environment) {
    let mut objects: Vec<(u8, u32)> = Vec::new();
    for bin in &env.bins {
        let Some(info) = &bin.info64 else {
            continue;
        };
        for bind in &info.binds {
            // Dictionaries need the hashes of their keys, so they're last.
            let order = match bind.symbol.strip_prefix("_OBJC_CLASS_$_NSConstant") {
                Some("IntegerNumber") => 0,
                Some("FloatNumber") => 1,
                Some("DoubleNumber") => 2,
                Some("Array") => 3,
                Some("Dictionary") => 4,
                _ => continue,
            };
            objects.push((order, bind.addr));
        }
    }
    objects.sort();
    objects.dedup();
    for &(kind, addr) in &objects {
        let field = |env: &Environment, i: u32| -> u64 {
            let fields: ConstPtr<u64> = Ptr::from_bits(addr);
            env.mem.read(fields + i)
        };
        // Only this many bytes of an address matter, see mem.rs.
        let address = |env: &Environment, i: u32| field(env, i) as u32;
        let (class, host_object): (&str, Box<dyn AnyHostObject>) = match kind {
            0 => {
                let encoding: ConstPtr<u8> = Ptr::from_bits(address(env, 1));
                let number = ns_value::constant_integer(env.mem.read(encoding), field(env, 2));
                ("NSNumber", number)
            }
            1 => {
                let value = f32::from_bits(field(env, 1) as u32);
                ("NSNumber", ns_value::constant_double(value.into(), true))
            }
            2 => {
                let value = f64::from_bits(field(env, 1));
                ("NSNumber", ns_value::constant_double(value, false))
            }
            3 => {
                let items: ConstPtr<id> = Ptr::from_bits(address(env, 2));
                let items = (0..address(env, 1)).map(|i| env.mem.read(items + i));
                (
                    "_touchHLE_NSArray",
                    ns_array::constant_array(items.collect()),
                )
            }
            _ => ("_touchHLE_NSDictionary", ns_dictionary::constant_dictionary()),
        };
        let object: id = Ptr::from_bits(addr);
        let class = env.objc.get_known_class(class, &mut env.mem);
        env.objc.register_static_object(object, host_object);
        let isa: MutPtr<id> = Ptr::from_bits(addr);
        env.mem.write(isa, class);
    }
    for (kind, addr) in objects {
        if kind != 4 {
            continue;
        }
        let read = |i: u32| {
            let fields: ConstPtr<u64> = Ptr::from_bits(addr);
            env.mem.read(fields + i) as u32
        };
        let (count, keys, values) = (read(2), read(3), read(4));
        let (keys, values): (ConstPtr<id>, ConstPtr<id>) =
            (Ptr::from_bits(keys), Ptr::from_bits(values));
        let items: Vec<(id, id)> = (0..count)
            .map(|i| (env.mem.read(keys + i), env.mem.read(values + i)))
            .collect();
        ns_dictionary::fill_constant_dictionary(env, Ptr::from_bits(addr), items);
    }
}
