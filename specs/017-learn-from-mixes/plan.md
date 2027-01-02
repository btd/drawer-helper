# Implementation Plan: Learn from Real Mixes

**Branch**: `main` | **Date**: 2027-01-02 | **Spec**: [spec.md](./spec.md)

## Summary

A place in a swatch photo can belong to a mix. From all saved mixes the core works out how strong each paint is, and gives this to the mixer as part of the paint. So every recipe, plan and replacement uses it without a change of its own. The printed sheet gets boxes for mixes.

## Technical Context

**Language/Version**: Rust 1.101.0 (edition 2024)

**Primary Dependencies**: no new ones

**Storage**: one optional list in `swatches.json`. Strengths are not saved ([data-model.md](./data-model.md))

**Testing**: `cargo test`: simulated mixes and generated photos in the core, MCP client in process, app state without a window, screenshots

**Target Platform**: Windows 10 and 11, macOS, Linux as before

**Project Type**: core library, MCP server and desktop app in one workspace

**Performance Goals**: limits of feature 001 with 100 paints and 50 mixes. The strengths of these need 1.6 ms in the simulation

**Constraints**: offline. Without a measured mix, all results are the same to the last digit

**Scale/Scope**: 1 new file in the core, changes in about 12 core files, 7 tools, 5 pages

No unknowns remain that change what is built. The method was tried with the owner's paints and invented strengths; see [research.md](./research.md). How well it describes real paint is only known after the first real mixes. A measured recipe is right in any case.

## Constitution Check

*Checked before research and again after design.*

| Principle | Before | After | How |
| :---- | :---: | :---: | :---- |
| I. Show, Don't Ask to Imagine | ✅ | ✅ | Expected and measured side by side, large |
| II. The Real Shelf Is the Boundary | ✅ | ✅ | Mixes on a sheet only from owned paints |
| III. Whole-Drop Recipes | ✅ | ✅ | Same limits for measured mixes |
| IV. One Core, Thin Clients | ✅ | ✅ | Learning and mixing are in the core. Clients only name mixes |
| V. Local Files Are the Source of Truth | ✅ | ✅ | Uncorrected values are saved, everything else follows from them |
| VI. Honest Predictions | ✅ | ✅ | Measured recipes are marked. A mix that does not fit is named. Catalogue colours stay as they are |
| VII. The App and the Agent Can Do the Same | ✅ | ✅ | [Parity](./contracts/mcp-tools.md#parity) |
| VIII. Every Feature Has Designed UX | ✅ | ✅ | Spec and [contract](./contracts/desktop.md) |

No amendment. The owner has to confirm the file format and the contract of the tools before code is written.

## Project Structure

```text
crates/core/
├── src/
│   ├── learning.rs                 # new: groups, strengths, which mixes fit
│   ├── mixer.rs                    # strength, measured mixes
│   ├── swatches.rs, measure.rs     # mixes in photos
│   ├── catalogue.rs, shelf.rs      # learned data of a paint
│   ├── advice.rs, solver.rs, compromise.rs   # give paints to the mixer
│   ├── projects.rs                 # mixes of open steps, the proposed one
│   ├── sheet.rs, sheet/            # boxes, code version 2
│   └── render.rs                   # picture with both colours
└── tests/learning.rs               # new
crates/paint-helper/src/mcp.rs, text.rs, mcp/projects.rs
crates/desktop/
├── src/state/, src/views/          # refine, swatch_sheet, mixing, step, paint
├── texts/en.ftl, ru.ftl
└── tests/
plugin/skills/measure-swatches/SKILL.md
```

**Structure Decision**: the learned data travels with the paint ([research §7](./research.md#7-how-it-reaches-every-calculation)). So no calculation can forget it.

## Delivery Steps

Each leaves a working program.

1. **Learning in the core**: mixes in the file, colours, strengths, mixer. Checked by simulation and by the comparison of results without mixes (US1).
2. **Measure, save, see, remove through the agent** (US1, US3, US4).
3. **The same in the app** (US1, US4).
4. **The sheet** in the core and both clients (US2, US3).
5. Parity, readme, screenshots in both languages, release build, walk through both clients.

## Risks

| Risk | Effect | Response |
| :---- | :---- | :---- |
| Real paints do not follow one strength each | Other ratios do not get better | Measured recipes are still right. The first real mixes show it, and the two values in research §2 can be adjusted |
| Exchanged drops are saved | Recipes with these paints get worse, and the program cannot notice | The drops stand beside the colours before saving. Correcting or removing takes everything back |
| Colours of the paints are only from the catalogue | Their error is taken for strength | The note before saving, and boxes for these paints on the sheet |
| A page full of mixes has a fine code | A phone photo is not read | Tested with 32 mixes of three paints. If it fails, such pages get fewer boxes |
