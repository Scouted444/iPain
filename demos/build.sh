#!/bin/sh
# Build the demo apps and put them into apps/. Needs clang, lld, llvm-as and
# Python with Pillow, but no Mac. Like the support library, the results are
# checked in.
set -e
cd "$(dirname "$0")"
CLANG=${CLANG:-clang} LLD=${LLD:-ld64.lld} LLVM_AS=${LLVM_AS:-llvm-as} OUT=$(mktemp -d)
python3 icons.py "$OUT"
build() { # source, name, scene delegate
	APP="$OUT/$2/Payload/$2.app"; mkdir -p "$APP"
	$CLANG -target arm64-apple-ios14 -fobjc-arc -fblocks -O1 -w -I../ios_support -c "$1.m" -o "$OUT/$1.o"
	$LLD -arch arm64 -platform_version ios 14.0 14.0 -undefined dynamic_lookup -e _main -o "$APP/$2" "$OUT/$1.o"
	cp "$OUT/$1.png" "$APP/AppIcon60x60@3x.png"
	python3 - "$APP/Info.plist" "$2" "$3" <<-'P'
	import plistlib, sys
	path, name, scene = sys.argv[1:]
	info = dict(CFBundleExecutable=name, CFBundleIdentifier="ipain.demo." + name, CFBundleName=name, CFBundleDisplayName=name, CFBundleVersion="1", CFBundleShortVersionString="1.0", MinimumOSVersion="14.0", UIDeviceFamily=[1], UISupportedInterfaceOrientations=["UIInterfaceOrientationPortrait"], LSRequiresIPhoneOS=True, UIRequiredDeviceCapabilities=["arm64"], CFBundleIcons={"CFBundlePrimaryIcon": {"CFBundleIconFiles": ["AppIcon60x60"]}})
	if scene: info["UIApplicationSceneManifest"] = {"UIApplicationSupportsMultipleScenes": False, "UISceneConfigurations": {"UIWindowSceneSessionRoleApplication": [{"UISceneConfigurationName": "Default", "UISceneDelegateClassName": scene}]}}
	plistlib.dump(info, open(path, "wb"))
	P
}
build controls Controls SceneDelegate
build cubes Cubes ""
build swarm Swarm ""
build tiles Tiles ""
$LLVM_AS cubes.ll -o "$OUT/cubes.bc"
python3 make_metallib.py "$OUT/Cubes/Payload/Cubes.app/default.metallib" "$OUT/cubes.bc" cube_vertex:0 cube_fragment:1
for name in Controls Cubes Swarm Tiles; do
	rm -f "$name.ipa"
	(cd "$OUT/$name" && python3 -m zipfile -c "$name.ipa" Payload) && mv "$OUT/$name/$name.ipa" .
done
rm -r "$OUT"
