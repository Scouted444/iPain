#!/bin/sh
# Build the support library for 64-bit apps. Needs clang and LLVM's lld, on any
# operating system. The result is checked in, so that building iPain itself
# doesn't need this.
set -e
cd "$(dirname "$0")"
CLANG=${CLANG:-clang} LLD=${LLD:-ld64.lld} OUT=$(mktemp -d)
$CLANG -target arm64-apple-ios13 -ffreestanding -fblocks -Os -w -I. -c System.c -o "$OUT/System.o"
for f in Layout Gestures Foundation Drawing Controls Containers Scroll Tables Metal MetalKit Constants Exceptions Media Devices Core Dispatch Text Dates Locales; do
	$CLANG -target arm64-apple-ios13 -fobjc-arc -fblocks -Os -w -I. -c $f.m -o "$OUT/$f.o"
done
$LLD -arch arm64 -dylib -platform_version ios 13.0 13.0 -undefined dynamic_lookup -install_name /usr/lib/libipain.dylib -o libipain.dylib "$OUT"/*.o
rm -r "$OUT"
