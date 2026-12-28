#!/bin/bash
set -euo pipefail

source_dir=$(cd "$(dirname "$0")" && pwd)
artifacts="$source_dir/../artifacts"
work=$(mktemp -d "${TMPDIR:-/tmp}/CopyGlow.XXXXXXXX")
trap 'rm -rf "$work"' EXIT

image="$work/image"
contents="$image/CopyGlow.app/Contents"
mkdir -p "$contents/MacOS" "$contents/Resources" "$artifacts"
plutil -lint "$source_dir/Info.plist"
cp "$source_dir/Info.plist" "$contents/Info.plist"
version=$(tr -d '\r\n' < "$source_dir/../VERSION")
plutil -replace CFBundleShortVersionString -string "$version" "$contents/Info.plist"
plutil -replace CFBundleVersion -string "$version" "$contents/Info.plist"
cp "$source_dir/icon.icns" "$source_dir/tray.png" "$contents/Resources/"

xcrun --sdk macosx swiftc -swift-version 5 -parse-as-library -O \
  -target "$(uname -m)-apple-macosx13.0" \
  -framework AppKit -framework QuartzCore -framework ServiceManagement \
  "$source_dir"/*.swift -o "$contents/MacOS/CopyGlow"

codesign --force --sign - "$image/CopyGlow.app"
codesign --verify --strict "$image/CopyGlow.app"
ln -s /Applications "$image/Applications"
hdiutil create -volname CopyGlow -srcfolder "$image" -format UDZO -ov \
  "$artifacts/CopyGlow-macOS.dmg"
