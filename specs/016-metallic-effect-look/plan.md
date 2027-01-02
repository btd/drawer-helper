# Implementation Plan: Look of Metallics and Effects

**Branch**: `main` | **Date**: 2027-01-02 | **Spec**: [spec.md](./spec.md)

## Summary

The catalogue gets two optional values for a paint: an estimated colour with its basis, and a look. The import program writes them for 17 metallics and for the effects. The core draws a look once, as a small vector image. The app shows it as a picture in its squares, and the agent's pictures show it on their balls.

## Technical Context

**Language/Version**: Rust 1.101.0 (edition 2024)

**Primary Dependencies**: no new ones. `resvg` in the core draws already

**Storage**: two optional fields in the catalogue files. No change to the shelf, projects and swatches ([data-model.md](./data-model.md))

**Testing**: `cargo test`: catalogue and drawing in the core, MCP client in process, app state without a window, screenshots

**Target Platform**: Windows 10 and 11, macOS, Linux as before

**Project Type**: core library, MCP server and desktop app in one workspace

**Performance Goals**: scrolling the catalogue as today. The prototype draws a square in 0.1 to 3 ms, once for each colour and size

**Constraints**: offline; the look changes no calculation

**Scale/Scope**: 1 new file in the core, 1 in the app, about 10 changed views

No unknowns remain that change what is built. The looks were tried with the real drawing code at all sizes of the app; see [research.md](./research.md).

## Constitution Check

*Checked before research and again after design.*

| Principle | Before | After | How |
| :---- | :---: | :---: | :---- |
| I. Show, Don't Ask to Imagine | ✅ | ✅ | This is the purpose of the feature |
| II. The Real Shelf Is the Boundary | ✅ | ✅ | Not touched |
| III. Whole-Drop Recipes | ✅ | ✅ | Metallics are still not mixed |
| IV. One Core, Thin Clients | ✅ | ✅ | Look and drawing are in the core, and both clients use them |
| V. Local Files Are the Source of Truth | ✅ | ✅ | Own catalogue files can give both values |
| VI. Honest Predictions | ✅ | ✅ | The maker's colour is kept, and an estimate is called so |
| VII. The App and the Agent Can Do the Same | ✅ | ✅ | [Parity](./contracts/mcp-tools.md#parity) |
| VIII. Every Feature Has Designed UX | ✅ | ✅ | Spec and [contract](./contracts/desktop.md) |

No amendment.

## Project Structure

```text
crates/core/
├── examples/import_catalogue.rs   # estimates, looks, two corrected types
├── src/
│   ├── look.rs                    # new: Look, its default, drawing
│   ├── catalogue.rs, shelf.rs     # estimated colour, which colour is used
│   ├── effects.rs, replan/effects.rs, shows.rs   # bare metal
│   ├── measure.rs, swatches.rs    # comparison with an estimate
│   └── render.rs                  # balls with a look
└── tests/look.rs                  # new
crates/paint-helper/src/mcp.rs, text.rs
crates/desktop/
├── src/look/paints.rs             # new: squares of paints, kept pictures
├── src/look/colours.rs, src/views/
├── texts/en.ftl, ru.ftl
└── tests/
data/catalogue/vallejo.json, army-painter.json
```

**Structure Decision**: functions that draw a colour and functions that draw a paint are separate in the app. A mix or a wanted colour can so never get a sheen by accident.

## Delivery Steps

Each leaves a working program.

1. **Colours (US1)**: fields, estimates, which colour counts, bare metal, texts of both clients.
2. **Look in the core and in the agent's pictures (US2, US3, US4)**.
3. **Look in the app (US2, US3)**.
4. Parity, readme, screenshots in both languages, release build, walk through both clients.

## Risks

| Risk | Effect | Response |
| :---- | :---- | :---- |
| The estimates are only based on names | A metallic is still unlike its pot | It says "Estimated". A swatch replaces it. Each is one line in the import program |
| Bare metal becomes darker in pictures | Chips are harder to see on dark armour | Screenshots of chips on dark and light areas before and after. The constant is separate from the paint |
| Many pictures in memory while scrolling | The app slows down | A limit on kept pictures, and the existing performance test with the whole catalogue |
