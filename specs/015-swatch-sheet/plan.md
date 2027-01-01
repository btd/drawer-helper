# Implementation Plan: Printable Swatch Sheet

**Branch**: `main` | **Date**: 2027-01-01 | **Spec**: [spec.md](./spec.md)

## Summary

The core draws A4 pages with a box for each paint, four boxes for a grey primer, a QR code that says which paint is where, and a disc in each corner. In a photo it finds the code and the discs, works out where each box is, and gives these areas to the measuring that exists. So correcting, saving and removing do not change.

## Technical Context

**Language/Version**: Rust 1.101.0 (edition 2024)

**Primary Dependencies**: new: `rqrr` 0.12 and `qrcodegen` 1.8, both pure Rust. `flate2`, which is already built for others

**Storage**: PDF files in `swatch-sheets/` of the data folder. No change to saved data ([data-model.md](./data-model.md))

**Testing**: `cargo test`: generated photos in the core, MCP client in process, app state without a window, screenshots

**Target Platform**: Windows 10 and 11, macOS, Linux as before

**Project Type**: core library, MCP server and desktop app in one workspace

**Performance Goals**: a photo of 12 megapixels is measured within 5 s. The prototype needed 0.15 s to find a sheet and 0.75 s to find none

**Constraints**: offline; photos without a sheet are measured as today

**Scale/Scope**: 3 new files in the core, 1 new and 2 changed tools, 1 new and 2 changed pages of the app

No unknowns remain that change what is built. The risky part, finding the boxes in a photo, was tested with a prototype; see [research.md](./research.md).

## Constitution Check

*Checked before research and again after design.*

| Principle | Before | After | How |
| :---- | :---: | :---: | :---- |
| I. Show, Don't Ask to Imagine | ✅ | ✅ | The page is shown before it is saved, colours side by side |
| II. The Real Shelf Is the Boundary | ✅ | ✅ | Only owned paints are on a sheet |
| III. Whole-Drop Recipes | ✅ | ✅ | Not touched |
| IV. One Core, Thin Clients | ✅ | ✅ | Page, PDF, reading and empty boxes are in the core |
| V. Local Files Are the Source of Truth | ✅ | ✅ | Saved data stays as it is. The PDF is for printing, not data |
| VI. Honest Predictions | ✅ | ✅ | Dry swatches against a grey primer. No guess if a sheet is not found |
| VII. The App and the Agent Can Do the Same | ✅ | ✅ | [Parity](./contracts/mcp-tools.md#parity), MCP first |
| VIII. Every Feature Has Designed UX | ✅ | ✅ | Spec and [contract](./contracts/desktop.md) |

No amendment.

## Project Structure

```text
crates/core/
├── src/
│   ├── sheet.rs            # new: paints and primer of a sheet, layout, pages, empty boxes
│   ├── sheet/code.rs       # new: text of the code, writing and reading
│   ├── sheet/find.rs       # new: code and discs in a photo, areas of the boxes
│   ├── render.rs           # page as an image, PDF
│   ├── measure.rs          # measuring a sheet
│   ├── swatches.rs         # saving a sheet
│   └── message.rs          # problems of a sheet
└── tests/sheet.rs, tests/common/photo_of.rs   # new: generated photos
crates/paint-helper/src/mcp.rs, text.rs
crates/desktop/
├── src/views/swatch_sheet.rs, src/state/swatch_sheet.rs   # new: page for the sheet
├── src/views/refine.rs, shelf.rs, src/state/refine.rs, src/refining.rs, work.rs
├── texts/en.ftl, ru.ftl
└── tests/
plugin/skills/measure-swatches/
```

**Structure Decision**: finding a sheet knows nothing of measuring. It gives areas, as the agent and the clicks of the user do today.

## Delivery Steps

Each leaves a working program.

1. **Page and code (US1)**: core, tool `swatch_sheet`.
2. **Find and measure (US2, US4)**: core with generated photos first, then `swatch_measure` and `swatch_save`.
3. **App**: page for the sheet, then the photo in the page for refining.
4. **Parity and the instructions of the agent (US3)**.
5. Readme, screenshots in both languages, release build, walk through both clients.

## Risks

| Risk | Effect | Response |
| :---- | :---- | :---- |
| Tested with generated photos only | A real print or phone behaves differently | The owner prints one sheet (SC-007). Clicking always works |
| White paint and paper look alike | An empty box would be measured as white | The user is asked. The limit is one constant |
| The printer leaves out the edge of the page | A disc is missing | Discs are 5 mm from the edge. The print can be smaller, size does not matter |
| Small or blurred photos | The sheet is not recognised with many paints | The program asks for a closer photo. Fewer paints give a larger code |
| Paint covers the code or a disc | The sheet is not recognised | They are outside of the grid. Clicking works |
