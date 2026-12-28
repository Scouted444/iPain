#!/bin/bash
# The Swift runtime from swift.org's own (Apache-licensed) toolchains
set -ex
get() { # version, output
	curl -fsSL -o swift.pkg https://download.swift.org/swift-$1-release/xcode/swift-$1-RELEASE/swift-$1-RELEASE-osx.pkg
	rm -rf x; pkgutil --expand-full swift.pkg x >/dev/null
	mkdir -p out/$2
	for f in $(find x -type f -path "*/usr/lib/swift/iphoneos/*.dylib"); do
		lipo "$f" -thin arm64 -output out/$2/$(basename $f) 2>/dev/null || cp "$f" out/$2/
	done
	find x -name "LICENSE*" | head -3
}
get 6.0.3 core
# The last version in which the parts for Apple's frameworks were still open
for v in 5.3.3 5.2.5 5.1.5; do get $v overlays-$v || true; done
ls -laR out
