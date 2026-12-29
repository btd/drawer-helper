# Implementation Plan: Save Paint Plans as Projects

**Branch**: `004-save-paint-projects` | **Date**: 2026-12-29 | **Spec**: [spec.md](./spec.md)

## Summary

A project is a folder with one readable JSON file and copies of its pictures. It keeps the input and the result of a plan, so recipes stay
as they were, while ownership is checked against today's shelf. Planning learns to measure areas in several pictures. Eight new tools
save, open, change, mark and delete projects and make one shopping list for all of them.

## Technical Context

**Language/Version**: Rust 1.101.0 (edition 2024), pinned in `rust-toolchain.toml`

**Primary Dependencies**: as before; nothing new

**Storage**: `<data-dir>/projects/<folder>/project.json` and `pictures/`; see [data-model.md](./data-model.md)

**Testing**: `cargo test`; MCP tests in process. Test pictures are made by the tests

**Target Platform**: Windows, Linux (WSL) and macOS

**Project Type**: core library plus one executable

**Performance Goals**: with 50 projects, list and shopping list within 2 s; opening with 3 pictures within 5 s (SC-004)

**Constraints**: offline, only JSON-RPC on stdout, original pictures are only read, no half-saved project

**Scale/Scope**: one user, about 50 projects with up to 15 areas and about 5 pictures; 8 new tools, 1 changed

No unknowns remain that change what is built; see [research.md](./research.md).

## Constitution Check

*Checked before research and again after design.*

| Principle | Before | After | How |
| :---- | :---: | :---: | :---- |
| I. Show, Don't Ask to Imagine | ✅ | ✅ | Opening shows the plan and area pictures with greyscale copies; the next step has its own |
| II. The Real Shelf Is the Boundary | ✅ | ✅ | Own recipes need owned paints. A saved recipe with a paint that is no longer owned is marked, and the paint is on the shopping list |
| III. Whole-Drop Recipes | ✅ | ✅ | Own recipes follow the limits; others go into a note |
| IV. One Core, Thin Clients | ✅ | ✅ | Files, merging, progress and shopping list in `paint-core` |
| V. Local Files Are the Source of Truth | ✅ | ✅ | Readable JSON, revision check, errors with file and place |
| VI. Honest Predictions | ✅ | ✅ | Saved predictions stay visible; the user is told when today's prediction differs |
| VII. MCP Is a First-Class Interface | ✅ | ✅ | MCP first; parity list in the contract |
| VIII. Every Feature Has Designed UX | ✅ | ✅ | UX in the spec; texts and errors in the contract |

**Must be confirmed by the project owner before coding**: the files in [data-model.md](./data-model.md) and the tools in
[contracts/mcp-tools.md](./contracts/mcp-tools.md).

## Project Structure

### Documentation (this feature)

```text
specs/004-save-paint-projects/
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
│   │   ├── project.rs         # new: the saved form, checks, progress, next step, shelf changes, shopping list
│   │   ├── projects.rs        # new: folders, copies of pictures, revision, save, find, delete
│   │   ├── replan.rs          # new: merge changes into the input, combine old and new steps
│   │   ├── plan.rs            # several pictures; input can be saved
│   │   ├── file.rs            # lock in the data folder for files in subfolders
│   │   └── render.rs          # one area picture per picture, done marks
│   └── tests/                 # project.rs, projects.rs, replan.rs, plus additions to plan.rs, render.rs, performance.rs
└── paint-helper/
    ├── src/mcp.rs             # reference_plan with several pictures
    ├── src/mcp/projects.rs    # new: the eight tools
    ├── src/text.rs            # texts shared by plans and projects
    ├── src/text/projects.rs   # new: texts of projects
    └── tests/mcp.rs, projects.rs
plugin/skills/
├── paint-project/SKILL.md     # new
└── plan-miniature/SKILL.md    # several pictures, offer to save
```

**Structure Decision**: the two crates stay. `project.rs` knows no files and `projects.rs` no recipes, so each can be tested alone. A saved project is
turned back into a `PaintPlan`, so texts and pictures are shared with `reference_plan`.

## Delivery Steps

1. **Save and open (US1)**: files, saving with chosen recipes, list, open, rename, delete, the skill.
2. **Several pictures (US2)**: planning with several pictures, further pictures in projects, taking an area from another picture. This needs a first
   `project_replan` for single areas.
3. **Continue painting (US3)**: marks, next step, own recipes, notes, shelf changes, update with preview.
4. **Shopping list (US4)**: one list for all unfinished projects.

The file format of step 1 already has labels and kinds of pictures and `done`, so later steps need no conversion.

## Risks

| Risk | Effect | Response |
| :---- | :---- | :---- |
| The user's first real plan (T035 of feature 003) changes what a plan contains | The file format changes | `version` in the file; projects saved before then can be planned again |
| The agent changes a project without asking | Wrong marks or recipes | Results name every change, and marks can be taken back. Losing done steps needs `lose_done` |
| Pictures fill the disk | About 1 GB for 50 projects with 5 photos each | Accepted by the user; removing a picture or project frees the space |
| Program versions predict colours differently | An unchanged recipe is reported as moved | Correct to report: today's prediction does differ. Recipes stay |
