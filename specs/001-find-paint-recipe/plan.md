# Implementation Plan: Find a Paint Recipe

**Branch**: `001-find-paint-recipe` | **Date**: 2026-12-29 | **Spec**: [spec.md](./spec.md)

## Summary

An agent can keep the user's paint shelf, find whole-drop recipes for one or several colours using only
owned paints, and say when buying a specific paint makes more sense. A Rust core library checks every
allowed recipe with a Kubelka-Munk mixing model against an imported Vallejo catalogue. One executable
exposes it over MCP with text, structured data and comparison images.

## Technical Context

**Language/Version**: Rust 1.101.0 (edition 2024), pinned in `rust-toolchain.toml`

**Primary Dependencies**: core: `palette` 0.7.7, `serde`, `serde_json`, `schemars` 1.2, `resvg` 0.51,
`tempfile` 3.27, `thiserror`. Executable: `rmcp` 3.17.1, `tokio` 1.55, `tracing`, `tracing-subscriber`,
`clap`

**Storage**: `shelf.json` in the data folder; catalogue JSON built into the executable

**Testing**: `cargo test`; MCP tests run the server in process through an `rmcp` client over
`tokio::io::duplex`

**Target Platform**: Windows, Linux (WSL Ubuntu) and macOS from the first step. Mainly used on Windows and
WSL, built on macOS and WSL

**Project Type**: core library plus one executable (headless MCP mode now, desktop mode later)

**Performance Goals**: one target within 2 s and five within 5 s, with 100 mixable paints and images

**Constraints**: offline, no database, only JSON-RPC on stdout

**Scale/Scope**: one user, up to a few hundred owned paints, about 1,400 catalogue paints, 5 tools

No unknowns remain; see [research.md](./research.md).

## Constitution Check

*Checked before research and again after design.*

| Principle | Before | After | How |
| :---- | :---: | :---: | :---- |
| I. Show, Don't Ask to Imagine | ✅ | ✅ | Shaded spheres in colour and greyscale for every choice; no sliders. Overviews compare single colours, so area proportions do not apply |
| II. The Real Shelf Is the Boundary | ✅ | ✅ | Recipes take only owned matte and satin paints; purchase advice follows fixed rules |
| III. Whole-Drop Recipes | ✅ | ⚠️ | Exhaustive search within the limits. The margin is provisional, see below |
| IV. One Core, Thin Clients | ✅ | ✅ | `paint-core` has no MCP or GUI dependency; one executable |
| V. Local Files Are the Source of Truth | ✅ | ✅ | Readable JSON; lock, reread, hash check and atomic rename |
| VI. Honest Predictions | ✅ | ✅ | Error, verdict and confidence on every result; chart and measured colours separate |
| VII. MCP Is a First-Class Interface | ✅ | ✅ | MCP first; parity list in the contract |
| VIII. Every Feature Has Designed UX | ✅ | ✅ | UX in the spec; texts, defaults and errors in the contract |

The project owner confirmed workspace structure, data schemas and MCP contracts on 2026-12-29.

## Project Structure

### Documentation (this feature)

```text
specs/001-find-paint-recipe/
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
README.md
rust-toolchain.toml
Cargo.toml
.cargo/config.toml            # linker for the Linux build
.claude-plugin/marketplace.json  # local marketplace for the plugin
data/
├── catalogue/vallejo.json     # normalised catalogue, committed
├── sources/                   # downloaded source data, not committed
└── fonts/                     # font for images
plugin/                        # Claude plugin: MCP server and add-paints skill
crates/
├── core/                      # paint-core
│   ├── src/
│   │   ├── colour.rs          # forms, conversions, delta E, difference in words
│   │   ├── catalogue.rs       # built-in paints, search
│   │   ├── shelf.rs           # shelf file, locking, edits
│   │   ├── mixer.rs           # PigmentMixer, Kubelka-Munk model
│   │   ├── solver.rs          # recipe search and choice
│   │   ├── advice.rs          # verdict, advice, shopping list
│   │   └── render.rs          # SVG and PNG images
│   ├── examples/import_catalogue.rs
│   └── tests/
└── paint-helper/              # the executable
    ├── src/
    │   ├── lib.rs             # server, also used by tests
    │   ├── main.rs            # `paint-helper mcp`
    │   └── mcp.rs             # five tools
    └── tests/mcp.rs
```

**Structure Decision**: two crates. The core stays free of MCP and GUI code, and the executable holds the
MCP server. The desktop app can be added later as a module or crate without changing the core.

## Delivery Steps

Each step is usable on its own.

1. **Foundation and recipes (US1)**: builds for all three systems, catalogue import, reading the shelf,
   mixer, solver, and `recipe_find` for one target. The shelf file is written by hand.
2. **Shelf (US2)**: the user can move their collection over and correct colours through an agent.
   A Claude plugin holds the server and a skill for adding paints from photos.
3. **Buying advice (US3)**: advice rules and the suggested paint.
4. **Planning (US4)**: several targets and the shopping list.
5. **Images (US5)**: comparison and overview images.

## Risks

| Risk | Effect | Response |
| :---- | :---- | :---- |
| Chart colours are off by a median of about 7 delta E between sources | Early recipes and purchase advice are rough | Known and accepted: the user corrects colours over time, and results say `estimated` until then |
| The mixing model does not match real acrylics | Predicted and dry colours differ | Predictions show their error and the dry-swatch reminder; replaceable mixer |
| The Windows build is only checked for compiling, and nothing has run on Windows or Linux yet | Problems appear when linking or running | Build for all three from step 1; a separate agent tests on Windows and WSL |
| Product types are inferred from ranges | A paint is wrongly included or excluded | `shelf_update` can correct the type |

## Complexity Tracking

| Violation | Why Needed | Simpler Alternative Rejected Because |
| :---- | :---- | :---- |
| The third-paint margin (1.5) is not yet based on real paint, as Principle III requires | The user does not plan a mixing trial, and swatches of single paints do not test mixing. The value stays provisional | Leaving out 3-paint recipes would make more colours out of reach |
