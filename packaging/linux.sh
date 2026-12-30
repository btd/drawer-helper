#!/bin/sh
# Makes target/package/linux: the program for Linux and WSL, with the window. Runs on Linux.
set -eu
cd "$(dirname "$0")/.."
cargo build --release -p paint-helper
mkdir -p target/package/linux
cp target/release/paint-helper target/package/linux/paint-helper
strip target/package/linux/paint-helper
