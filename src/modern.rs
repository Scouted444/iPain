/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Support for apps built for iOS 4 and later.
//!
//! Part of iPain, not of upstream touchHLE.
//!
//! touchHLE itself targets iPhone OS 2 and 3. Everything that newer apps expect
//! on top of that lives in here, as far as possible, so that iPain can keep up
//! with touchHLE without painful merges:
//!
//! - [EXTENSIONS] adds methods to classes that touchHLE already implements. It
//!   works like an Objective-C category: the superclass given in the
//!   `@implementation` is ignored, and an existing method of the same name is
//!   replaced.
//! - [DYLIB] has entirely new classes, constants and functions.
//!
//! ARC and blocks are in [crate::objc], and Grand Central Dispatch is in
//! [crate::libc::dispatch].

use crate::objc::{id, ClassExports, ClassTemplate};
use crate::mem::{MutPtr, Ptr};
use crate::Environment;
use std::collections::{BTreeSet, HashMap};
use std::sync::Mutex;

pub mod constants;
pub mod controllers;
pub mod foundation;
pub mod path;
pub mod support;
mod system;
pub mod view;

pub const EXTENSIONS: &[ClassExports] = &[foundation::EXTENSIONS, path::EXTENSIONS, view::EXTENSIONS];

pub const DYLIB: crate::dyld::HostDylib = crate::dyld::HostDylib {
    // Not a real library, but the linker searches all of them anyway.
    path: "/.iPain/Modern.dylib",
    aliases: &[],
    class_exports: &[foundation::CLASSES, path::CLASSES, view::CLASSES],
    constant_exports: &[support::CONSTANTS],
    function_exports: &[path::FUNCTIONS, support::FUNCTIONS, system::FUNCTIONS, crate::companion::FUNCTIONS, crate::metal::api::FUNCTIONS],
};

#[derive(Default)]
pub struct State {
    pub(crate) view: view::State,
    controllers: controllers::State,
    support: support::State,
    pub(crate) metal: Option<crate::metal::api::State>,
    enumeration_buffers: HashMap<id, (MutPtr<id>, Vec<id>)>,
}

/// Get all the extensions for the class with some name.
pub fn extensions_for(name: &str) -> impl Iterator<Item = &'static ClassTemplate> + '_ {
    EXTENSIONS
        .iter()
        .copied()
        .flatten()
        .filter(move |(class_name, _)| *class_name == name)
        .map(|(_, template)| template)
}

/// Put the items of a collection somewhere where they stay until the collection
/// changes or is deallocated.
pub fn enumeration_buffer(env: &mut Environment, collection: id, items: Vec<id>) -> MutPtr<id> {
    let buffers = &mut env.framework_state.modern.enumeration_buffers;
    if items.is_empty() {
        return buffers.get(&collection).map_or(Ptr::null(), |&(buffer, _)| buffer);
    }
    let mut buffer = Ptr::null();
    if let Some((old, old_items)) = buffers.remove(&collection) {
        if old_items.len() == items.len() {
            buffer = old;
        } else {
            env.mem.free(old.cast());
        }
    }
    if buffer.is_null() {
        buffer = env.mem.alloc(items.len() as u32 * crate::abi64::ptr_size()).cast();
    }
    for (i, &item) in items.iter().enumerate() {
        env.mem.write(buffer + i as u32, item);
    }
    let buffers = &mut env.framework_state.modern.enumeration_buffers;
    buffers.insert(collection, (buffer, items));
    buffer
}

/// Called when an object's reference count hits zero, before `dealloc`.
pub fn object_will_dealloc(env: &mut Environment, object: id) {
    if let Some((buffer, _)) = env.framework_state.modern.enumeration_buffers.remove(&object) {
        env.mem.free(buffer.cast());
    }
    view::object_will_dealloc(env, object);
}

/// The minimum iOS version an app supports decides things like whether buttons
/// have borders. (Apple looks at the SDK version, but this is a good proxy.)
pub fn is_ios7_app(env: &Environment) -> bool {
    minimum_ios_version(&env.bundle) >= 7
}

/// Get the major version of the minimum iOS version an app supports.
pub fn minimum_ios_version(bundle: &crate::bundle::Bundle) -> u32 {
    minimum_ios_version_exact(bundle).0
}
/// Major and minor version, see [minimum_ios_version].
pub fn minimum_ios_version_exact(bundle: &crate::bundle::Bundle) -> (u32, u32) {
    let Some(version) = bundle.minimum_os_version() else {
        return (2, 0);
    };
    let mut parts = version.split('.').map(|part| part.parse().ok());
    (
        parts.next().flatten().unwrap_or(2),
        parts.next().flatten().unwrap_or(0),
    )
}

static MISSING_FEATURES: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

/// Record that an app wanted to use something that isn't implemented. The
/// launcher looks for these lines in the log to explain why an app doesn't work
/// right. Each feature is only reported once.
/// What 64-bit apps think they are running on: an iPhone 8
pub const DEVICE_64: &str = "iPhone10,1";

pub fn report_missing(feature: String) {
    if MISSING_FEATURES.lock().unwrap().insert(feature.clone()) {
        echo!("[missing] {}", feature);
    }
}

/// Where the last panic was, and whether it isn't too bad.
static LAST_PANIC: Mutex<Option<(String, bool)>> = Mutex::new(None);

/// Called by the panic hook.
pub fn panicked(file: &str, line: u32, message: &str) {
    let file = file.replace('\\', "/");
    // Things that are missing in the emulator's versions of iOS's frameworks can
    // be ignored. Errors in the core of the emulator, crashes of the app itself
    // and it giving up on purpose can't be.
    let tolerable = ["src/frameworks/", "src/libc/", "src/objc/", "src/modern/", "src/mem.rs"]
        .iter()
        .any(|part| file.contains(part))
        && !file.ends_with("modern/system.rs");
    if let Ok(mut last) = LAST_PANIC.try_lock() {
        *last = Some((format!("{message} ({file}:{line})"), tolerable));
    }
}

/// Whether the app can continue after the panic that just happened.
pub fn is_tolerable_panic() -> bool {
    const LIMIT: usize = 1000;
    static COUNT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let Some((message, true)) = LAST_PANIC.lock().unwrap().take() else {
        return false;
    };
    report_missing(format!("feature: {message}"));
    COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed) < LIMIT
}

/// Some constants are missing because nobody has got around to adding them. If
/// the name looks like that of a string constant (notification names,
/// dictionary keys and so on), then using the name as the value is nearly
/// always right, or at least harmless.
pub fn guess_string_constant(symbol: &str) -> Option<&'static str> {
    static GUESSED: Mutex<Option<HashMap<String, &'static str>>> = Mutex::new(None);

    let name = symbol.strip_prefix('_')?;
    const PREFIXES: &[&str] = &[
        "NS", "UI", "kCF", "kCA", "kCG", "kCT", "kSec", "AV", "MP", "SK", "GK", "MF", "kUTType",
    ];
    const HINTS: &[&str] = &[
        "Notification", "Key", "Attribute", "Name", "Domain", "Mode", "Category", "Identifier",
        "Type", "Option", "Preset", "Exception", "Class",
    ];
    let looks_like_string = PREFIXES.iter().any(|prefix| name.starts_with(prefix))
        && (HINTS.iter().any(|hint| name.contains(hint)) || name.starts_with('k'));
    if !looks_like_string {
        return None;
    }
    let mut guessed = GUESSED.lock().unwrap();
    let guessed = guessed.get_or_insert_with(HashMap::new);
    Some(
        guessed
            .entry(name.to_string())
            .or_insert_with(|| Box::leak(name.to_string().into_boxed_str())),
    )
}
