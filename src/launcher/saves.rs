/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Saved games: exporting them to a file, importing them, and giving them to
//! another copy of the same app.
//!
//! Apps have a folder each, by identifier. A new version of an app usually has
//! the same identifier, so it continues with what's there. But whoever has
//! packed it could have changed that, and then it starts from scratch.

use crate::paths;
use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Component, Path, PathBuf};

/// Says which app a save is from.
const LABEL: &str = "iPain save.txt";

/// The parts of an app's folder that matter
const FOLDERS: [&str; 2] = ["Documents", "Library"];

/// Apps can get these again, and they can be large.
const LEFT_OUT: [&str; 4] = [
    "Library/Caches",
    "Library/UnityCache",
    "Library/Saved Application State",
    "Library/SplashBoard",
];

pub fn folder(identifier: &str) -> PathBuf {
    paths::user_data_base_path()
        .join(paths::SANDBOX_DIR)
        .join(identifier)
}

/// Get all files of a save, relative to the folder.
fn files(folder: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut res = Vec::new();
    let mut remaining: Vec<PathBuf> = FOLDERS.iter().map(PathBuf::from).collect();
    while let Some(relative) = remaining.pop() {
        let path = folder.join(&relative);
        if !path.is_dir() || LEFT_OUT.iter().any(|other| relative == Path::new(other)) {
            continue;
        }
        for entry in std::fs::read_dir(path)? {
            let entry = entry?;
            let kind = entry.file_type()?;
            if kind.is_dir() {
                remaining.push(relative.join(entry.file_name()));
            } else if kind.is_file() {
                res.push(relative.join(entry.file_name()));
            }
        }
    }
    res.sort();
    Ok(res)
}

pub fn exists(folder: &Path) -> bool {
    files(folder).is_ok_and(|files| !files.is_empty())
}

/// What a file with a save should be called
pub fn file_name(name: &str, version: &str) -> String {
    let name: String = format!("{name} {version} save.zip")
        .chars()
        .filter(|&c| !c.is_control() && !"\\/:*?\"<>|".contains(c))
        .collect();
    name.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn write(folder: &Path, identifier: &str, to: &Path) -> Result<(), String> {
    let failed = |e: &dyn std::fmt::Display| format!("Couldn't export the save: {e}");
    let files = files(folder).map_err(|e| failed(&e))?;
    let mut zip = zip::ZipWriter::new(BufWriter::new(File::create(to).map_err(|e| failed(&e))?));
    let options = zip::write::FileOptions::default();
    zip.start_file(LABEL, options).map_err(|e| failed(&e))?;
    writeln!(zip, "{identifier}").map_err(|e| failed(&e))?;
    for relative in files {
        let mut file = File::open(folder.join(&relative)).map_err(|e| failed(&e))?;
        let is_large = file.metadata().is_ok_and(|data| data.len() >= u32::MAX as u64);
        let name: Vec<_> = relative.iter().map(|part| part.to_string_lossy()).collect();
        zip.start_file(name.join("/"), options.large_file(is_large))
            .map_err(|e| failed(&e))?;
        std::io::copy(&mut file, &mut zip).map_err(|e| failed(&e))?;
    }
    let mut file = zip.finish().map_err(|e| failed(&e))?;
    file.flush().map_err(|e| failed(&e))
}

pub fn export(folder: &Path, identifier: &str, to: &Path) -> Result<(), String> {
    if let Some(parent) = to.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    // There shouldn't be half a save if there isn't enough space.
    let part = to.with_extension("part");
    let result = write(folder, identifier, &part).and_then(|()| {
        std::fs::rename(&part, to).map_err(|e| format!("Couldn't export the save: {e}"))
    });
    if result.is_err() {
        let _ = std::fs::remove_file(part);
    }
    result
}

/// Where a file belongs, if it's part of a save. Other programs put everything
/// into one more folder.
fn place(path: &Path) -> Option<PathBuf> {
    let parts: Vec<_> = path.components().collect();
    if parts.first()?.as_os_str() == "__MACOSX" {
        return None;
    }
    let start = parts
        .iter()
        .take(2)
        .position(|part| FOLDERS.iter().any(|folder| part.as_os_str() == *folder))?;
    let place: PathBuf = parts[start..].iter().collect();
    let is_normal = parts.iter().all(|part| matches!(part, Component::Normal(_)));
    let is_left_out = LEFT_OUT.iter().any(|other| place.starts_with(other));
    (is_normal && !is_left_out && parts.len() > start + 1).then_some(place)
}

/// Settings are in a file with the app's identifier as its name.
fn rename_settings(folder: &Path, old: Option<&str>, new: &str) -> std::io::Result<()> {
    let settings = folder.join("Library/Preferences");
    let wanted = settings.join(format!("{new}.plist"));
    let found = match old {
        Some(old) => settings.join(format!("{old}.plist")),
        None => {
            // It isn't from iPain. If there's only one, it must be that.
            let all: Vec<PathBuf> = std::fs::read_dir(&settings)
                .into_iter()
                .flatten()
                .filter_map(|entry| Some(entry.ok()?.path()))
                .filter(|path| path.extension().is_some_and(|extension| extension == "plist"))
                .collect();
            match &all[..] {
                [only] => only.clone(),
                _ => return Ok(()),
            }
        }
    };
    if found != wanted && found.exists() {
        std::fs::rename(found, wanted)?;
    }
    Ok(())
}

/// Put a complete save in the place of another one.
fn replace(new: &Path, folder: &Path) -> std::io::Result<()> {
    let old = with_suffix(folder, "old");
    let _ = std::fs::remove_dir_all(&old);
    if folder.exists() {
        std::fs::rename(folder, &old)?;
    }
    if let Err(e) = std::fs::rename(new, folder) {
        let _ = std::fs::rename(&old, folder);
        return Err(e);
    }
    let _ = std::fs::remove_dir_all(&old);
    Ok(())
}

/// Identifiers contain dots, so this isn't the same as changing the extension.
fn with_suffix(folder: &Path, suffix: &str) -> PathBuf {
    let mut name = folder.as_os_str().to_owned();
    name.push(format!(" {suffix}"));
    PathBuf::from(name)
}

fn read(from: &Path, to: &Path) -> Result<Option<String>, String> {
    let file_name = from.file_name().unwrap_or_default().to_string_lossy();
    let no_save = || format!("{file_name} doesn't contain a saved game.");
    let failed = |e: &dyn std::fmt::Display| format!("Couldn't import the save: {e}");
    let file = File::open(from).map_err(|e| failed(&e))?;
    let mut zip = zip::ZipArchive::new(BufReader::new(file)).map_err(|_| no_save())?;
    let mut label = None;
    let mut is_empty = true;
    for i in 0..zip.len() {
        let mut file = zip.by_index(i).map_err(|e| failed(&e))?;
        if file.name() == LABEL {
            let mut text = String::new();
            let _ = (&mut file).take(1000).read_to_string(&mut text);
            label = text.lines().next().map(|line| line.trim().to_string());
            continue;
        }
        let Some(place) = file.enclosed_name().and_then(place) else {
            continue;
        };
        let path = to.join(place);
        if file.is_dir() {
            std::fs::create_dir_all(path).map_err(|e| failed(&e))?;
            continue;
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| failed(&e))?;
        }
        let mut out = File::create(path).map_err(|e| failed(&e))?;
        std::io::copy(&mut file, &mut out).map_err(|e| failed(&e))?;
        is_empty = false;
    }
    if is_empty {
        return Err(no_save());
    }
    Ok(label)
}

/// Replace the save of an app with one from a file.
pub fn import(from: &Path, folder: &Path, identifier: &str) -> Result<(), String> {
    let new = with_suffix(folder, "new");
    let _ = std::fs::remove_dir_all(&new);
    let result = read(from, &new).and_then(|label| {
        rename_settings(&new, label.as_deref(), identifier)
            .and_then(|()| replace(&new, folder))
            .map_err(|e| format!("Couldn't import the save: {e}"))
    });
    let _ = std::fs::remove_dir_all(&new);
    result
}

/// Let an app continue with the save of another one, which keeps it too.
pub fn copy(from: (&Path, &str), to: (&Path, &str)) -> Result<(), String> {
    let new = with_suffix(to.0, "new");
    let _ = std::fs::remove_dir_all(&new);
    let copy_all = || {
        for relative in files(from.0)? {
            let path = new.join(&relative);
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::copy(from.0.join(&relative), path)?;
        }
        rename_settings(&new, Some(from.1), to.1)?;
        replace(&new, to.0)
    };
    let result = copy_all().map_err(|e| format!("Couldn't copy the save: {e}"));
    let _ = std::fs::remove_dir_all(&new);
    result
}

/// Whether two names are probably of the same app, although one of them has
/// additions like "+", "Mod" or an emoji
pub fn is_same_name(a: &str, b: &str) -> bool {
    let words = |name: &str| -> Vec<String> {
        name.to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .map(str::to_string)
            .collect()
    };
    let (a, b) = (words(a), words(b));
    let (short, long) = if a.len() < b.len() { (a, b) } else { (b, a) };
    let extra = ["mod", "modded", "hack", "hacked", "cracked", "clone", "copy", "ipa"];
    !short.is_empty()
        && long.starts_with(&short)
        && long[short.len()..].iter().all(|word| {
            extra.contains(&word.as_str()) || word.trim_start_matches('v').parse::<u32>().is_ok()
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temporary(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("ipain-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        path
    }
    fn put(folder: &Path, file: &str, text: &str) {
        let path = folder.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    fn get(folder: &Path, file: &str) -> Option<String> {
        std::fs::read_to_string(folder.join(file)).ok()
    }

    #[test]
    fn save_survives_another_identifier() {
        let base = temporary("save");
        let (old, new) = (base.join("com.a.game"), base.join("com.b.game"));
        put(&old, "Documents/slot 1/world.dat", "progress");
        put(&old, "Library/Preferences/com.a.game.plist", "settings");
        put(&old, "Library/Caches/big", "again");
        put(&old, "tmp/x", "x");
        put(&new, "Documents/start.dat", "from scratch");
        let file = base.join("Game 1.0 save.zip");
        export(&old, "com.a.game", &file).unwrap();
        import(&file, &new, "com.b.game").unwrap();
        assert_eq!(get(&new, "Documents/slot 1/world.dat").unwrap(), "progress");
        assert_eq!(get(&new, "Library/Preferences/com.b.game.plist").unwrap(), "settings");
        assert_eq!(get(&new, "Library/Preferences/com.a.game.plist"), None);
        assert_eq!(get(&new, "Library/Caches/big"), None);
        assert_eq!(get(&new, "Documents/start.dat"), None);

        let third = base.join("com.c.game");
        assert!(!exists(&third));
        copy((&old, "com.a.game"), (&third, "com.c.game")).unwrap();
        assert!(exists(&third) && exists(&old));
        assert_eq!(get(&third, "Library/Preferences/com.c.game.plist").unwrap(), "settings");
        // Nothing else is left.
        assert_eq!(std::fs::read_dir(&base).unwrap().count(), 4);
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn bad_file_keeps_the_save() {
        let base = temporary("bad");
        let folder = base.join("com.a.game");
        put(&folder, "Documents/world.dat", "progress");
        put(&base, "a.zip", "not a zip file");
        assert!(import(&base.join("a.zip"), &folder, "com.a.game").is_err());
        let mut zip = zip::ZipWriter::new(File::create(base.join("b.zip")).unwrap());
        for name in ["../Documents/a", "Payload/App.app/Info.plist", "x/../../Library/b"] {
            zip.start_file(name, Default::default()).unwrap();
        }
        zip.finish().unwrap();
        assert!(import(&base.join("b.zip"), &folder, "com.a.game").is_err());
        assert_eq!(get(&folder, "Documents/world.dat").unwrap(), "progress");
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn places() {
        let at = |path: &str| place(Path::new(path));
        assert_eq!(at("Documents/a/b"), Some("Documents/a/b".into()));
        assert_eq!(at("com.a.game/Library/x"), Some("Library/x".into()));
        assert_eq!(at("com.a.game/tmp/x"), None);
        assert_eq!(at("__MACOSX/Documents/x"), None);
        assert_eq!(at("Library/Caches/x"), None);
        assert_eq!(at("Documents"), None);
    }

    #[test]
    fn names() {
        assert!(is_same_name("Sasquatch", "Sasquatch \u{2728}"));
        assert!(is_same_name("Sasquatch", "Sasquatch v2 Mod"));
        assert!(!is_same_name("Sasquatch", "Sasquatch Racing"));
        assert!(!is_same_name("2048", "Tiles"));
        assert_eq!(file_name("A: B", "1.0"), "A B 1.0 save.zip");
    }
}
