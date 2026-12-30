#!/bin/sh
# Makes target/package/windows: the program for Windows and its installer. Needs mingw-w64.
set -eu
cd "$(dirname "$0")/.."
target=x86_64-pc-windows-gnu
package=target/package/windows
cargo build --release -p paint-helper --target "$target"
mkdir -p "$package"
cp "target/$target/release/paint-helper.exe" "$package/paint-helper.exe"
python3 packaging/manifest.py "$package/paint-helper.exe"
python3 packaging/manifest.py --check "$package/paint-helper.exe"
awk '{ printf "%s\r\n", $0 }' packaging/install.cmd > "$package/install.cmd"
echo "Copy $package to Windows and run install.cmd there."
