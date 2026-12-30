#!/bin/sh
# Build the support library for 64-bit apps. Needs clang and LLVM's lld, on any
# operating system. The result is checked in, so that building iPain itself
# doesn't need this.
set -e
cd "$(dirname "$0")"
CLANG=${CLANG:-clang} LLD=${LLD:-ld64.lld} OUT=$(mktemp -d)
$CLANG -target arm64-apple-ios13 -ffreestanding -fblocks -Os -w -I. -c System.c -o "$OUT/System.o"
$CLANG -target arm64-apple-ios13 -ffreestanding -fno-builtin -fblocks -Os -w -I. -c Libc.c -o "$OUT/Libc.o"
$CLANG -target arm64-apple-ios13 -ffreestanding -Os -w -c Crypto.c -o "$OUT/Crypto.o"
$CLANG -target arm64-apple-ios13 -ffreestanding -Os -w -c Decimal.c -o "$OUT/Decimal.o"
$CLANG -target arm64-apple-ios13 -ffreestanding -Os -w -c Companion.c -o "$OUT/Companion.o"
$CLANG -target arm64-apple-ios13 -ffreestanding -O2 -w -c Accelerate.c -o "$OUT/Accelerate.o"
$CLANG -target arm64-apple-ios13 -std=c++14 -nostdinc++ -ffreestanding -fno-rtti -fno-exceptions -Os -w -c OldStdCxx.cpp -o "$OUT/OldStdCxx.o"
for f in Layout Gestures Foundation Drawing Controls Containers Scroll Tables Metal MetalKit GLKit Constants Exceptions Media Devices Core Dispatch Text Dates Locales Services Patterns CoreMore FoundationMore KitMore Decimals Extras Forwarding Operations AttributedStrings Complete CompleteMore Abstract Images KitComplete Properties Video Controllers; do
	$CLANG -target arm64-apple-ios13 -fobjc-arc -fblocks -Os -w -I. -c $f.m -o "$OUT/$f.o"
done
# The files from musl include headers of the C library. All of them are shim.h.
mkdir "$OUT/include"
for h in assert complex ctype endian errno features fenv getopt iconv inttypes langinfo libgen math regex search stdio stdlib string strings unistd wchar wctype atomic fp_arch intscan locale_impl shgetc stdio_impl; do echo '#include "shim.h"' > "$OUT/include/$h.h"; done
for f in musl/*.c; do
	$CLANG -target arm64-apple-ios13 -ffreestanding -fno-builtin -ffp-contract=off -Os -w -I"$OUT/include" -Imusl -c "$f" -o "$OUT/musl_$(basename "$f" .c).o"
done
$LLD -arch arm64 -dylib -platform_version ios 13.0 13.0 -undefined dynamic_lookup -install_name /usr/lib/libipain.dylib -o libipain.dylib "$OUT"/*.o
rm -r "$OUT"
