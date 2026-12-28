#!/bin/sh
# Build the support library for 64-bit apps. Needs clang and LLVM's lld, on any
# operating system. The result is checked in, so that building ipasim itself
# doesn't need this.
set -e
cd "$(dirname "$0")"
CLANG=${CLANG:-clang} LLD=${LLD:-ld64.lld} OUT=$(mktemp -d)
for f in Layout Gestures Foundation Drawing Controls Containers Scroll Tables Metal MetalKit; do
	$CLANG -target arm64-apple-ios13 -fobjc-arc -fblocks -Os -w -I. -c $f.m -o "$OUT/$f.o"
done
$LLD -arch arm64 -dylib -platform_version ios 13.0 13.0 -undefined dynamic_lookup -install_name /usr/lib/libipasim.dylib -o libipasim.dylib "$OUT"/*.o
rm -r "$OUT"
