# Implementation Plan: Plan Paints from a Reference Picture

**Branch**: `003-plan-from-reference` | **Date**: 2026-12-29 | **Spec**: [spec.md](./spec.md)

## Summary

The agent outlines and names the areas of a reference picture. The core library measures up to three colours per area,
chooses the steps by size and surface, aims for a less vivid colour where the user's paints cannot reach the render, and
picks recipes that share paints within an area. One new tool returns the plan with two pictures. Nothing is saved.

## Technical Context

**Language/Version**: Rust 1.101.0 (edition 2024), pinned in `rust-toolchain.toml`

**Primary Dependencies**: as in features 001 and 002; nothing new

**Storage**: none

**Testing**: `cargo test`; MCP tests in process. Test pictures are made by the tests

**Target Platform**: Windows, Linux (WSL) and macOS

**Project Type**: core library plus one executable

**Performance Goals**: 6 areas with 3 steps and 100 mixable paints within 10 s, including pictures (SC-003)

**Constraints**: offline, only JSON-RPC on stdout, the picture is only read

**Scale/Scope**: one user, up to about 15 areas per picture; 1 new tool

No unknowns remain that change what is built; see [research.md](./research.md).

## Constitution Check

*Checked before research and again after design.*

| Principle | Before | After | How |
| :---- | :---: | :---: | :---- |
| I. Show, Don't Ask to Imagine | ✅ | ✅ | Outlined picture, spheres per step, a bar with true proportions, greyscale copies |
| II. The Real Shelf Is the Boundary | ✅ | ✅ | Recipes from owned paints; paints to buy are named and marked as optional or needed |
| III. Whole-Drop Recipes | ✅ | ✅ | Sharing never offers a 3-paint recipe that does not earn its place |
| IV. One Core, Thin Clients | ✅ | ✅ | All logic and pictures in `paint-core` |
| V. Local Files Are the Source of Truth | ✅ | ✅ | Shelf and readings are only read |
| VI. Honest Predictions | ✅ | ✅ | Picture colour, aim and prediction are shown with both errors |
| VII. MCP Is a First-Class Interface | ✅ | ✅ | MCP first; parity list in the contract |
| VIII. Every Feature Has Designed UX | ✅ | ✅ | UX in the spec; texts and errors in the contract |

**Confirmed by the project owner on 2026-12-29**: the tool in
[contracts/mcp-tools.md](./contracts/mcp-tools.md).

## Project Structure

### Documentation (this feature)

```text
specs/003-plan-from-reference/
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
│   │   ├── reference.rs       # new: polygons to pixels, steps of an area, several colours
│   │   ├── plan.rs            # new: shares, choice of steps, aims, whole plan
│   │   ├── solver.rs          # candidates for sharing, choice per area
│   │   ├── advice.rs          # optional targets in the shopping list
│   │   └── render.rs          # area picture and plan picture
│   └── tests/                 # reference.rs, plan.rs, plus additions to render.rs and performance.rs
└── paint-helper/
    ├── src/mcp.rs, text.rs    # tool reference_plan
    └── tests/mcp.rs
plugin/skills/plan-miniature/SKILL.md
```

**Structure Decision**: the two crates stay. Measuring knows nothing about paints, and planning knows nothing about
pixels, so each can be tested alone. `recipe_find` keeps its behaviour.

## Delivery Steps

1. **Plan from one picture (US1)**: measure, choose steps, less vivid aims, sharing, shopping list, metallic paints, both
   pictures with greyscale copies, skill.
2. **Correct the plan (US2)**: given colours, steps, shares and mixable paints; the skill resends the whole request.
3. **Contrast (US3)**: name areas that are hard to tell apart.

## Risks

| Risk | Effect | Response |
| :---- | :---- | :---- |
| The agent places outlines badly | Colours come from the wrong area | Expected. The user and the agent check the area picture together and correct it in words |
| Real renders behave differently from test colours | Steps look wrong | Limits are named constants; the user and the agent adjust the plan |
| The mixing model is off, mainly with black | Shadows differ from the prediction | Known and postponed; the dry-swatch reminder stays |
