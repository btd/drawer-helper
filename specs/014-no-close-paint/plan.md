# Implementation Plan: When No Paint Comes Close

**Branch**: `main` | **Date**: 2027-01-01 | **Spec**: [spec.md](./spec.md)

## Summary

For a colour that no owned recipe comes within 5 of (delta E 2000), a second search picks up to three compromises with a measure for large differences. The paints to buy that are closer than all of them, pure or mixed with one owned paint, are worked out when the step is looked at. Shadows that are worked out lose vividness in the same proportion as light. Each paint says whether its colour is from the catalogue, and the shelf names the few that are worth a swatch.

## Technical Context

**Language/Version**: Rust 1.101.0 (edition 2024)

**Primary Dependencies**: no new ones. `palette` has Oklab

**Storage**: one optional field in `project.json` ([data-model.md](./data-model.md))

**Testing**: `cargo test`: core, MCP client in process, app state without a window, screenshots

**Target Platform**: Windows 10 and 11, macOS, Linux as before

**Project Type**: core library, MCP server and desktop app in one workspace

**Performance Goals**: a saved step opens within 0.5 s. The second search runs once for each plan, only if a colour is not reached

**Constraints**: offline; recommended recipes and advice for colours that are reached stay the same

**Scale/Scope**: 1 new file in the core, no new tool, 6 changed tools, 3 pages of the app

No unknowns remain that change what is built; see [research.md](./research.md).

## Constitution Check

*Checked before research and again after design.*

| Principle | Before | After | How |
| :---- | :---: | :---: | :---- |
| I. Show, Don't Ask to Imagine | ✅ | ✅ | Every way stands beside the wanted colour |
| II. The Real Shelf Is the Boundary | ✅ | ✅ | Paints to buy are named only if nothing owned is close and they are closer. They are marked. A mix with one is an offer. It becomes the recipe of the step when the paint is owned |
| III. Whole-Drop Recipes | ✅ | ✅ | Same limits, one series |
| IV. One Core, Thin Clients | ✅ | ✅ | Compromises, their names, paints to buy and the swatch list are in the core |
| V. Local Files Are the Source of Truth | ✅ | ✅ | One readable field, for a mix that waits for a paint |
| VI. Honest Predictions | ✅ | ✅ | "Nothing you own is close" comes first. Catalogue colours are marked |
| VII. The App and the Agent Can Do the Same | ✅ | ✅ | [Parity](./contracts/mcp-tools.md#parity), MCP first |
| VIII. Every Feature Has Designed UX | ✅ | ✅ | Spec and [contract](./contracts/desktop.md) |

No amendment.

## Project Structure

```text
crates/core/
├── src/
│   ├── compromise.rs       # new: the search, names of the ways, paints to buy, all limits
│   ├── colour.rs           # the measure for large differences
│   ├── solver.rs           # shares its walk through all recipes
│   ├── advice.rs, plan.rs  # compromises instead of the closest recipe when nothing is close
│   ├── highlights.rs       # shadows
│   ├── project.rs, edit.rs # paints to buy of a saved step, taking one
│   ├── projects.rs         # paints that are worth a swatch
│   └── render.rs           # rows in the picture
└── tests/compromise.rs     # new
crates/paint-helper/src/mcp.rs, mcp/projects.rs, text.rs
crates/desktop/
├── src/views/step.rs, colour.rs, shelf.rs, src/look/colours.rs, src/state/step.rs
├── texts/en.ftl, ru.ftl
└── tests/
plugin/skills/plan-miniature/, paint-project/, measure-swatches/
```

**Structure Decision**: one new file, because recipes for a single colour, plans and saved projects all need it.

## Delivery Steps

Each leaves a working program.

1. **Shadows (US3)**: one rule, first, because it changes which colours are not reached.
2. **Compromises and paints to buy in the core (US1, US2)**.
3. **Agent (US5)**: texts, pictures, taking a paint, skills.
4. **App (US1, US2)**: step and single colour.
5. **Measured or not, worth a swatch (US4)**: core, agent, app.
6. Readme, screenshots in both languages, release build, walk through both clients.

## Risks

| Risk | Effect | Response |
| :---- | :---- | :---- |
| The measure was compared with the eye of the owner for one colour only | Another order than the eye sees | Up to three ways are shown, and the owner looks at five colours (SC-007) |
| Catalogue colours are off by 7.5 (median) | A paint to buy is not closer in reality | It is marked. The agent does not rank paints that are about equal |
| Saved projects have recipes of the old search | The first look shows old ways | They get names too. Planning the area again brings the new ones |
| The new shadow is duller than the owner likes | The plan looks flat | The shadow can be picked as before. One named rule |
