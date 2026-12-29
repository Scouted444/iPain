#!/bin/sh
# Build iPain for Windows on Linux, and put it into a folder and a .zip file
# with everything it needs. Needs Rust, mingw-w64, CMake and Boost's headers.
set -e
cd "$(dirname "$0")/.."
if [ ! -e vendor/boost/boost ]; then
	mkdir -p vendor/boost
	ln -s "${BOOST_HEADERS:-/usr/include/boost}" vendor/boost/boost
fi
# This makes the emulator about a tenth faster, but takes several minutes.
export CARGO_PROFILE_RELEASE_LTO=fat CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1
cargo build --release --target x86_64-pc-windows-gnu
rm -rf target/iPain-windows target/iPain-windows.zip
out=target/iPain-windows/iPain
mkdir -p $out/apps
cp target/x86_64-pc-windows-gnu/release/iPain.exe $out/
cp -r fonts dylibs libraries64 default_options.txt iPain_options.txt OPTIONS_HELP.txt $out/
cp demos/*.ipa $out/apps/
cp dev-scripts/README-windows.txt $out/README.txt
cp LICENSE $out/LICENSE-MPL-2.0.txt
cp dev-scripts/gpl-3.0.txt $out/LICENSE-GPL-3.0.txt
# This is the output of `iPain --copyright`. Update it after changing libraries.
cp dev-scripts/LICENSES.txt $out/
(cd target/iPain-windows && zip -qr ../iPain-windows.zip iPain)
ls -l target/iPain-windows.zip
