/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Apps in the library: finding out what they need, adding and removing them,
//! and explaining what went wrong.

use crate::bundle::Bundle;
use crate::fs::BundleData;
use crate::image::Image;
use crate::{mach_o64, paths};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Verdict {
    /// Nothing found that speaks against it
    Good,
    Doubtful,
    Bad,
}

pub struct App {
    pub path: PathBuf,
    pub name: String,
    pub identifier: String,
    pub version: String,
    pub minimum_os: String,
    pub kind: &'static str,
    pub icon: Option<Image>,
    pub verdict: Verdict,
    pub reason: String,
    /// It's pointless to even try.
    pub is_encrypted: bool,
}

/// What an app is like, as far as it matters for whether it runs
#[derive(Default)]
struct Facts {
    architectures: mach_o64::Architectures,
    is_encrypted: bool,
    libraries: Vec<String>,
    frameworks: Vec<String>,
    /// Major version of iOS
    minimum_os: u32,
    has_storyboard: bool,
    needs_opengl_es_2: bool,
}

fn judge(facts: &Facts) -> (Verdict, String) {
    let uses = |name: &str| {
        facts
            .libraries
            .iter()
            .chain(&facts.frameworks)
            .any(|library| library.contains(name))
    };
    let (verdict, reason) = if facts.is_encrypted {
        (
            Verdict::Bad,
            "This copy is encrypted by the App Store, so nothing except an iPhone can open it.",
        )
    } else if !facts.architectures.arm32 && !facts.architectures.arm64 {
        (Verdict::Bad, "There's no code for an iPhone in this app.")
    } else if uses("UnityFramework") {
        (
            Verdict::Doubtful,
            "Made with Unity. Some of these games run, others stop early. The first start can take a minute.",
        )
    } else if uses("SwiftUI") {
        (
            Verdict::Bad,
            "Made with SwiftUI. That only exists as part of iOS, and iPain has just enough of it to start other kinds of apps.",
        )
    } else if uses("libswiftCore") {
        (
            Verdict::Doubtful,
            "Written in Swift. The language works, but many newer parts of iOS that such apps use are missing.",
        )
    } else if facts.minimum_os > 15 {
        (
            Verdict::Doubtful,
            "Needs a newer iOS than iPain knows about (15).",
        )
    } else if facts.has_storyboard {
        (
            Verdict::Doubtful,
            "Its screens come from a storyboard, which iPain can't load yet. They may be empty.",
        )
    } else if facts.needs_opengl_es_2 && !facts.architectures.arm64 {
        (
            Verdict::Doubtful,
            "A 32-bit app that needs OpenGL ES 2. That has only been tried with 64-bit apps.",
        )
    } else if !facts.architectures.arm64 && facts.minimum_os > 4 {
        (
            Verdict::Doubtful,
            "A 32-bit app for iOS 5 or later. Many things from that time are missing.",
        )
    } else {
        (Verdict::Good, "")
    };
    (verdict, reason.to_string())
}

/// Read an .ipa file or .app folder.
pub fn inspect(path: &Path) -> Result<App, String> {
    // Damaged apps can cause panics in many places. One of those shouldn't
    // close the whole library.
    std::panic::catch_unwind(|| inspect_inner(path))
        .unwrap_or_else(|_| Err("The information about the app in it is damaged.".to_string()))
}
fn inspect_inner(path: &Path) -> Result<App, String> {
    let data = BundleData::open_any(path).map_err(|e| {
        log!("Couldn't open {}: {}", path.display(), e);
        "This isn't an iPhone app, or the file is damaged.".to_string()
    })?;
    let (bundle, fs) = Bundle::new_bundle_and_fs_from_host_path(data, /* read_only: */ true)
        .map_err(|e| {
            log!("Couldn't open {}: {}", path.display(), e);
            "There's no iPhone app in this file.".to_string()
        })?;
    let executable = fs
        .read(bundle.executable_path())
        .map_err(|_| "The app's program is missing from this file.".to_string())?;
    let frameworks = fs
        .enumerate(&bundle.bundle_path().join("Frameworks"))
        .map(|items| items.map(|item| item.to_string()).collect())
        .unwrap_or_default();
    let minimum_os = bundle.minimum_os_version().unwrap_or("").to_string();
    let capabilities = bundle.required_device_capabilities();
    let scenes = bundle.info("UIApplicationSceneManifest");
    let facts = Facts {
        architectures: mach_o64::architectures(&executable),
        is_encrypted: mach_o64::is_encrypted(&executable),
        libraries: mach_o64::required_libraries(&executable),
        frameworks,
        minimum_os: minimum_os
            .split('.')
            .next()
            .and_then(|major| major.parse().ok())
            .unwrap_or(0),
        has_storyboard: bundle.info("UIMainStoryboardFile").is_some()
            || format!("{scenes:?}").contains("UISceneStoryboardFile"),
        needs_opengl_es_2: ["opengles-2", "opengles-3"]
            .iter()
            .any(|capability| capabilities.contains(capability)),
    };
    let (verdict, reason) = judge(&facts);
    let name = [bundle.display_name(), bundle.bundle_name()]
        .into_iter()
        .find(|name| !name.is_empty())
        .unwrap_or("App")
        .to_string();
    let version = bundle
        .info("CFBundleShortVersionString")
        .and_then(|version| version.as_string())
        .unwrap_or(bundle.bundle_version())
        .to_string();
    Ok(App {
        path: path.to_path_buf(),
        name,
        identifier: bundle.bundle_identifier().to_string(),
        version,
        minimum_os,
        kind: match facts.architectures {
            mach_o64::Architectures {
                arm32: true,
                arm64: true,
            } => "32-bit and 64-bit",
            mach_o64::Architectures { arm64: true, .. } => "64-bit",
            _ => "32-bit",
        },
        icon: bundle.load_icon(&fs).ok(),
        verdict,
        reason,
        is_encrypted: facts.is_encrypted,
    })
}

pub fn apps_dir() -> PathBuf {
    paths::user_data_base_path().join(paths::APPS_DIR)
}

fn is_app(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("ipa") || extension == "app")
}

/// Paths of everything in the library
pub fn list() -> Vec<PathBuf> {
    let mut res: Vec<PathBuf> = std::fs::read_dir(apps_dir())
        .into_iter()
        .flatten()
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| is_app(path))
        .collect();
    res.sort();
    res
}

fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
    if !from.is_dir() {
        return std::fs::copy(from, to).map(|_| ());
    }
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        copy(&entry.path(), &to.join(entry.file_name()))?;
    }
    Ok(())
}
fn delete(path: &Path) -> std::io::Result<()> {
    if path.is_dir() {
        std::fs::remove_dir_all(path)
    } else {
        std::fs::remove_file(path)
    }
}

/// An identifier in a form that can be the name of a file
pub fn safe_name(identifier: &str) -> String {
    identifier
        .chars()
        .map(|c| match c {
            '.' | '-' | '_' => c,
            c if c.is_ascii_alphanumeric() => c,
            _ => '_',
        })
        .collect()
}

/// Copy an app into the library. `existing` are those that are already there:
/// adding one again replaces it.
pub fn add(from: &Path, existing: &[(String, PathBuf)]) -> Result<App, String> {
    let file_name = from.file_name().unwrap_or_default().to_string_lossy();
    if !is_app(from) {
        return Err(format!("{file_name} isn't an .ipa file."));
    }
    let mut app = inspect(from).map_err(|e| format!("Couldn't add {file_name}. {e}"))?;
    let extension = if from.is_dir() { "app" } else { "ipa" };
    let safe_name = safe_name(&app.identifier);
    let to = apps_dir().join(format!("{safe_name}.{extension}"));
    let failed = |e: std::io::Error| format!("Couldn't copy {file_name}: {e}");
    std::fs::create_dir_all(apps_dir()).map_err(failed)?;
    if from.canonicalize().ok() != to.canonicalize().ok() || !to.exists() {
        // Copy first, so that nothing is lost if that fails.
        let temporary = to.with_extension("part");
        let _ = delete(&temporary);
        // The activity on Android has already made a copy.
        let is_copy = from.parent().is_some_and(|folder| folder.ends_with("incoming/ready"));
        let copied = if is_copy {
            std::fs::rename(from, &temporary)
        } else {
            copy(from, &temporary)
        };
        if let Err(e) = copied {
            let _ = delete(&temporary);
            return Err(failed(e));
        }
        for (identifier, path) in existing {
            if *identifier == app.identifier && path.exists() {
                delete(path).map_err(failed)?;
            }
        }
        if to.exists() {
            delete(&to).map_err(failed)?;
        }
        std::fs::rename(&temporary, &to).map_err(failed)?;
    }
    app.path = to;
    Ok(app)
}

pub fn remove(app: &App) -> Result<(), String> {
    delete(&app.path).map_err(|e| format!("Couldn't remove {}: {e}", app.name))?;
    let _ = std::fs::remove_file(log_path(app));
    Ok(())
}

pub fn log_path(app: &App) -> PathBuf {
    let name = app.path.file_stem().unwrap_or_default().to_string_lossy();
    paths::user_data_base_path()
        .join(paths::LOGS_DIR)
        .join(format!("{name}.txt"))
}

/// What the log of the last run says
#[derive(Default, Debug, PartialEq)]
pub struct LastRun {
    /// Why it stopped, if that wasn't on purpose
    pub crash: Option<String>,
    /// Things the app wanted that iPain doesn't have
    pub missing: Vec<String>,
}
impl LastRun {
    /// The missing things that have a name that people can read. The others are
    /// optional, or have an encoded name. The log has all of them.
    pub fn readable_missing(&self) -> Vec<String> {
        let mut res: Vec<String> = Vec::new();
        for missing in &self.missing {
            if missing.starts_with("optional ") {
                continue;
            }
            let name = missing
                .split_once(' ')
                .map_or(missing.as_str(), |(_, name)| name);
            let is_encoded = ["$s", "_$s", "$S", "_$S", "_Z", "__Z", "_T0", "__T0"]
                .iter()
                .any(|prefix| name.starts_with(prefix));
            let name = name.strip_prefix('_').unwrap_or(name).to_string();
            if !is_encoded && !res.contains(&name) {
                res.push(name);
            }
        }
        res
    }
}

pub fn last_run(app: &App) -> Option<LastRun> {
    let log = std::fs::read(log_path(app)).ok()?;
    Some(explain(&String::from_utf8_lossy(&log)))
}
fn explain(log: &str) -> LastRun {
    let mut res = LastRun::default();
    // Most errors only make one message to an object fail and the app goes on.
    // The one it stopped at is followed by the state of the processor.
    let mut last_error: Option<String> = None;
    for line in log.lines() {
        if let Some(missing) = line.strip_prefix("[missing] ") {
            let missing = missing.trim().to_string();
            if !res.missing.contains(&missing) {
                res.missing.push(missing);
            }
        } else if line.starts_with("Panic at ") {
            // "Panic at src/file.rs:12:34: message"
            let message = line.splitn(4, ':').last().unwrap_or(line).trim();
            last_error = Some(message.to_string());
        } else if line.starts_with("Register state immediately after panic") {
            res.crash = last_error.take().or(res.crash);
        } else if let Some(message) = line.strip_prefix("Error: ") {
            res.crash.get_or_insert(message.to_string());
        }
    }
    if let (None, Some(error)) = (&res.crash, last_error) {
        let start = format!("feature: {error}");
        if !res.missing.iter().any(|missing| missing.starts_with(&start)) {
            res.crash = Some(error);
        }
    }
    res
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts() -> Facts {
        Facts {
            architectures: mach_o64::Architectures {
                arm32: false,
                arm64: true,
            },
            minimum_os: 13,
            ..Default::default()
        }
    }

    #[test]
    fn verdicts() {
        assert_eq!(judge(&facts()).0, Verdict::Good);
        let swift = Facts {
            libraries: vec!["/usr/lib/swift/libswiftCore.dylib".to_string()],
            ..facts()
        };
        assert_eq!(judge(&swift).0, Verdict::Doubtful);
        let swift_ui = Facts {
            libraries: vec!["/System/Library/Frameworks/SwiftUI.framework/SwiftUI".to_string()],
            ..facts()
        };
        assert_eq!(judge(&swift_ui).0, Verdict::Bad);
        let unity = Facts {
            libraries: swift_ui.libraries.clone(),
            frameworks: vec!["UnityFramework.framework".to_string()],
            ..facts()
        };
        assert_eq!(judge(&unity).0, Verdict::Doubtful);
        let encrypted = Facts {
            is_encrypted: true,
            ..facts()
        };
        assert_eq!(judge(&encrypted).0, Verdict::Bad);
    }

    #[test]
    fn explanations() {
        let log = "iPain\n[missing] function _foo\n[missing] function _foo\n\
                   Panic at src/a.rs:1:2: It broke: badly\n[missing] class Bar\n";
        assert_eq!(
            explain(log),
            LastRun {
                crash: Some("It broke: badly".to_string()),
                missing: vec!["function _foo".to_string(), "class Bar".to_string()],
            }
        );
        // One that didn't stop the app, and one that did
        let log = "Panic at src/a.rs:1:2: Small\n[missing] feature: Small (src/a.rs:1)\n\
                   Panic at src/a.rs:1:2: Small\nstill running\n";
        assert_eq!(explain(log).crash, None);
        let log = format!(
            "{log}Panic at src/mem.rs:1:2: Address 0\nPanic at src/b.rs:3:4: The app crashed\n\
             Register state immediately after panic:\n"
        );
        assert_eq!(explain(&log).crash.as_deref(), Some("The app crashed"));
        assert_eq!(explain("fine"), LastRun::default());
        let log = "[missing] optional $sSo6UIMenuC5UIKitE\n[missing] function _$s10Foundation\n\
                   [missing] function _foo\n[missing] method -[NSFoo bar]\n";
        assert_eq!(explain(log).readable_missing(), ["foo", "-[NSFoo bar]"]);
    }
}
