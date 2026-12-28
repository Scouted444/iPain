#!/bin/bash
# The Swift runtime from swift.org's own (Apache-licensed) toolchain
set -ex
V=${1:-6.0.3}
curl -sSL -o swift.pkg https://download.swift.org/swift-$V-release/xcode/swift-$V-RELEASE/swift-$V-RELEASE-osx.pkg
pkgutil --expand-full swift.pkg x >/dev/null
find x -type d -name "iphoneos*" 
T=$(find x -type d -path "*/usr/lib/swift/iphoneos" | head -1)
ls -la "$T" "$T/../../swift-5.0/iphoneos" "$T/../../swift-5.5/iphoneos" || true
mkdir -p out
for f in "$T"/*.dylib "$T"/../../swift-5.*/iphoneos/*.dylib; do
	[ -f "$f" ] || continue
	d=out/$(basename $(dirname $(dirname "$f"))); mkdir -p $d
	lipo "$f" -thin arm64 -output $d/$(basename $f) || cp "$f" $d/
done
find x -name "LICENSE*" -path "*swift*" | head
ls -laR out
