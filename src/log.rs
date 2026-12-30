/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Logging and terminal output macros.

use std::fs::File;
use std::sync::LazyLock;

/// Environment variable with the path of the log file, if it's not the usual one
pub const LOG_FILE_VARIABLE: &str = "IPAIN_LOG";

/// Get a handle to the log file. This is only for use by logging macros!
///
/// All the logging macros print to stderr or (on Android) logcat, but this
/// is not convenient for users who aren't accustomed to command-line tools or
/// who don't have access to ADB, so we also write to a log file.
pub fn get_log_file() -> &'static File {
    static LOG_FILE: LazyLock<File> = LazyLock::new(|| {
        // The library gives each app its own log.
        let path = std::env::var_os(LOG_FILE_VARIABLE).map_or_else(
            || crate::paths::user_data_base_path().join("iPain_log.txt"),
            std::path::PathBuf::from,
        );
        File::create(path).unwrap()
    });

    &LOG_FILE
}

/// SDL's function would also write to stderr, which ends up in the log file.
#[cfg(target_os = "android")]
pub fn write_to_logcat(text: &str) {
    use std::ffi::{c_char, c_int, CString};
    #[link(name = "log")]
    extern "C" {
        fn __android_log_write(priority: c_int, tag: *const c_char, text: *const c_char) -> c_int;
    }
    const INFO: c_int = 4;
    let text = CString::new(text.replace('\0', "")).unwrap_or_default();
    // SAFETY: Both are valid strings.
    unsafe { __android_log_write(INFO, c"iPain".as_ptr(), text.as_ptr()) };
}

/// Some apps look for the same missing file hundreds of times in a row. That
/// takes time, and nobody finds anything else in the log then.
pub fn write_line(line: &str) {
    use std::sync::Mutex;
    static LAST: Mutex<(String, usize)> = Mutex::new((String::new(), 0));
    // It's locked if there's a panic while writing. Then every line matters.
    let Ok(mut last) = LAST.try_lock() else {
        write_to_all(line);
        return;
    };
    if last.0 == line && !line.is_empty() {
        last.1 += 1;
        return;
    }
    let repeated = std::mem::take(&mut last.1);
    last.0.clear();
    last.0.push_str(line);
    drop(last);
    if repeated > 0 {
        write_to_all(&format!("(that line {repeated} more times)"));
    }
    write_to_all(line);
}

fn write_to_all(line: &str) {
    #[cfg(target_os = "android")]
    write_to_logcat(line);
    #[cfg(not(target_os = "android"))]
    eprintln!("{line}");

    use std::io::Write;
    let _ = get_log_file().write_all(format!("{line}\n").as_bytes());
}

/// Prints a log message unconditionally. Use this for errors or warnings.
///
/// The message is prefixed with the module path, so it is clear where it comes
/// from.
macro_rules! log {
    ($($arg:tt)+) => {
        echo!("{}: {}", module_path!(), format_args!($($arg)+));
    }
}

/// Same as [log], but silently fails on panic instead of
/// panicking.
macro_rules! log_no_panic {
    ($($arg:tt)+) => {
        echo_no_panic!("{}: {}", module_path!(), format_args!($($arg)+));
    }
}

/// Like [log], but prints the message only if debugging is enabled for the
/// module where it is used. This can be used for verbose things only needed
/// when debugging.
macro_rules! log_dbg {
    ($($arg:tt)+) => {
        if $crate::log::ENABLED_MODULES.contains(&module_path!()) {
            log!($($arg)*);
        }
    }
}

/// Like [log], but messages only log once and cannot have formatting.
/// To be used for log messages that are known to spam the log file (like those
/// logged every frame).
macro_rules! log_once {
    ($msg:literal) => {{
        static LOG_ONCE: std::sync::Once = std::sync::Once::new();
        LOG_ONCE.call_once(|| {
            log!("{} [this log will only be shown once]", $msg);
        });
    }};
}

/// Print a message (with implicit newline). This should be used for all
/// touchHLE output that isn't coming from the app itself.
///
/// Prefer use [log] or [log_dbg] for errors and warnings during emulation.
macro_rules! echo {
    ($($arg:tt)+) => {
        {
            $crate::log::write_line(&format!($($arg)+));
        }
    };
    () => {
        {
            #[cfg(target_os = "android")]
            {
                $crate::log::write_to_logcat("");
            }
            #[cfg(not(target_os = "android"))]
            eprintln!("");

            use std::io::Write;
            let _ = $crate::log::get_log_file().write_all(b"\n");
        }
    }
}

/// Same as [echo], but silently fails on panic instead of
/// panicking.
macro_rules! echo_no_panic {
    ($($arg:tt)*) => {
        {
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                echo!($($arg)*);
            }));
        }
    }
}

/// Put modules to enable [log_dbg] for here, e.g. "ipain::mem" to see when
/// memory is allocated and freed.
pub const ENABLED_MODULES: &[&str] = &[];
