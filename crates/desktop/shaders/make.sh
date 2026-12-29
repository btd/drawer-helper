#!/usr/bin/env bash
# Makes the Windows shaders of the locked GPUI version. Needs Docker. Run it again after a change of GPUI.
set -euo pipefail
cd "$(dirname "$0")"

manifest=$(cargo metadata --format-version 1 --locked |
  grep -o '"manifest_path":"[^"]*/gpui_renderer_d3d11-[^"]*"' | head -1 | cut -d'"' -f4)
source=$(dirname "$manifest")/src/shaders.hlsl
made=$(mktemp -d)

docker run --rm -i \
  debian:sid-slim@sha256:519babd7eb8bea95d110bfcd2c322c1a4ddb453dcba0aec454073917eec5d28a bash -c '
  set -euo pipefail
  cd "$(mktemp -d)"
  cat > shaders.hlsl
  { apt-get update && apt-get install -y --no-install-recommends vkd3d-compiler; } >&2
  for module in quad opaque_quad shadow path_tile underline monochrome_sprite subpixel_sprite polychrome_sprite; do
    for stage in vertex:vs fragment:ps; do
      vkd3d-compiler -x hlsl -b dxbc-tpf -p "${stage#*:}_5_0" -e "${module}_${stage%:*}" \
        -o "${module}_${stage#*:}.cso" shaders.hlsl >&2
    done
  done
  tar c ./*.cso' < "$source" | tar x -C "$made"

mv "$made"/*.cso .
rmdir "$made"
shasum -a 256 < "$source" | cut -d' ' -f1 > source.sha256
