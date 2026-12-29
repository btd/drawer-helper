# Implementation Plan: Measure Paint Colours from Swatch Photos

**Branch**: `002-measure-swatch-colours` | **Date**: 2026-12-29 | **Spec**: [spec.md](./spec.md)

## Summary

The agent finds painted tiles in a photo and reads their codes. The core library samples the pixels, corrects
the light with a neutral reference the caller names, and returns colours with a check picture. Confirmed
readings are stored uncorrected in `swatches.json`. Measured colours are worked out from them on every read, so
a corrected reference or a removed photo takes effect at once.

## Technical Context

**Language/Version**: Rust 1.101.0 (edition 2024), pinned in `rust-toolchain.toml`

**Primary Dependencies**: as in feature 001, plus `image` 0.25 (only JPEG, PNG and WebP), `sha2` 0.11 and
`jiff` 1.1 (local date)

**Storage**: new file `swatches.json` in the data folder, next to `shelf.json`

**Testing**: `cargo test`; MCP tests in process. Test photos are made by the tests

**Target Platform**: Windows, Linux (WSL) and macOS

**Project Type**: core library plus one executable

**Performance Goals**: a photo with 20 tiles, including pictures, within 5 s (SC-003)

**Constraints**: offline, no database, only JSON-RPC on stdout, photos are only read

**Scale/Scope**: one user, up to a few hundred photos with about 20 readings each; 4 new tools

No unknowns remain; see [research.md](./research.md).

## Constitution Check

*Checked before research and again after design.*

| Principle | Before | After | How |
| :---- | :---: | :---: | :---- |
| I. Show, Don't Ask to Imagine | ✅ | ✅ | Photo with outlined tiles, and spheres comparing measured and chart colour |
| II. The Real Shelf Is the Boundary | ✅ | ✅ | Any product type can be measured, but recipes still take only owned matte and satin paints |
| III. Whole-Drop Recipes | ✅ | ✅ | Not changed |
| IV. One Core, Thin Clients | ✅ | ✅ | Sampling, correction and pictures are in `paint-core` |
| V. Local Files Are the Source of Truth | ✅ | ✅ | Readable JSON; same lock, hash check and atomic rename as the shelf |
| VI. Honest Predictions | ✅ | ✅ | Every photo needs a neutral reference; an estimated one is marked. Chart colours are never changed. Photo colours count as estimated |
| VII. MCP Is a First-Class Interface | ✅ | ✅ | MCP first; parity list in the contract |
| VIII. Every Feature Has Designed UX | ✅ | ✅ | UX in the spec; texts and errors in the contract |

**Confirmed by the project owner on 2026-12-29**: `swatches.json` in
[data-model.md](./data-model.md) and the tools in [contracts/mcp-tools.md](./contracts/mcp-tools.md).

## Project Structure

### Documentation (this feature)

```text
specs/002-measure-swatch-colours/
├── spec.md
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/mcp-tools.md
└── tasks.md              # created by /speckit-tasks
```

### Source Code (repository root)

```text
crates/
├── core/
│   ├── src/
│   │   ├── file.rs            # new: lock, change check and atomic save, moved out of shelf.rs
│   │   ├── photo.rs           # new: open a photo, sample areas, correct the light
│   │   ├── measure.rs         # new: tiles and references of one photo to colours and warnings
│   │   ├── swatches.rs        # new: swatches.json, readings, combining, save and remove
│   │   ├── catalogue.rs       # ResolvedPaint: colour from photos
│   │   ├── shelf.rs           # paints() applies readings
│   │   ├── advice.rs          # photo colours count as estimated
│   │   └── render.rs          # check picture and colour sheet
│   └── tests/                 # photo.rs, swatches.rs, plus additions to render.rs and performance.rs
└── paint-helper/
    ├── src/mcp.rs, text.rs    # four new tools
    └── tests/mcp.rs
plugin/skills/measure-swatches/SKILL.md
```

**Structure Decision**: the two existing crates stay. Photo work has no knowledge of storage, and storage has no
knowledge of pixels, so each can be tested alone.

## Delivery Steps

1. **One photo (US1)**: measure, check picture, save (again replaces), recipes use the colours, plugin skill.
2. **More photos (US2)**: combine readings, point out odd ones.
3. **See and undo (US3)**: list and remove.
4. **Correct mistakes (US4)**: reference changes carry over, the skill guides corrections.

## Risks

| Risk | Effect | Response |
| :---- | :---- | :---- |
| Phones change contrast and saturation, which one reference cannot undo | Measured colours are off, more for dark and vivid paints | Accepted by the user; more photos and a hand-given value can correct it |
| The agent gives a wrong position or code | A colour is saved for the wrong paint | Check picture before saving; saving again replaces everything from that photo |
| A photo sent again was compressed anew on the way | It is not recognised and counts twice | Same file content is recognised. The skill compares date and tiles with `swatch_list` before saving |
| Grey references all sit in one corner | Light at the other end of the card is unknown | Correction stays within the light seen at the references, with a warning |
