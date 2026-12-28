#!/bin/bash
# Build the test apps that come with Cocos2d-x, for trying iPain's OpenGL ES.
set -x
mkdir -p out; OUT=$PWD/out
curl -sL https://codeload.github.com/cocos2d/cocos2d-x/zip/refs/tags/cocos2d-x-3.17.2 -o c.zip && unzip -q c.zip && mv cocos2d-x-cocos2d-x-3.17.2 cocos
curl -sL https://codeload.github.com/cocos2d/cocos2d-x-3rd-party-libs-bin/zip/refs/tags/v3-deps-158 -o d.zip && unzip -q d.zip && cp -R cocos2d-x-3rd-party-libs-bin-3-deps-158/* cocos/external/ || cp -R cocos2d-x-3rd-party-libs-bin-*/* cocos/external/
cd cocos; cat cmake/ios.toolchain.cmake | head -80
for f in $(grep -rl "std::unary_function\|std::binary_function\|random_shuffle\|mem_fun\|bind2nd\|auto_ptr" cocos extensions external tests/cpp-tests/Classes --include=*.h --include=*.cpp --include=*.mm | head -20); do echo "old C++: $f"; done
mkdir b; cd b
FLAGS="-Wno-everything -D_LIBCPP_ENABLE_CXX17_REMOVED_UNARY_BINARY_FUNCTION -D_LIBCPP_ENABLE_CXX17_REMOVED_FEATURES"
cmake .. -GXcode -DCMAKE_TOOLCHAIN_FILE=../cmake/ios.toolchain.cmake -DCMAKE_POLICY_VERSION_MINIMUM=3.5 -DBUILD_LUA_LIBS=OFF -DBUILD_JS_LIBS=OFF -DIOS_ARCH=arm64 -DIOS_DEPLOYMENT_TARGET=12.0 "-DCMAKE_CXX_FLAGS=$FLAGS" "-DCMAKE_C_FLAGS=-Wno-everything" 2>&1 | tail -40
for t in cpp-empty-test cpp-tests; do
	xcodebuild -project *.xcodeproj -target $t -configuration Release -sdk iphoneos ARCHS=arm64 ONLY_ACTIVE_ARCH=NO VALID_ARCHS=arm64 IPHONEOS_DEPLOYMENT_TARGET=12.0 CODE_SIGNING_ALLOWED=NO CODE_SIGNING_REQUIRED=NO GCC_TREAT_WARNINGS_AS_ERRORS=NO -quiet > $OUT/$t.txt 2>&1; grep -E "error|BUILD" $OUT/$t.txt | head -30
	app=$(find . -name "$t.app" -type d | head -1); [ -n "$app" ] && mkdir -p p/$t/Payload && cp -R "$app" p/$t/Payload/ && (cd p/$t && zip -qry $OUT/$t.ipa Payload)
done
ls -la $OUT
