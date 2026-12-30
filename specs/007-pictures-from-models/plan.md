# Implementation Plan: Pictures from 3D Models

**Branch**: `007-pictures-from-models` | **Date**: 2026-12-30 | **Spec**: [spec.md](./spec.md)

## Summary

The core reads STL files and draws them itself, without a graphics card, so app and agent get the same picture. A picture of a model is an ordinary picture of a project with a second file beside it, the shape as
seen there. With this shape, the brush of feature 006 follows grooves and edges in place of colours. The grey of the model is never mixed: such an area needs a colour from elsewhere.

## Technical Context

**Language/Version**: Rust 1.101.0 (edition 2024), pinned in `rust-toolchain.toml`

**Primary Dependencies**: unchanged. No new crate

**Storage**: the existing files. A picture in `project.json` gets one optional field; one new file beside the picture. See [data-model.md](./data-model.md)

**Testing**: `cargo test`; small models made in the tests; the owner's model, if its path is given, for speed and outlines. It is never copied into the repository

**Target Platform**: as in feature 006: macOS, Linux, Windows (the app there is still unchecked)

**Project Type**: core library, desktop library, one executable

**Performance Goals**: test model on screen within 3 s, turning within 0.1 s, a stroke within 0.1 s

**Constraints**: offline; the agent needs no display; the window never waits; model files are only read

**Scale/Scope**: up to 10 million triangles and 1 GB; 1 new place in the app, 1 new tool, 5 changed tools

No unknowns remain that change what is built; see [research.md](./research.md).

## Constitution Check

*Checked before research and again after design.*

| Principle | Before | After | How |
| :---- | :---: | :---: | :---- |
| I. Show, Don't Ask to Imagine | ✅ | ✅ | The real shape from every side in place of an imagined one. Planned colours on the model are a later feature |
| II. The Real Shelf Is the Boundary | ✅ | ✅ | Unchanged |
| III. Whole-Drop Recipes | ✅ | ✅ | Unchanged |
| IV. One Core, Thin Clients | ✅ | ✅ | Reading, drawing, shape and outlines are in the core. The app only shows the drawn picture and passes on turns |
| V. Local Files Are the Source of Truth | ✅ | ✅ | `project.json` stays readable; the shape file is a picture like the others. The model is named by its path and not changed |
| VI. Honest Predictions | ✅ | ✅ | No recipe from a grey that means nothing |
| VII. The App and the Agent Can Do the Same | ✅ | ✅ | Tool first, then the place in the app. A test for each line of the [parity list](./contracts/mcp-tools.md#parity) |
| VIII. Every Feature Has Designed UX | ✅ | ✅ | In the spec, keys and sizes in the [app contract](./contracts/desktop.md). Nothing needs dragging |

**Confirmed by the project owner on 2026-12-30**: the files in [data-model.md](./data-model.md) and the tools in [contracts/mcp-tools.md](./contracts/mcp-tools.md).

## Project Structure

### Documentation (this feature)

```text
specs/007-pictures-from-models/
├── spec.md
├── plan.md
├── research.md
├── prototype/model.rs    # test code behind research.md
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
├── core/
│   ├── src/stl.rs         # new: files to parts, limits, up
│   ├── src/model.rs       # new: view, drawing, shape file, side names
│   ├── src/outline.rs     # canvas from a shape; outlines from places
│   ├── src/plan.rs        # pictures of models: input, no colour from them; `places` of an area
│   ├── src/replan.rs      # the same for changed areas
│   ├── src/render.rs      # four sides in one image
│   ├── src/point.rs       # no colour at a point of a picture of a model
│   ├── src/project.rs     # `model` of a picture
│   ├── src/projects.rs    # shape file beside the picture
│   └── tests/             # stl.rs, model.rs, shape.rs, performance.rs
├── desktop/
│   ├── src/work.rs, src/work/model.rs   # one thread that reads and draws the model
│   ├── src/work/sketch.rs               # outlining along the shape
│   ├── src/drawing.rs, src/turning.rs   # dragging, wheel, keys
│   ├── src/views/create.rs, src/views/settings.rs   # ways to a model; what a picture shows
│   ├── src/state/step.rs, src/views/choose.rs, src/choosing.rs   # no colour from a model
│   ├── src/words.rs
│   ├── src/state/model.rs, src/views/model.rs
│   ├── src/state/outline.rs, src/views/outline.rs   # colour required, lost shape
│   └── texts/en.ftl, ru.ftl
└── paint-helper/src/      # mcp/models.rs, mcp/projects.rs, text/models.rs, text/projects.rs, mcp.rs, text.rs
plugin/skills/             # plan-miniature, paint-project: models, places
```

**Structure Decision**: the crates stay as they are. `stl.rs` and `model.rs` know no projects and no paints, so they can be tested alone.

## Delivery Steps

1. **Core and MCP**: read, draw, `model_view`, pictures from models in projects, colour required. The agent has all of it except `places` after this step.
2. **Turn and take pictures in the app (US1)**: the first version worth using. The brush still follows colours there.
3. **Brush along the shape (US2)**, with `places` for the agent first.
4. **Parts (US3)** in the app.
5. **Colour required (US4)** in the app. The core refuses from step 1 on, so no wrong recipe is possible in between.

## Risks

| Risk | Effect | Response |
| :---- | :---- | :---- |
| A careless stroke touches a neighbour and takes it whole | More strokes to correct, seen once in the trial | Tuned with careless strokes in the test; "Take away", "Undo" and "Draw" always work |
| Only one model was at hand | Other models may be cut, placed or oriented differently | "Stand upright", "This is the front", hiding. Values are named in one place |
| Large models on a slower computer | Turning is not smooth | Coarse while turning; the limit names itself before reading |
| A program from before this feature reads a project with a picture of a model | It calls the project damaged, and changes nothing | Rebuild on Windows and in WSL before using the same data folder |
| Paths differ between Windows and WSL | The model is asked for again after a change of system | Only for further pictures; everything else works |
