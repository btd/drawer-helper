# Research: Find a Paint Recipe

**Date**: 2026-12-29. Sources are marked [data] (measured here), [docs] or [decision].

## 1. Paint catalogue

**Decision**: one source for each kind of data, imported once and committed as
`data/catalogue/vallejo.json`, which is built into the executable.

- **Colours**: Arcturus5404/miniature-paints, commit `3dbce76`, and nothing else.
- **Paint list** (names, codes, types, discontinued or not): Paint Commons, commit `46946c5`. The colour
  source has no discontinued flag, and suggesting a paint that is no longer sold would be useless.

**Comparison of colour sources** [data]: median delta E00 between sources for the 80 current standard
Game Color paints.

| Source | Paints covered | To Paint Commons | To Arcturus | To grimify | To Tome of Hues |
| :---- | ----: | ----: | ----: | ----: | ----: |
| Paint Commons | 80 | - | 7.1 | 11.8 | 14.7 |
| **Arcturus** | 80 | 7.1 | - | 9.1 | 9.5 |
| grimify | 52 | 11.8 | 9.1 | - | 10.1 |
| Tome of Hues | 80 | 14.7 | 9.5 | 10.1 | - |

paintdex is identical to Arcturus on all 55 shared paints, so it is not a separate source.

**Rationale**: Arcturus is the closest to every other independent source. Paint Commons is darker overall
(median lightness 37, against 46 and 52). Being central does not prove it is right, but no source could be
proven right, and the user corrects colours anyway.

**Coverage** [data]: 850 of 944 current Vallejo paints in the sources, including every Game Color standard, fluorescent,
metallic, ink, wash and effect paint. Not covered: Squidmar Color, 7 Model Color paints, some varnishes,
primers and weathering washes. These stay in the catalogue without a chart colour.

**Alternatives considered**: averaging sources, or filling gaps from a second colour source (mixes
different biases); paint comparison websites (need scraping, rarely say where a colour comes from).
Licence is not a criterion: the tool is for private use.

**Cleaning needed on import** [data]: nine names contain a broken "fi" or "fl" ("Elfi c Flesh" 72.098, "Elfi c
Blue" 72.117, "Pacifi c Green" 70.757, and six
"Camoufl age" names). Product types are mapped by range (see data-model.md).

**Large primer bottles** [data]: each bottle size has its own code, and both sources list only the 17 ml
one. The import adds White, Grey and Black (70.600 to 70.602) as 60 ml (`73.60x`) and 200 ml (`74.60x`),
with the colour of the small bottle. Shop listings confirm these six codes. Other primers are also sold
in 60 ml; no complete list was found, so they are added by hand.

## 2. How reliable chart colours are

Published colours for the same paint differ by a median of 7 to 15 delta E00, more than the "close match"
limit of 2. This is known and expected: the user corrects colours over time, and measured colours always
win.

**Decision**: every result has a confidence: `measured` when all paints involved have measured colours,
otherwise `estimated`. Estimated purchase advice says to compare the pot or a swatch before buying.

## 3. Pigment mixing

**Decision**: our own Rust implementation of the single-constant Kubelka-Munk model used by spectral.js
(38 wavelength bands), behind `PigmentMixer`.

- Concentration `C = f² · T² · Y`, where `f` is the drop share, `T` the tinting strength (1.0 for now)
  and `Y` the luminance. The mix is the concentration-weighted average of K/S.
- [data] A prototype reproduces the documented example: `#002185` + `#FCD200` gives `#3D933E` within
  delta E00 0.12, which is rounding.
- Predictions stay in XYZ/CIELAB. They are only rounded to hex for display.
- [data] Dark paints count for little, because `Y` is part of the concentration. Pure white and pure black
  give `#A6A6A6` at 1:1, `#737373` at 1:2 and `#434343` at 1:4.
- [open] Whether real black paint darkens a mix more than that. Real mixes would show it; `T` per paint is
  the place to correct it.

**Alternatives considered**

- *mixbox*: a Rust crate exists and private use fits its licence, but the constitution bans it. Its
  accuracy for these paints is unknown.
- *neco-pigment*: 599 recent downloads and no accuracy evidence found.
- *RGB or Lab averaging*: blue and yellow give grey instead of green.

## 4. Search, limits and speed

**Decision**: check every allowed recipe. There are 11 pair ratios and 19 triple ratios. Mixes are
calculated once per request and compared with all targets.

[data] Prototype in JavaScript, one thread, 48 Model Color paints as targets:

| Shelf | Mixes | Time | Close / near / out (up to 3 paints) | 3-paint offered at margin 1 / 1.5 / 2 |
| ----: | ----: | ---: | :---- | :---- |
| 11 (known from notes) | 3,751 | 23 ms | 9 / 24 / 15 | 18 / 13 / 12 |
| 30 | 81,955 | 0.13 s | 41 / 7 / 0 | 26 / 14 / 4 |
| 79 | 1,536,471 | 1.5 s | 46 / 2 / 0 | 11 / 3 / 3 |

A shelf of 100 needs about 3.1 million mixes. Exhaustive search is feasible within SC-002, so no
prefilter is needed and FR-021 is met by construction. Add `rayon` only if the benchmark misses the goal.

**Third-paint margin**: start at **1.5** (`THIRD_PAINT_MARGIN`). At 1.0 most 3-paint offers on a
30-paint shelf are gains too small to trust; at 2.0 few remain. It stays provisional until real mixes
are available to test it.

**Simpler recipe or closer recipe**: the simpler one is recommended only if its verdict is as good.
[data] Without that condition, 29 of 4,500 random targets got a worse verdict than another offered recipe,
and one of them a needless purchase suggestion (`#07435e`: one paint 3.0, two paints 1.5).

**Limits 2 and 5**: they separate results usefully on small shelves. Model Color is mostly muted, so
bright targets will be out of reach more often than this table suggests.

## 5. Colour difference and conversions

**Decision**: `palette` 0.7.7, which includes CIEDE2000. White point D65.

**Alternatives considered**: `color-gamut` 0.1.1 has 72 recent downloads and needs Rust 1.99.1 without
adding anything required here.

CIELAB input is read as D65. RGB means sRGB, 0 to 255.

## 6. MCP server

**Decision**: `rmcp` 3.17.1, `default-features = false`, features `server`, `macros`, `base64`,
`transport-io`; `client` for tests only. Leaving out the defaults drops `chrono`.

- [docs] Tools can return text, images and structured data together, and business errors through
  `CallToolResult::error`.
- Every result carries readable text, structured data and, for recipes, a PNG image. The text alone is
  enough (US5 scenario 3).

## 7. Comparison images

**Decision**: write an SVG in the core library and render it to PNG with `resvg` 0.51 and a font built
into the executable. Spheres use one shared radial light. Greyscale is calculated from CIELAB lightness.

**Alternatives considered**: `tiny-skia` directly (text layout by hand); `image` with `ab_glyph` (even
more manual drawing). An SVG is also easy to compare in tests.

## 8. Storing the shelf

**Decision**: one readable file, `shelf.json`, in `~/.paint-helper/` by default, changeable with
`--data-dir`. The catalogue is separate and never edited by the tool.

- Each edit takes a lock file, rereads the shelf, applies the change, writes a temporary file and
  renames it over the original. A hash check before the rename catches edits made by hand.
- `std::fs::File::lock` is in stable Rust, so no locking crate is needed. `tempfile` handles the write.
- The shelf is read for every request, so no restart is needed (FR-018).

**Alternatives considered**: one file per paint (harder to read and to review); a database (banned).

## 9. Toolchain and platforms

**Decision**: `rustup` with `rust-toolchain.toml` pinning Rust 1.101.0 and its targets. It works the same on
macOS, WSL and Windows; `asdf` does not run on Windows and its Rust cannot add targets.

| Platform | Target | Built on |
| :---- | :---- | :---- |
| macOS (Apple silicon) | `aarch64-apple-darwin` | macOS |
| Linux and WSL Ubuntu | `x86_64-unknown-linux-musl` | macOS or WSL |
| Windows | `x86_64-pc-windows-gnu` | macOS or WSL, with `mingw-w64` as linker |

- [data] All planned dependencies pass `cargo check` for the three targets with Rust 1.101.0, and none
  compiles C code. A Linux program with all of them also builds on
  macOS with the `rust-lld` linker. Building for Windows, and running on Windows and Linux, are not tested
  yet.
- The desktop app may need Microsoft's Windows toolchain. That is decided in its own feature.

**Windows and WSL together**: each has its own home folder, so by default each would have its own shelf.
WSL can start Windows programs, so the recommended setup is to register `paint-helper.exe` with agents in
WSL as well. Both then use one program and one shelf. Pointing a Linux build at the shelf under `/mnt/c` is
possible, but file locks are not assumed to work across that boundary; only the hash check protects it.

**Alternatives considered**: builds on GitHub for all three systems. A good addition once the project is in
a GitHub repository, which it is not yet.

## 10. Claude plugin

**Decision**: the plugin in `plugin/` holds the MCP server entry and the `add-paints` skill, not the
executable. It starts `paint-helper` from the search path, or the full path in `PAINT_HELPER_BIN` if set.

- `cargo install --path crates/paint-helper` puts the executable on the search path, and running it again
  is the whole update.
- In WSL, `PAINT_HELPER_BIN` points to the Windows executable, so one plugin works everywhere.
- The plugin replaces `claude mcp add`. Using both would register the tools twice.

**Alternatives considered**: executables inside the plugin (three large files in the repository, and a
plugin update for each build).
