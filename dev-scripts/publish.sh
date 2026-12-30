#!/bin/sh
# Publish the version in Cargo.toml, unless it already has a release. GitHub
# Actions runs this after building main.
#
# publish.sh files
# where the folder has iPain-windows.zip and iPain-android.apk. The text of the
# release is the section for the version in RELEASES.md.
set -eu
cd "$(dirname "$0")/.."
files=$1
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)
tag=v$version

# The certificate every release so far was signed with. Android refuses an
# update with another one.
certificate=c8e5e2ea639fd81f856357e7ccd6594a23269d160e91cb19af16bed59bc22e41

if gh release view "$tag" > /dev/null 2>&1; then
	echo "$tag is already published."
	exit
fi
if [ -z "${KEY:-}" ]; then
	echo "::error::$tag isn't published: the secret ANDROID_KEYSTORE is missing. Add it, then choose Re-run all jobs."
	exit 1
fi
apksigner=$(ls "$ANDROID_HOME"/build-tools/*/apksigner | tail -n 1)
if ! "$apksigner" verify --print-certs "$files/iPain-android.apk" | grep -q "SHA-256 digest: $certificate"; then
	echo "::error::$tag isn't published: the app is signed with another key, so it couldn't be installed over older versions."
	exit 1
fi

notes=$(mktemp)
awk -v v="## $version" '$0 == v { on = 1; next } /^## / { on = 0 } on' RELEASES.md > "$notes"
if ! grep -q . "$notes"; then
	echo "::error::$tag isn't published: RELEASES.md has no section for $version."
	exit 1
fi

folder=$(mktemp -d)
cp "$files/iPain-android.apk" "$folder/iPain-$version-android.apk"
cp "$files/iPain-windows.zip" "$folder/iPain-$version-windows.zip"
gh release create "$tag" "$folder"/* --target "$GITHUB_SHA" --title "iPain $version" --notes-file "$notes"
