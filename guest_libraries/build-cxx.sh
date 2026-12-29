#!/bin/bash
# LLVM's C++ library, exception handling and stack unwinding for arm64 iOS
set -ex
VERSION=19.1.7
curl -sSL https://github.com/llvm/llvm-project/releases/download/llvmorg-$VERSION/llvm-project-$VERSION.src.tar.xz | tar xJ --include '*/runtimes/*' --include '*/cmake/*' --include '*/libcxx/*' --include '*/libcxxabi/*' --include '*/libunwind/*' --include '*/llvm/cmake/*' --include '*/llvm/utils/llvm-lit/*' --include '*/libc/*' --include '*/LICENSE.TXT'
SRC=$PWD/llvm-project-$VERSION.src
cmake -G Ninja -S $SRC/runtimes -B build -DCMAKE_BUILD_TYPE=MinSizeRel \
	-DLLVM_ENABLE_RUNTIMES="libcxx;libcxxabi;libunwind" \
	-DCMAKE_SYSTEM_NAME=iOS -DCMAKE_OSX_SYSROOT=iphoneos -DCMAKE_OSX_ARCHITECTURES=arm64 -DCMAKE_OSX_DEPLOYMENT_TARGET=14.0 \
	-DCMAKE_TRY_COMPILE_TARGET_TYPE=STATIC_LIBRARY -DLLVM_INCLUDE_TESTS=OFF \
	-DLIBCXX_INCLUDE_BENCHMARKS=OFF -DLIBCXX_INCLUDE_TESTS=OFF -DLIBCXXABI_INCLUDE_TESTS=OFF -DLIBUNWIND_INCLUDE_TESTS=OFF \
	-DLIBCXX_CXX_ABI=libcxxabi -DLIBCXXABI_USE_LLVM_UNWINDER=ON -DLIBCXX_ENABLE_STATIC=ON -DLIBCXX_ENABLE_SHARED=OFF -DLIBCXXABI_ENABLE_SHARED=OFF -DLIBUNWIND_ENABLE_SHARED=OFF \
	-DLIBCXXABI_ENABLE_STATIC_UNWINDER=OFF -DLIBCXX_HERMETIC_STATIC_LIBRARY=OFF -DLIBCXX_ENABLE_VENDOR_AVAILABILITY_ANNOTATIONS=OFF
ninja -C build cxx cxxabi unwind
mkdir -p out
# Everything in one library. It only uses the C library besides that.
xcrun -sdk iphoneos clang -arch arm64 -miphoneos-version-min=14.0 -dynamiclib -nostdlib -o out/libc++.1.dylib \
	-Wl,-all_load build/lib/libc++.a build/lib/libc++abi.a build/lib/libunwind.a -lSystem \
	-install_name /usr/lib/libc++.1.dylib -Wl,-x -Wl,-not_for_dyld_shared_cache
xcrun nm -gU out/libc++.1.dylib | wc -l
xcrun nm -u out/libc++.1.dylib > out/cxx-needs.txt
cp $SRC/libcxx/LICENSE.TXT out/LICENSE-LLVM.txt
ls -la out
