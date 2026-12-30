#!/bin/sh
# Makes target/package/licences.txt: the licences of everything in the program. Needs cargo-about 0.9.
set -eu
cd "$(dirname "$0")/.."
file=target/package/licences.txt
mkdir -p target/package
icons=$(cargo metadata --format-version 1 --locked |
  python3 -c 'import json, sys
print(next(p["manifest_path"] for p in json.load(sys.stdin)["packages"] if p["name"] == "gpui-kit-assets"))')
cargo about generate --locked --fail -c packaging/licences.toml -m crates/paint-helper/Cargo.toml \
  -o "$file.libraries" packaging/licences.hbs
part() {
  printf '%s\n\n' "$1"
  cat "$2"
  printf '\n%s\n' ================================================================================
}
{
  part 'Paint Helper' LICENSE
  part 'Colours of the paints, from https://github.com/Arcturus5404/miniature-paints' \
    data/catalogue/LICENSE-miniature-paints
  part 'Font Noto Sans' data/fonts/OFL.txt
  part 'Icons' "$(dirname "$icons")/LICENSE-LUCIDE"
  cat "$file.libraries"
} > "$file"
rm "$file.libraries"
