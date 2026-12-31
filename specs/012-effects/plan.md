# Implementation Plan: Effects

**Branch**: `012-effects` | **Date**: 2026-12-31 | **Spec**: [spec.md](./spec.md)

## Summary

A project gets a list of up to five effects, each with strokes for each picture, how much, and one or two steps with recipes. The core draws them over the painted picture from the maps of feature 011:
every effect is a fixed pattern that the strokes uncover. An effect starts with the simplest recipe from owned paints that is near its usual colour, so none needs a weathering paint. The same strokes
limit a highlight to places. The agent sets everything through `project_replan`; the app gets a page for an effect and a card for the shadow.

## Technical Context

**Language/Version**: Rust 1.101.0 (edition 2024)

**Primary Dependencies**: no new ones

**Storage**: `project.json`, version 2 only for projects that use the new fields ([data-model.md](./data-model.md))

**Testing**: `cargo test`: generated shapes, MCP client in process, app state without a window, screenshots and sheet

**Target Platform**: Windows 10 and 11, macOS, Linux as before

**Project Type**: core library, MCP server and desktop app in one workspace

**Performance Goals**: effect within 0.5 s after a stroke; small pictures within 1 s

**Constraints**: offline; same pixels in both clients; projects without effects unchanged on disk

**Scale/Scope**: 3 new files in the core, 1 new page, 5 changed tools, 2 skills

No unknowns remain that change what is built; see [research.md](./research.md).

## Constitution Check

*Checked before research and again after design.*

| Principle | Before | After | How |
| :---- | :---: | :---: | :---- |
| I. Show, Don't Ask to Imagine | ✅ | ⚠ | Choices and amounts are pictures of this model, no sliders. One rule needs a wider wording, see below |
| II. The Real Shelf Is the Boundary | ✅ | ✅ | Starts from owned paints. Metallics only as they are. Buying as for areas |
| III. Whole-Drop Recipes | ✅ | ✅ | Same search, same limits |
| IV. One Core, Thin Clients | ✅ | ✅ | Strokes, what suits, recipes and drawing are in the core |
| V. Local Files Are the Source of Truth | ✅ | ✅ | Readable strokes in the project file |
| VI. Honest Predictions | ✅ | ✅ | The planned colour is that of the recipe. Tools also give the usual colour it was near to. Matt blood and guessed shapes are said |
| VII. The App and the Agent Can Do the Same | ✅ | ✅ | [Parity](./contracts/mcp-tools.md#parity), MCP first in each step |
| VIII. Every Feature Has Designed UX | ✅ | ✅ | In the spec and the [contract](./contracts/desktop.md) |

### Rule that needs a wider wording

| Rule | Why it does not hold | Simpler way that was rejected |
| :---- | :---- | :---- |
| I: "Photo recolouring MUST preserve the lightness of the source photo … Planned highlights MAY add light to it." | Mud, chips and blood are darker or lighter than what is below. That is their purpose. Folds stay visible in the clean picture, which is always available | Effects only as a change of hue: mud on white would be white |

**Proposed amendment 1.6.2**, to be confirmed by the owner: the last sentence becomes "Planned highlights and effects MAY change it."

## Project Structure

### Documentation (this feature)

```text
specs/012-effects/
├── spec.md
├── plan.md
├── research.md
├── data-model.md
├── contracts/mcp-tools.md
├── contracts/desktop.md
├── quickstart.md
└── tasks.md              # created by /speckit-tasks
```

### Source Code (repository root)

```text
crates/core/
├── src/
│   ├── strokes.rs        # new: strokes and shapes, cover, checks
│   ├── effects.rs        # new: kinds, materials, what suits, usual colours, steps, all named values
│   ├── weathering.rs     # new: draws the five effects, small pictures for choices and amounts
│   ├── relief.rs         # what runs down
│   ├── painting.rs       # highlights left out in places, card of the shadow
│   ├── solver.rs         # simplest recipe within a limit
│   ├── plan.rs, project.rs, replan.rs, edit.rs, projects.rs   # fields, version, changes, shopping
│   └── render.rs         # images of the choices
└── tests/
crates/paint-helper/src/
├── mcp.rs, mcp/projects.rs, text.rs
crates/desktop/
├── src/state/effect.rs, src/work/effects.rs, src/views/effect.rs   # new: draft, background thread, page
├── src/state/outline.rs, src/views/outline.rs, src/views/project.rs
├── texts/en.ftl, ru.ftl
└── tests/
plugin/skills/plan-miniature/, plugin/skills/paint-project/
```

**Structure Decision**: no new crate. `project.rs` and `plan.rs` have over 1500 lines each, so effects get their own files. Steps of areas and effects share their content; only the name of the step differs.

## Delivery Steps

Each leaves a working program.

1. **Core, pictures (US1, US2)**: strokes, materials, what suits, the five effects, tests on generated shapes.
2. **Core, plan (US3)**: steps, simplest recipes, file version, changes, undo, shopping.
3. **Agent (US6)**: `project_replan`, `project_picture`, `project_open`, `project_update`. From here effects can be used.
4. **App (US1, US2, US3)**: project page, cards, page of an effect. The owner looks at real pictures here, because the look is a matter of taste (SC-008).
5. **Highlights in places and shadow (US4, US5)**: agent first, then the page of an area.
6. Skills, README, screenshots in both languages, release build, walk through both clients.

## Risks

| Risk | Effect | Response |
| :---- | :---- | :---- |
| Effects do not look like the owner's painting | The picture misleads | Owner checks after step 4. All values in one file |
| Chips and rust are weak in dark plain renders | Little is seen there | Said in the help text. Not measured with real areas; checked in step 4 |
| Usual colours were tried with chart colours only | Real paint differs | The same as for all recipes; swatches correct it |
| Steps can belong to an area or an effect | Many places that name a step change | Done first in step 2, before anything uses it |
| Many strokes make the file large | Slow to open | Points on a line are left out. Performance test with 500 strokes |
| Older version of the app on another computer | Cannot open projects with effects, and says that the version is newer | Update both |
