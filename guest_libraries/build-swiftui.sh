#!/bin/sh
# Build the replacement for SwiftUI's app launching.
set -e
cd "$(dirname "$0")/.."
mkdir -p out
SDK=$(xcrun --sdk iphoneos --show-sdk-path)
xcrun --sdk iphoneos swiftc -O -swift-version 5 -parse-as-library -emit-library -module-name SwiftUI \
	-enable-library-evolution -target arm64-apple-ios13.0 -sdk "$SDK" \
	-Xlinker -install_name -Xlinker /System/Library/Frameworks/SwiftUI.framework/SwiftUI \
	-Xlinker -no_fixup_chains -o out/libswiftSwiftUI.dylib guest_libraries/swiftui/SwiftUI.swift
nm -gU out/libswiftSwiftUI.dylib > out/symbols.txt
otool -L out/libswiftSwiftUI.dylib
