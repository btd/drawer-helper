#!/bin/sh
# Makes "target/package/Paint Helper.app" for this Mac.
set -eu
cd "$(dirname "$0")/.."
app="target/package/Paint Helper.app"
cargo build --release -p paint-helper
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -1)
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
# A new file, because macOS remembers the signature of one that has run.
cp target/release/paint-helper "$app/Contents/MacOS/paint-helper.new"
mv -f "$app/Contents/MacOS/paint-helper.new" "$app/Contents/MacOS/paint-helper"
cp packaging/icon.icns "$app/Contents/Resources/icon.icns"
sed "s/VERSION/$version/" packaging/Info.plist > "$app/Contents/Info.plist"
plutil -lint -s "$app/Contents/Info.plist"
codesign --force --sign - "$app"
codesign --verify "$app"
echo "Move $app to Applications."
