# Implementation Plan: Highlight Techniques

**Branch**: `011-highlight-techniques` | **Date**: 2026-12-31 | **Spec**: [spec.md](./spec.md)

## Summary

Two new steps, dry brush and edges, join shadow, base and highlight, which now means layers. The list of steps of an area is its choice of highlights, so old files stay as they are.
The core works out from the saved shape of a picture where edges, raised parts and hollows are, what surface an area has, and which highlights suit it. One painter draws them for the app and
the agent. The app gets small pictures to tick in place of "Surface" and "Colours".

## Technical Context

**Language/Version**: Rust 1.101.0 (edition 2024)

**Primary Dependencies**: no new ones

**Storage**: `project.json`, same version, two new values for a step, two for a surface ([data-model.md](./data-model.md))

**Testing**: `cargo test`: generated shapes, MCP client in process, app state without a window, screenshots and sheet

**Target Platform**: Windows 10 and 11, macOS, Linux as before

**Project Type**: core library, MCP server and desktop app in one workspace

**Performance Goals**: large picture within 0.5 s, small pictures within 1 s after a press. The parts measured so far add up to less than 0.2 s

**Constraints**: offline; same picture in both clients; old projects keep their recipes

**Scale/Scope**: 3 new files in the core, 1 new element, 4 changed tools, 2 skills

No unknowns remain that change what is built; see [research.md](./research.md).

## Constitution Check

*Checked before research and again after design.*

| Principle | Before | After | How |
| :---- | :---: | :---: | :---- |
| I. Show, Don't Ask to Imagine | ✅ | ✅ | Every highlight is shown on the area itself. One rule was extended, see below |
| II. The Real Shelf Is the Boundary | ✅ | ✅ | New steps use the same search for recipes and for paints to buy |
| III. Whole-Drop Recipes | ✅ | ✅ | Unchanged |
| IV. One Core, Thin Clients | ✅ | ✅ | Surface, suggestions, colours and painter are in the core |
| V. Local Files Are the Source of Truth | ✅ | ✅ | No conversion; undo as today |
| VI. Honest Predictions | ✅ | ✅ | The app says that the picture is a direction. Steps that do not show are named |
| VII. The App and the Agent Can Do the Same | ✅ | ✅ | [Parity](./contracts/mcp-tools.md#parity). The missing shadow choice in the app is in the spec, with the feature that adds it |
| VIII. Every Feature Has Designed UX | ✅ | ✅ | In the spec and the [contract](./contracts/desktop.md) |

### Rule that was extended

| Rule | Why it did not hold | Simpler way that was rejected |
| :---- | :---- | :---- |
| I: "Photo recolouring MUST preserve the lightness of the source photo for zone colours, so folds, highlights and shadows stay visible" | A drawn edge or dry brush adds light where the picture has none. That is the purpose of the feature. Folds and shadows stay visible | Highlights only where the picture is light already: that is today's picture, in which all three look the same |

**Amendment 1.6.1**, confirmed by the owner on 2026-12-31: "Planned highlights MAY add light to it." was added to that rule.

## Project Structure

### Documentation (this feature)

```text
specs/011-highlight-techniques/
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
│   ├── relief.rs         # new: maps from the shape, or from light and dark
│   ├── highlights.rs     # new: surface, suggestions, colours, choices, all named values
│   ├── painting.rs       # new: the painter and the small pictures; today's painting moves here from render.rs
│   ├── plan.rs           # five steps, surfaces, paint with other colours
│   ├── project.rs, replan.rs   # keeps the steps of unchanged areas
│   └── render.rs         # image of the choices, up to five colours
└── tests/                # shapes, old project file, performance
crates/paint-helper/src/
├── mcp.rs, mcp/projects.rs, text.rs   # inputs, results, texts
crates/desktop/
├── src/look/elements.rs  # tick card
├── src/look/colours.rs   # up to five colours
├── src/state/outline.rs, src/work.rs, src/work/sketch.rs   # choices in the background, relief kept in memory
├── src/views/outline.rs, src/views/project.rs
├── texts/en.ftl, ru.ftl
└── tests/sheet/mod.rs
plugin/skills/plan-miniature/, plugin/skills/paint-project/
```

**Structure Decision**: no new crate. `render.rs` has over 1000 lines, so the painter gets its own file.

## Delivery Steps

Each leaves a working program.

1. **Core**: relief, painter, five steps. Pictures of old projects show their highlight as layers.
2. **Agent (US2, US4 in part)**: `steps` and colours. Before the app, as the constitution asks.
3. **App (US1, US2)**: tick cards, large picture, steps with how to do them. The owner looks at the sheet and at real pictures here, because the look is a matter of taste.
4. **Suggestions (US3)** in both, with "Show the others" and "Show highlights".
5. **"Suggested" in the image of the choices, and instructions for the agent (US4)**. The image itself comes with step 3, before the app gets its small pictures.
6. README, screenshots in both languages, release build, walk through both clients.

Until step 4 a new area starts with layers, or with one colour if it is small, as today.

## Risks

| Risk | Effect | Response |
| :---- | :---- | :---- |
| The limits for surfaces come from one real model | Wrong suggestions on others | One press corrects it; values in one place; generated shapes guard against new mistakes |
| SC-002 is met with 6 of 7, without reserve | One wrong area fails it | Smoke is the closest: 7.6 % hollows in one measurement, the limit is 6 % |
| In enlarged views 5 of 30 parts were wrong | As above | Not examined. The app's own views start at zoom 1 |
| Up to five recipes for each area | Saving takes longer, more paints | Paints are shared within an area, as today. Performance test with five steps |
| Drawn highlights look unlike real ones | The choice misleads | Owner checks after step 3 (SC-008) |
| Dry brush is weak in plain renders | Its card looks like one colour on smooth cloth | Known and accepted in the spec |
| Older version of the app on another computer | Cannot open projects with the new steps, and says so | Update both |
