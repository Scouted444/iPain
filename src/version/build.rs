/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
use std::path::{Path, PathBuf};

fn rerun_if_changed(path: &Path) {
    println!("cargo:rerun-if-changed={}", path.to_str().unwrap());
}

pub fn main() {
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let package_root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = package_root.join("../..");

    // Upstream uses `git describe`, but its tags aren't ipasim's versions.
    let toml_version = std::env::var("CARGO_PKG_VERSION").unwrap();
    rerun_if_changed(&workspace_root.join("Cargo.toml"));
    std::fs::write(out_dir.join("version.txt"), toml_version).unwrap();
}
