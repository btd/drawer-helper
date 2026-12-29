# Implementation Plan: Desktop Painting Desk

**Branch**: `005-desktop-painting-desk` | **Date**: 2026-12-29 | **Spec**: [spec.md](./spec.md)

## Summary

`paint-helper` without a subcommand opens a window; `paint-helper mcp` works as before. The window is a new crate built with egui. It shows what
`paint-core` returns and calculates nothing about paints itself. The core changes in three ways: messages keep their meaning apart from their
English words, so that the app can translate them; rough readings count only until there is a better one; and the photo functions the app needs
(point to area, corrected view, taking a removal back) are added for both clients.

## Technical Context

**Language/Version**: Rust 1.101.0 (edition 2024), pinned in `rust-toolchain.toml`

**Primary Dependencies**: new: `eframe` 0.38.1 (egui, OpenGL renderer, AccessKit), `rfd` 0.18 (file dialog), `fluent-bundle` 0.16 with
`unic-langid` 0.9 (translations), `sys-locale` 0.3 (system language); for tests `egui_kittest` 0.38.1. Rest as before

**Storage**: the existing files, plus `<data-dir>/desktop.json` for the app memory; see [data-model.md](./data-model.md)

**Testing**: `cargo test`. The app is operated and photographed without a window by `egui_kittest`; MCP tests in process

**Target Platform**: Windows and macOS with app; Linux with app when built on Linux; static Linux build without app

**Project Type**: core library, desktop library, one executable

**Performance Goals**: recipes within 3 s of starting, pictures within 5 s (SC-001); search within 0.1 s (SC-004); changes by the agent visible within
2 s (SC-009)

**Constraints**: offline; `mcp` mode never touches the GUI; only JSON-RPC on stdout; the window never waits for files or calculations

**Scale/Scope**: one user, 4 places, about 50 projects, 226 to several hundred paints, 2 languages; 1 new tool, 8 changed

No unknowns remain that change what is built; see [research.md](./research.md).

## Constitution Check

*Checked before research and again after design.*

| Principle | Before | After | How |
| :---- | :---: | :---: | :---- |
| I. Show, Don't Ask to Imagine | ✅ | ✅ | Recipes with large predicted colours beside the outlined picture. No sliders. No scheme preview or recolouring in this feature |
| II. The Real Shelf Is the Boundary | ✅ | ✅ | "Not owned" on every paint; mixes and advice come from the core |
| III. Whole-Drop Recipes | ✅ | ✅ | Shown as the core returns them |
| IV. One Core, Thin Clients | ✅ | ✅ | `paint-desktop` holds state and drawing only. One executable; a build without GUI has the same tools |
| V. Local Files Are the Source of Truth | ✅ | ✅ | Same files and lock. Changes made elsewhere are read within 1 s; saving a photo checks what was read |
| VI. Honest Predictions | ✅ | ✅ | Difference in words, wanted colour when out of reach, rough readings marked, chart colour kept |
| VII. MCP Is a First-Class Interface | ✅ | ✅ | Every new outcome gets its tool first; see the parity list in the [contract](./contracts/mcp-tools.md) |
| VIII. Every Feature Has Designed UX | ✅ | ✅ | Spec and clickable sketch; sizes and keys in the [app contract](./contracts/desktop.md) |

**To be confirmed by the project owner before `/speckit-implement`**: the crate layout below, the files in [data-model.md](./data-model.md), and the
tools in [contracts/mcp-tools.md](./contracts/mcp-tools.md).

## Project Structure

### Documentation (this feature)

```text
specs/005-desktop-painting-desk/
├── spec.md
├── ux-sketch.html
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   ├── mcp-tools.md
│   └── desktop.md
└── tasks.md              # created by /speckit-tasks
```

### Source Code (repository root)

```text
crates/
├── core/src/
│   ├── message.rs         # new: meanings of problems and warnings, with their English text
│   ├── colour.rs          # Difference as data, with its English text
│   ├── swatches.rs        # rough readings, save only if unchanged, restore
│   ├── measure.rs         # typed warnings, same-direction warning
│   ├── photo.rs           # area around a point, corrected view
│   ├── catalogue.rs       # `rough`, search by type
│   ├── watch.rs           # new: notices that files in the data folder changed
│   └── shelf.rs, project.rs, projects.rs, file.rs   # typed problems instead of texts
├── desktop/               # new crate `paint-desktop`
│   ├── src/lib.rs         # run(data_dir): opens the window
│   ├── src/work.rs        # one background thread that calls the core
│   ├── src/state.rs       # places, choices, what is loaded. No egui
│   ├── src/memory.rs      # desktop.json
│   ├── src/words.rs       # messages of the core to texts, plurals, dates, fallback to English
│   ├── src/look.rs        # greys, sizes, colour sample, buttons
│   ├── src/views/         # projects.rs, project.rs, shelf.rs, paint.rs, refine.rs
│   ├── texts/en.ftl, ru.ftl
│   └── tests/             # one file per place, look.rs, words.rs, keyboard.rs, performance.rs
└── paint-helper/
    ├── Cargo.toml         # feature `desktop`, on by default
    ├── src/main.rs        # no subcommand: desktop
    └── src/mcp.rs, text.rs
plugin/skills/measure-swatches/SKILL.md   # rough readings, taking a removal back
```

**Structure Decision**: the app is its own crate, so that `paint-core` and the MCP code cannot come to depend on it, and `--no-default-features`
leaves it out completely. `state.rs` knows no egui and `views/` no files, so each can be tested alone.

## Delivery Steps

1. **Core and MCP**: messages as data, rough readings, same-direction warning, search by type, restore. The agent's texts stay the same, except for
   the additions in the contract.
2. **Paint an area (US1)**: window, look, languages, watching files, projects, project.
3. **Shelf (US2)**, 4. **mix or buy (US3)**, 5. **refine (US4)**. Each is usable on its own.

Languages and the automated look checks belong to step 2, because adding them later means touching every screen again.

## Risks

| Risk | Effect | Response |
| :---- | :---- | :---- |
| The Windows program was never started | It may not open, or look different | It is built from the first step on. OpenGL is part of Windows drivers; a virtual machine without one would fail with a message. Check when a machine is available |
| egui changes its interface with most releases | Work on every update | Exact version pinned; egui is used only in `lib.rs`, `look.rs` and `views/` |
| egui looks plainer than Zed out of the box | The app misses the wanted look | Own sample, buttons and spacing in `look.rs`; the user sees the first screen at the end of step 2 |
| Rewriting texts in the core as data changes what the agent reads | Regressions in four features | The existing tests compare the English texts and must pass unchanged |
