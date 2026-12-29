#!/bin/sh
# Attach a file to the release of the current tag. GitHub Actions runs this, so
# every release has the programs for Windows and Android.
#
# attach-to-release.sh target/iPain-windows.zip windows.zip
# attaches the file as iPain-2.7.1-windows.zip, unless the release already has
# one that ends in windows.zip.
set -eu
file=$1 ending=$2 tag=$GITHUB_REF_NAME

if ! gh release view "$tag" > /dev/null 2>&1; then
	# The build for the other system may be faster.
	gh release create "$tag" --title "iPain ${tag#v}" --generate-notes || true
fi
names=$(gh release view "$tag" --json assets --jq '.assets[].name')
if printf '%s\n' "$names" | grep -q -- "$ending\$"; then
	echo "$tag already has a file for this."
	exit
fi
folder=$(mktemp -d)
cp "$file" "$folder/iPain-${tag#v}-$ending"
gh release upload "$tag" "$folder/iPain-${tag#v}-$ending"
