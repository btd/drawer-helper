# Implementation Plan: Plan and Change Projects in the App

**Branch**: `006-projects-in-the-app` | **Date**: 2026-12-29 | **Spec**: [spec.md](./spec.md)

## Summary

The app gets everything the agent can already do with projects: create, outline, correct, mark, choose, mix, update, buy, undo, delete. Most of it exists in
`paint-core` and only needs screens. New in the core are four things: outlines proposed from brush strokes, the colour of a given mix, taking back the
last change, and remembering that the user keeps a recipe although the shelf changed. The last three come to the agent before the app. The agent can also give a colour by picture and point, as the app does.

## Technical Context

**Language/Version**: Rust 1.101.0 (edition 2024), pinned in `rust-toolchain.toml`

**Primary Dependencies**: unchanged. No new crate; the outlines need only `image`

**Storage**: the existing files. `project.json` may have no areas and gets one optional field per step; `undo.json` is new beside it. See
[data-model.md](./data-model.md)

**Testing**: `cargo test`, the app without a window as in feature 005, MCP tests in process. New: test renders whose true edges are known

**Target Platform**: as in feature 005: macOS, Linux, Windows (the app there is still unchecked)

**Project Type**: core library, desktop library, one executable

**Performance Goals**: outline within 0.1 s of a stroke; recipes of a new area within 1 s; colour of a mix within 0.1 s

**Constraints**: offline; the window never waits for files or long calculations; nothing needs dragging

**Scale/Scope**: 8 new places in the app, 2 new tools, 8 changed tools, about 20 areas per project

No unknowns remain that change what is built; see [research.md](./research.md).

## Constitution Check

*Checked before research and again after design.*

| Principle | Before | After | How |
| :---- | :---: | :---: | :---- |
| I. Show, Don't Ask to Imagine | ✅ | ✅ | Finished recipes side by side, the mix beside the wanted colour, one more drop shown in advance, black and white copy. No sliders |
| II. The Real Shelf Is the Boundary | ✅ | ✅ | Mixes take owned, mixable paints only; the existing checks are used |
| III. Whole-Drop Recipes | ✅ | ✅ | Plus and minus change whole drops, at most 6 and 3 paints; saved in lowest terms |
| IV. One Core, Thin Clients | ✅ | ✅ | Outlines, mixes, undo and the changes of `project_update` are in the core. The app holds strokes on screen and choices |
| V. Local Files Are the Source of Truth | ✅ | ✅ | Same files, lock and revisions. A change is applied to the newest state, or refused if it touches what somebody else changed |
| VI. Honest Predictions | ✅ | ✅ | Differences in words; the agent gets delta E00 |
| VII. The App and the Agent Can Do the Same | ✅ | ✅ | Two tools close the last gaps for the agent; the [parity list](./contracts/mcp-tools.md#parity) names a test for each outcome |
| VIII. Every Feature Has Designed UX | ✅ | ✅ | Agreed sketches; keys and sizes in the [app contract](./contracts/desktop.md). Clicks do what strokes do |

**Confirmed by the project owner on 2026-12-29**, also the colour by picture and point: the files in [data-model.md](./data-model.md) and the tools in
[contracts/mcp-tools.md](./contracts/mcp-tools.md).

## Project Structure

### Documentation (this feature)

```text
specs/006-projects-in-the-app/
├── spec.md
├── ux-sketch.html
├── prototype/            # test code behind research.md, section 1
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
├── core/
│   ├── src/outline.rs     # new: strokes and clicks to outlines
│   ├── src/mix.rs         # new: colour of a given mix, one more drop
│   ├── src/edit.rs        # new: the changes of project_update, moved here from the MCP code
│   ├── src/replan.rs      # all areas may go; keeping recipes after a shelf change
│   ├── src/projects.rs    # projects without areas, undo.json
│   ├── src/project.rs     # `declined` of a step, no areas
│   ├── src/photo.rs       # colour at a point of a picture
│   ├── src/render.rs      # black and white copies, picture of a tried mix
│   └── tests/             # outline.rs with the test renders, mix.rs, edit.rs, undo.rs
├── desktop/
│   ├── src/work.rs        # new requests; one thread for outlines, one for comparing with the shelf
│   ├── src/state/         # create.rs, outline.rs, step.rs, mixing.rs, shopping.rs
│   ├── src/views/         # create.rs, outline.rs, step.rs, mixing.rs, shopping.rs, settings.rs
│   ├── src/drawing.rs     # picture that can be enlarged, strokes, outline, cross for the keyboard
│   └── texts/en.ftl, ru.ftl
└── paint-helper/src/      # mcp.rs, mcp/projects.rs, text.rs, text/projects.rs
plugin/skills/             # paint-project: undo, keeping recipes, starting without areas; plan-miniature: trying a mix
```

**Structure Decision**: the crates stay as they are. `outline.rs` knows pixels but no paints, so it can be tested alone.

## Delivery Steps

1. **Core and MCP**: projects without areas, `edit.rs`, undo, mixes, keeping recipes. The agent has all of it after this step.
2. **Start a project (US1)**: outlines in the core, then new project, outlining, area with recipes. This is the first version worth using.
3. **Correct and mark (US2)**, 4. **step and mixing (US3)**, 5. **shelf changes and shopping (US4)**, 6. **project and pictures (US5)**,
7. **any colour, correcting paints (US6)**. Each is usable on its own.

## Risks

| Risk | Effect | Response |
| :---- | :---- | :---- |
| On a commercial model's renders, one stroke fills only a piece of a large part; more strokes were not measured there | More strokes are needed than measured on the test renders | Limits are named values in one place. "Take away" and "Draw" always work. A rough outline is enough: 89 % of the recipes stay near |
| A program version from before this feature reads a project without areas or with `declined` | It calls the project damaged, and changes nothing | Rebuild both programs, on Windows and in WSL, before using the same data folder |
| `edit.rs` moves working code | The agent's results change | Existing tests of `project_update` must pass unchanged |
| Enlarging, scrolling and brushing in one picture are new for GPUI in this project | US1 takes longer | Clicks and the keyboard cross already work in feature 005 and are built first |
| The app was never started on Windows | As in feature 005 | Same check, still open |
