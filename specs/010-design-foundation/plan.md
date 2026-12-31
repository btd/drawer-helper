# Implementation Plan: Design Foundation

**Branch**: `010-design-foundation` | **Date**: 2026-12-31 | **Spec**: [spec.md](./spec.md)

## Summary

`look.rs` becomes a folder with three files: the values, the elements, and how colours and paints are shown. Everything outside it only arranges elements, and a test
reads the source and fails when a page brings its own colour, size or distance. The sheet is drawn first from these elements and shown to the owner. Then the screens
follow, one group at a time, so that the app works after each step.

Two parts are more than a new look: the row of previews, and the bar that lies on the picture. Both change how the picture's place is calculated.

## Technical Context

**Language/Version**: Rust 1.101.0 (edition 2024)

**Primary Dependencies**: no new ones; GPUI 0.3.0 with gpui-kit 1.2.0

**Storage**: none. No file and no field changes

**Testing**: `cargo test` without a window; screenshots of all screens and of the sheet, checked automatically; the real app with a copy of the owner's data

**Target Platform**: Windows 10 and 11, macOS, Linux as before

**Project Type**: desktop library in one workspace

**Performance Goals**: previews need no picture to be decoded a second time; moving the pointer and brushing stay as fast as now (`tests/performance.rs`)

**Constraints**: offline; every element works with the keyboard and tells screen readers its name and state; nothing in the core or in the agent's tools changes

**Scale/Scope**: 15 files with pages, about 600 lines of shared parts, 12 places

No unknowns remain that change what is built; see [research.md](./research.md).

## Constitution Check

*Checked before research and again after design.*

| Principle | Before | After | How |
| :---- | :---: | :---: | :---- |
| I. Show, Don't Ask to Imagine | ✅ | ✅ | Previews replace names, mix and wanted colour touch. The look itself is shown on a sheet before it is used |
| II. The Real Shelf Is the Boundary | ✅ | ✅ | Unchanged. "Not owned" stays a mark with text |
| III. Whole-Drop Recipes | ✅ | ✅ | Unchanged |
| IV. One Core, Thin Clients | ✅ | ✅ | Only the desktop crate changes |
| V. Local Files Are the Source of Truth | ✅ | ✅ | Unchanged |
| VI. Honest Predictions | ✅ | ✅ | The predicted colour stands next to the wanted one, and the words about the difference stay |
| VII. The App and the Agent Can Do the Same | ✅ | ✅ | Presentational only. No outcome is added or lost, so the lists of 001 to 009 stay valid |
| VIII. Every Feature Has Designed UX | ✅ | ✅ | In the spec and the [contract](./contracts/elements.md). Targets stay at 36 points |

## Project Structure

### Documentation (this feature)

```text
specs/010-design-foundation/
├── spec.md
├── plan.md
├── research.md
├── data-model.md         # names and values of the foundation
├── contracts/elements.md # elements, their states, and the arrangement of each screen
├── quickstart.md
└── tasks.md              # created by /speckit-tasks
```

### Source Code (repository root)

```text
crates/desktop/
├── src/
│   ├── look.rs               # becomes the folder below
│   ├── look/
│   │   ├── mod.rs            # focus, scrolling, colours of the kit's own parts, what is given out
│   │   ├── old.rs            # today's elements, until the last page is done
│   │   ├── foundation.rs     # new: every value, once
│   │   ├── elements.rs       # buttons, choices, fields, rows, bar, panel, message, mark
│   │   └── colours.rs        # colour, pair, tones, paint, preview, cards
│   ├── drawing.rs            # room for the bar on the picture
│   ├── work.rs, lib.rs       # small and large picture from one decoding; colours of the kit's own parts
│   ├── chrome.rs, dropping.rs, turning.rs
│   └── views/                # all pages, only from elements
└── tests/
    ├── foundation.rs         # new, replaces look.rs: contrast, and no own values in pages
    ├── sheet/mod.rs          # new: the sheet
    └── screens.rs            # draws the sheet too; checks of edges and selection
```

**Structure Decision**: no new crate and no new page in the app. The sheet belongs to the tests, because the user of the app has no use for it.

## Delivery Steps

1. **Foundation and elements (US1)**, with the sheet. The owner looks at it before any page changes.
2. **All pages in the new look (US2)**: first the parts around every page, then project and outlining with the bar, then recipe, mixing and shelf, then the rest. The
   test for own values lists the files that are not done yet, and the list is empty at the end.
3. **Previews and project cards (US3)**.
4. **Pairs of colours (US4)**.
5. Screenshots in both languages, README, release build, look at the real app.

The elements of steps 3 and 4 are on the sheet from step 1.

## Risks

| Risk | Effect | Response |
| :---- | :---- | :---- |
| The owner does not like the sheet | Values change | That is why it comes first. A value stands in one place |
| Without frames, a button is not recognised | Actions are missed | Every button keeps its icon and text; the black-and-white screenshots show it (SC-007) |
| The bar takes the room for the picture in narrow windows, where Russian texts need two lines | A smaller picture below 1100 points | Measured in the screenshots. The same rows lie below the picture today |
| A picture in a project with few pictures gets no larger | At 1440 × 900 with two pictures it is 664 instead of 677 points high | Accepted: SC-004 is about many pictures, see [research.md](./research.md#4-room-for-the-picture) |
| Dark surroundings make colours look lighter than the old grey tile did | A paint seems lighter than before | Known and accepted in the spec. The dry swatch decides |
