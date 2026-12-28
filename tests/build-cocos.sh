#!/bin/bash
# Build the test apps that come with Cocos2d-x, for trying iPain's OpenGL ES.
set -x
mkdir -p out; OUT=$PWD/out
curl -sL https://codeload.github.com/cocos2d/cocos2d-x/zip/refs/tags/cocos2d-x-3.17.2 -o c.zip && unzip -q c.zip && mv cocos2d-x-cocos2d-x-3.17.2 cocos
curl -sL https://codeload.github.com/cocos2d/cocos2d-x-3rd-party-libs-bin/zip/refs/tags/v3-deps-158 -o d.zip && unzip -q d.zip && cp -R cocos2d-x-3rd-party-libs-bin-3-deps-158/* cocos/external/ || cp -R cocos2d-x-3rd-party-libs-bin-*/* cocos/external/
cd cocos
cat > cmake/ios.toolchain.cmake <<'T'
set(CMAKE_SYSTEM_NAME iOS)
set(IOS True)
set(IOS_PLATFORM OS)
set(CMAKE_OSX_ARCHITECTURES arm64 CACHE STRING "" FORCE)
set(IOS_ARCH arm64)
set(CMAKE_OSX_DEPLOYMENT_TARGET 12.0 CACHE STRING "" FORCE)
set(CMAKE_XCODE_ATTRIBUTE_CODE_SIGNING_ALLOWED NO)
set(CMAKE_FIND_ROOT_PATH_MODE_PACKAGE BOTH)
macro(set_xcode_property TARGET XCODE_PROPERTY XCODE_VALUE)
    set_property(TARGET ${TARGET} PROPERTY XCODE_ATTRIBUTE_${XCODE_PROPERTY} ${XCODE_VALUE})
endmacro()
macro(find_host_package)
    find_package(${ARGN})
endmacro()
T
sed -i '' 's/MATCHES "Darwin"/MATCHES "iOS|Darwin"/; s/MATCHES Darwin/MATCHES "iOS|Darwin"/' $(grep -rl Darwin cmake CMakeLists.txt cocos external tests --include=CMakeLists.txt --include=*.cmake)
mkdir b; cd b
FLAGS="-Wno-everything -D_LIBCPP_ENABLE_CXX17_REMOVED_UNARY_BINARY_FUNCTION -D_LIBCPP_ENABLE_CXX17_REMOVED_FEATURES"
cmake .. -GXcode -DCMAKE_TOOLCHAIN_FILE=../cmake/ios.toolchain.cmake -DCMAKE_POLICY_VERSION_MINIMUM=3.5 -DBUILD_LUA_LIBS=OFF -DBUILD_JS_LIBS=OFF -DIOS_ARCH=arm64 -DIOS_DEPLOYMENT_TARGET=12.0 "-DCMAKE_CXX_FLAGS=$FLAGS" "-DCMAKE_C_FLAGS=-Wno-everything" > $OUT/cmake.txt 2>&1; grep -A6 "CMake Error" $OUT/cmake.txt | head -60; ls
for t in cpp-empty-test cpp-tests; do
	xcodebuild -project *.xcodeproj -target $t -configuration Release -sdk iphoneos ARCHS=arm64 ONLY_ACTIVE_ARCH=NO VALID_ARCHS=arm64 IPHONEOS_DEPLOYMENT_TARGET=12.0 CODE_SIGNING_ALLOWED=NO CODE_SIGNING_REQUIRED=NO GCC_TREAT_WARNINGS_AS_ERRORS=NO -quiet > $OUT/$t.txt 2>&1; grep -E "error|BUILD" $OUT/$t.txt | head -30
	app=$(find . -name "$t.app" -type d | head -1); [ -n "$app" ] && mkdir -p p/$t/Payload && cp -R "$app" p/$t/Payload/ && (cd p/$t && zip -qry $OUT/$t.ipa Payload)
done
ls -la $OUT
