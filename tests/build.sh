#!/bin/bash
# Test apps that need Apple's compilers
set -ex
mkdir -p out/SwiftTest.app
xcrun -sdk iphoneos swiftc -target arm64-apple-ios14.0 -O -parse-as-library tests/swift/main.swift -o out/SwiftTest.app/SwiftTest
cat > out/SwiftTest.app/Info.plist <<P
<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict><key>CFBundleExecutable</key><string>SwiftTest</string><key>CFBundleIdentifier</key><string>ipain.test.SwiftTest</string><key>CFBundleName</key><string>SwiftTest</string><key>CFBundleDisplayName</key><string>SwiftTest</string><key>CFBundleVersion</key><string>1</string><key>MinimumOSVersion</key><string>14.0</string><key>UIDeviceFamily</key><array><integer>1</integer></array></dict></plist>
P
xcrun metal --version || (xcodebuild -downloadComponent MetalToolchain && xcrun metal --version) || true
xcrun -sdk iphoneos metal -std=ios-metal2.3 -mios-version-min=14.0 tests/metal/shaders.metal -o out/shaders.metallib
ls -laR out
