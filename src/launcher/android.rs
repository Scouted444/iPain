/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Talking to `LibraryActivity.java`, which does what only Java can do.

use crate::paths;
use std::ffi::c_int;
use std::path::PathBuf;

/// Let the user pick apps. They get copied to `incoming`.
pub const PICK_FILES: u32 = 0x8001;
/// Start another process with an app. Needs the arguments for it.
pub const PLAY: u32 = 0x8002;
/// Show a text file. Needs its path.
pub const SHOW_TEXT: u32 = 0x8003;

/// Messages can only have a number, so the rest is in a file.
pub fn send(message: u32, arguments: &[String]) {
    extern "C" {
        fn SDL_AndroidSendMessage(command: u32, param: c_int) -> c_int;
    }
    let path = paths::user_data_base_path().join("request.txt");
    if let Err(e) = std::fs::write(&path, arguments.join("\n")) {
        log!("Warning: can't write {}: {}", path.display(), e);
    }
    // SAFETY: It can be called from every thread.
    unsafe { SDL_AndroidSendMessage(message, 0) };
}

/// Get files that the user has picked. Each one is returned once.
pub fn new_files() -> Vec<PathBuf> {
    let base = paths::user_data_base_path();
    let files = std::fs::read_dir(base.join("incoming"));
    files
        .into_iter()
        .flatten()
        .filter_map(|entry| Some(entry.ok()?.path()))
        // It has another name while it's being copied.
        .filter(|path| path.extension().is_some_and(|extension| extension == "ipa"))
        .filter_map(|path| {
            // Adding an app copies it again, unless it's in the right place.
            let folder = base.join("incoming/ready");
            std::fs::create_dir_all(&folder).ok()?;
            let to = folder.join(path.file_name()?);
            std::fs::rename(&path, &to).ok()?;
            Some(to)
        })
        .collect()
}
