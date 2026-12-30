/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Talking to `LibraryActivity.java`, which does what only Java can do.

use super::library::{self, App};
use crate::paths;
use std::ffi::c_int;
use std::path::PathBuf;

/// Let the user pick apps. They get copied to `incoming`.
pub const PICK_FILES: u32 = 0x8001;
/// Start another process with an app. Needs the arguments for it.
pub const PLAY: u32 = 0x8002;
/// Show a text file. Needs its path.
pub const SHOW_TEXT: u32 = 0x8003;

/// Ask the user whether an app should be on the home screen. Needs its path,
/// its log's path, its name, the path, width and height of its icon, and whether
/// that needs a letter.
pub const PIN: u32 = 0x8004;
/// Change whether the icon on the home screen works. Needs the path of the app,
/// and "yes" or "no".
pub const SET_PINNED: u32 = 0x8005;

/// Let the user pick a place for a file. Needs its path and a name.
pub const SAVE_FILE: u32 = 0x8006;
/// Let the user pick a save. Needs the safe name of the app that it's for. It
/// gets copied to `incoming` with that name.
pub const PICK_SAVE: u32 = 0x8007;

pub fn add_to_home_screen(app: &App) -> Result<(), String> {
    let placeholder;
    let icon = match &app.icon {
        Some(icon) => icon,
        None => {
            placeholder = super::placeholder_icon();
            &placeholder
        }
    };
    let path = paths::user_data_base_path().join("shortcut_icon.rgba");
    std::fs::write(&path, icon.pixels()).map_err(|e| format!("Couldn't save the icon: {e}"))?;
    let (width, height) = icon.dimensions();
    let arguments = [
        app.path.to_string_lossy().into_owned(),
        library::log_path(app).to_string_lossy().into_owned(),
        app.name.replace('\n', " "),
        path.to_string_lossy().into_owned(),
        width.to_string(),
        height.to_string(),
        // For the placeholder
        if app.icon.is_none() { "letter" } else { "" }.to_string(),
    ];
    send(PIN, &arguments);
    Ok(())
}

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
    take_incoming("ipa")
}

/// Get saves that the user has picked. Their names are those of the apps.
pub fn new_saves() -> Vec<PathBuf> {
    take_incoming("save")
}

fn take_incoming(wanted: &str) -> Vec<PathBuf> {
    let base = paths::user_data_base_path();
    let files = std::fs::read_dir(base.join("incoming"));
    files
        .into_iter()
        .flatten()
        .filter_map(|entry| Some(entry.ok()?.path()))
        // It has another name while it's being copied.
        .filter(|path| path.extension().is_some_and(|extension| extension == wanted))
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
