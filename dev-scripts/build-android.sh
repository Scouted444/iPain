#!/bin/sh
# Build iPain for Android (64-bit ARM). The result is target/iPain-android.apk.
#
# Needs Rust with the target aarch64-linux-android, cargo-ndk, CMake, Boost's
# headers, a JDK, and the Android SDK with these packages (sdkmanager installs
# them): build-tools;34.0.0 platforms;android-34 ndk;26.3.11579264
#
# Android only installs an update if it's signed with the same key. The key is
# $IPAIN_KEYSTORE, whose password is $IPAIN_KEYSTORE_PASSWORD ("android" if
# that's not set). Without one, a key is made in ~/.android.
set -e
cd "$(dirname "$0")/.."
sdk=${ANDROID_HOME:?has to be the folder of the Android SDK}
newest() { ls -d "$1"/* | sort -V | tail -1; }
tools=$(newest "$sdk/build-tools")
platform=$(newest "$sdk/platforms")/android.jar
# SDL 2 can't be compiled with version 27 or later.
export ANDROID_NDK_HOME=${IPAIN_NDK:-$sdk/ndk/26.3.11579264}
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
# 2.7.0 becomes 20700.
code=$(echo "$version" | awk -F. '{ print $1 * 10000 + $2 * 100 + $3 }')

if [ ! -e vendor/boost/boost ]; then
	mkdir -p vendor/boost
	ln -s "${BOOST_HEADERS:-/usr/include/boost}" vendor/boost/boost
fi
export CARGO_PROFILE_RELEASE_LTO=${LTO:-fat} CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1
target_dir=${CARGO_TARGET_DIR:-target}
out=target/android
rm -rf $out target/iPain-android.apk
mkdir -p $out
# This is for the libraries that use CMake.
export CMAKE_TOOLCHAIN_FILE_aarch64_linux_android=$PWD/$out/toolchain.cmake
export CMAKE_TOOLCHAIN_FILE_x86_64_linux_android=$PWD/$out/toolchain.cmake
cat > $out/toolchain.cmake <<END
set(ANDROID_ABI ${ABI:-arm64-v8a})
set(ANDROID_PLATFORM android-28)
set(ANDROID_STL c++_shared)
include($ANDROID_NDK_HOME/build/cmake/android.toolchain.cmake)
END
# For testing in an emulator, there's x86_64.
abi=${ABI:-arm64-v8a}
case $abi in
x86_64) triple=x86_64-linux-android ;;
*) triple=aarch64-linux-android ;;
esac
# sdl2-sys copies files there, but newer versions of Cargo don't make it.
mkdir -p $target_dir/$triple/release/deps
cargo ndk -t $abi -P 28 build --release -p ipain-android

libs=$out/apk/lib/$abi
mkdir -p $libs $out/classes $out/assets/demos $out/res $out/java
built=$target_dir/$triple/release
bin=$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64
cp $built/libmain.so $libs/
cp "$(find $built/build -name libSDL2.so -path '*/lib/*' | head -1)" $libs/
cp $bin/sysroot/usr/lib/$triple/libc++_shared.so $libs/
$bin/bin/llvm-strip $libs/*.so

cp -r fonts dylibs libraries64 default_options.txt $out/assets/
cp demos/*.ipa $out/assets/demos/
cp LICENSE $out/assets/LICENSE-MPL-2.0.txt
cp dev-scripts/gpl-3.0.txt $out/assets/LICENSE-GPL-3.0.txt
cp dev-scripts/LICENSES.txt $out/assets/

# The Java part of SDL has to be the same version as the native one.
sdl=$(cargo metadata --format-version 1 2>/dev/null |
	grep -o '"manifest_path":"[^"]*sdl2-sys/Cargo.toml"' | head -1 | cut -d'"' -f4)
cp -r "$(dirname "$sdl")/SDL/android-project/app/src/main/java/org" $out/java/
cp -r android/java/com $out/java/

$tools/aapt2 compile --dir android/res -o $out/res.zip
$tools/aapt2 link -o $out/unsigned.apk --manifest android/AndroidManifest.xml \
	-I "$platform" -A $out/assets --java $out/java \
	--version-name "$version" --version-code "$code" $out/res.zip
# The tools for Android have problems with the output of newer versions of Java.
if [ -d "${JAVA_HOME_17_X64:-/usr/lib/jvm/java-17-openjdk-amd64}/bin" ]; then
	PATH=${JAVA_HOME_17_X64:-/usr/lib/jvm/java-17-openjdk-amd64}/bin:$PATH
fi
javac -nowarn -encoding UTF-8 --release 11 -classpath "$platform" -d $out/classes \
	$(find $out/java -name '*.java')
$tools/d8 --release --min-api 28 --lib "$platform" --output $out/apk \
	$(find $out/classes -name '*.class')
(cd $out/apk && zip -qr ../unsigned.apk classes.dex lib)
$tools/zipalign -f -p 4 $out/unsigned.apk $out/aligned.apk

keystore=$IPAIN_KEYSTORE
if [ -z "$keystore" ]; then
	keystore=$HOME/.android/ipain.keystore
	if [ ! -e "$keystore" ]; then
		mkdir -p "$HOME/.android"
		keytool -genkeypair -keystore "$keystore" -storepass android -alias ipain \
			-dname CN=iPain -keyalg RSA -keysize 2048 -validity 20000
	fi
fi
$tools/apksigner sign --ks "$keystore" \
	--ks-pass "pass:${IPAIN_KEYSTORE_PASSWORD:-android}" \
	--out target/iPain-android.apk $out/aligned.apk
rm -f target/iPain-android.apk.idsig
ls -l target/iPain-android.apk
