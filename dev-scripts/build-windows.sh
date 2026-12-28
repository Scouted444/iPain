#!/bin/sh
# Build ipasim for Windows on Linux, and put it into a folder and a .zip file
# with everything it needs. Needs Rust, mingw-w64, CMake and Boost's headers.
set -e
cd "$(dirname "$0")/.."
if [ ! -e vendor/boost/boost ]; then
	mkdir -p vendor/boost
	ln -s "${BOOST_HEADERS:-/usr/include/boost}" vendor/boost/boost
fi
cargo build --release --target x86_64-pc-windows-gnu
rm -rf target/ipasim-windows target/ipasim-windows.zip
out=target/ipasim-windows/ipasim
mkdir -p $out/apps
cp target/x86_64-pc-windows-gnu/release/ipasim.exe $out/
cp -r fonts dylibs default_options.txt ipasim_options.txt OPTIONS_HELP.txt $out/
cp demos/*.ipa $out/apps/
cp dev-scripts/README-windows.txt $out/README.txt
cp LICENSE $out/LICENSE-MPL-2.0.txt
cp dev-scripts/gpl-3.0.txt $out/LICENSE-GPL-3.0.txt
# This is the output of `ipasim --copyright`. Update it after changing libraries.
cp dev-scripts/LICENSES.txt $out/
(cd target/ipasim-windows && zip -qr ../ipasim-windows.zip ipasim)
ls -l target/ipasim-windows.zip
