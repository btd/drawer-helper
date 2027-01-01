# Tasks: Several Ways to a Colour, and Replacing a Paint You Can't Get

**Input**: Design documents from `specs/013-replace-paint/`

**Prerequisites**: [plan.md](./plan.md), [spec.md](./spec.md), [research.md](./research.md), [data-model.md](./data-model.md), [contracts/mcp-tools.md](./contracts/mcp-tools.md), [contracts/desktop.md](./contracts/desktop.md)

**Tests**: included, because the constitution requires them. Write the tests of a task first and see them fail.

**Organization**: grouped by user story, in the order of plan.md, "Delivery Steps": the rules (stories 3 and 5) come before Warpaints can be put on the shelf (story 4), then different recipes (story 2), then replacements (story 1). All stories are P1. The constitution asks for the agent's access before the app, so the tools for an outcome come in the story of that outcome, before its page. Story 6 then holds only what is left: instructions and the check of all outcomes.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an unfinished task)
- **[Story]**: the user story the task belongs to
- **(owner)**: needs something from the user
- Paths are relative to the repository root. "Screen tests" operate the app without opening a window, on a temporary data folder.
- A task that adds a text to the app adds it to `crates/desktop/texts/en.ftl` and `crates/desktop/texts/ru.ftl`, as in contracts/desktop.md, "Texts".
- Never write to the real data folder. Use `--data-dir` or a copy.

---

## Phase 1: Setup

- [X] T001 Before any other change, add a shelf like the owner's (the 38 matte Game Color paints) and the 73 matte Game Color colours not on it to `crates/core/tests/common/mod.rs`, and save today's recommended recipe and advice for each colour, and those of plans with several areas whose steps share paints, in `crates/core/tests/figures/recommended.json`, written by an ignored test in `crates/core/tests/series.rs` (SC-003)

---

## Phase 2: Foundational

**Purpose**: what a paint knows about itself. Every story needs it.

- [X] T002 Write tests in `crates/core/tests/catalogue.rs` for, then change `crates/core/src/catalogue.rs`, `crates/core/examples/import_catalogue.rs` and `data/catalogue/vallejo.json`: the type `speedpaint` instead of `contrast`, and `airbrush` for every paint of the ranges named in research.md section 6, also metallic and fluorescent ones, 451 in all, without the washes of Mecha Color (data-model.md, "Type of a paint"; FR-019). Follow the name in `crates/core/src/shelf.rs`, `crates/paint-helper/src/mcp.rs`, `crates/paint-helper/src/text.rs`, `crates/desktop/src/words.rs`, both files in `crates/desktop/texts/`, `plugin/skills/plan-miniature/SKILL.md`, `README.md` and `crates/core/src/measure.rs`
- [X] T003 Write tests in `crates/core/tests/shelf_read.rs` and `crates/core/tests/shelf_edit.rs` for, then add to `crates/core/src/shelf.rs`: the saved fields data-model.md `shelf.json` `kinds_off` and data-model.md `shelf.json` `paints[].unavailable`; `in_use` and `unavailable` of a known paint; changing both with the checks for changes by others; a mark without other data goes away with its entry; a shelf file of today reads the same and keeps its paints and measured colours (FR-009, FR-013, FR-017) (needs T002)
- [X] T004 Write tests in `crates/core/tests/series.rs` for, then add to `crates/core/src/shelf.rs`, the series of a known paint: maker and range, none without a range (data-model.md, "Series"; FR-001, FR-003) (needs T003)

**Checkpoint**: the program works as before. Commit after each task.

---

## Phase 3: User Story 3 - Never mix two series (Priority: P1) 🎯 MVP together with story 5

**Goal**: no recipe with two series, from the search, by hand or through the agent (FR-002, FR-004, FR-006, FR-020).

**Independent test**: put paints of three series on the shelf, plan many colours, mix by hand in the app and through the agent, and look for a recipe with two series.

- [X] T005 [US3] Write tests in `crates/core/tests/series.rs` and `crates/core/tests/exhaustive.rs` for, then change the search loop in `crates/core/src/solver.rs` and its callers in `crates/core/src/plan.rs`, `crates/core/src/replan.rs` and `crates/core/src/effects.rs`: a pair or triple of different series is skipped, a paint without a range is only used pure, airbrush and speedpaint never enter a mix also when they are on. Random colours with three series on the shelf; recommended recipes equal to T001 (SC-002, SC-003) (needs T001, T004)
- [X] T006 [US3] Write tests in `crates/core/tests/mix.rs` and `crates/core/tests/project.rs` for, then change `read_ingredients` in `crates/core/src/project.rs` and `crates/core/src/mix.rs`: an error that names both paints with their series, or that says to set a range; nothing saved; a recipe with two series that is already in a project file still opens and stays (spec.md, "Edge Cases") (needs T004)
- [X] T007 [US3] Write tests in `crates/core/tests/advice.rs` for, then change `crates/core/src/advice.rs`: for a matte paint only the series with the most owned matte and satin paints, Game Color for equal numbers and an empty shelf, then by name; no unavailable paint. Compare with T001: advice differs only where it named a paint outside Game Color (research.md section 7; FR-005, FR-006, SC-003) (needs T001, T004)
- [X] T008 [US3] Write tests in `crates/paint-helper/tests/mcp.rs` and `crates/paint-helper/tests/projects.rs` for, then change `crates/paint-helper/src/mcp.rs`, `crates/paint-helper/src/mcp/projects.rs` and `crates/paint-helper/src/text.rs`: the errors of `mix_try` and of `recipes` in `project_update`, with the texts of contracts/mcp-tools.md, "Changed" (needs T006)
- [X] T009 [US3] Write screen tests in `crates/desktop/tests/mixing.rs` for, then change `crates/desktop/src/state/mixing.rs` and `crates/desktop/src/views/mixing.rs`: only paints of the series of the mix can be chosen, the line above them, all again when the last paint is taken out, nothing beside a paint without a range (contracts/desktop.md, "Own mix") (needs T008)

**Checkpoint**: no way to a mix of two series. Commit after each task.

---

## Phase 4: User Story 5 - Kinds of paint I don't use (Priority: P1)

**Goal**: kinds are switched off once and never offered (FR-017 to FR-020).

**Independent test**: switch a kind off and on, and look for its paints in the search, the advice and the recipes.

- [X] T010 [US5] Write tests in `crates/core/tests/search.rs`, `crates/core/tests/advice.rs` and `crates/core/tests/effects.rs` for, then change `crates/core/src/catalogue.rs`, `crates/core/src/shelf.rs`, `crates/core/src/advice.rs`, `crates/core/src/solver.rs`, `crates/core/src/effects.rs` and `crates/core/src/replan/effects.rs` (bare metal) following the table in data-model.md, "In the core, not saved": paints of a kind that is off are not in new recipes, advice and effects; a search leaves them out with their number, or has them when asked; a name, or the last digits of a code, finds owned paints and kinds in use first, a whole code always finds its paint; done steps and chosen recipes stay (FR-018, research.md section 6) (needs T003, T005, T007)
- [X] T011 [US5] Write tests in `crates/paint-helper/tests/mcp.rs` for, then add to `crates/paint-helper/src/mcp.rs` and `crates/paint-helper/src/text.rs`: the tool `shelf_kinds` with its errors, `all_kinds` and `left_out` of `paint_search`, `unavailable` of `shelf_update`, and both in `shelf_list` (contracts/mcp-tools.md) (needs T010)
- [X] T012 [US5] Write screen tests in `crates/desktop/tests/shelf.rs` and `crates/desktop/tests/shelf_edit.rs` for, then change `crates/desktop/src/views/shelf.rs`, `crates/desktop/src/views/choose.rs`, `crates/desktop/src/choosing.rs` and `crates/desktop/src/state.rs`: "Kinds I use" as choices that flow like text, the line with the number left out and its press, also where a paint is chosen elsewhere, an owned paint dimmed with "Not used" (contracts/desktop.md, "Shelf") (needs T011)

**Checkpoint**: nothing offers speedpaints or airbrush paints. Commit after each task.

---

## Phase 5: User Story 4 - Warpaints on the shelf (Priority: P1)

**Goal**: the 216 paints of Warpaints Fanatic are known like every other paint (FR-001, FR-003).

**Independent test**: add a matte paint and a wash, use one in a recipe, correct one colour, measure one with a swatch, and remove them.

- [X] T013 [US4] Change `crates/core/examples/import_catalogue.rs` to write `data/catalogue/army-painter.json` too, from the lists in `data/sources/`, with the table of 54 names and the types of research.md section 8 and the fields of data-model.md `data/catalogue/army-painter.json`. It fails when names and table do not fit. The steps to download the lists stand at its top, as for Vallejo. Name the source and licence of the list in `README.md`, where that of Vallejo stands. `data/catalogue/vallejo.json` stays as after T002 (needs T002)
- [X] T014 [US4] Write tests in `crates/core/tests/catalogue.rs`, `crates/core/tests/search.rs` and `crates/core/tests/shelf_edit.rs` for, then change `crates/core/src/catalogue.rs`: both files are loaded, 216 and 1,414 paints; each of the 216 found by name, by code and by its last digits, also with "P", added and removed (SC-004); a name at both makers; `The Army Painter` written in other cases. For every paint of both makers, show that the search never forms a mix of two series, which holds for any colour, and search 20 colours in full (SC-002) (needs T005, T007, T010, T013)
- [X] T015 [US4] Write tests in `crates/paint-helper/tests/mcp.rs`, `crates/paint-helper/tests/projects.rs` and `crates/core/tests/swatches.rs` for the whole way of a Warpaints paint: `shelf_add`, correct, measure on a swatch, a pure recipe, a metallic or wash on a step, the steps that would change, remove. Change what names only Vallejo in `crates/paint-helper/src/`, `crates/core/src/` and the tool descriptions (needs T011, T014)
- [X] T016 [US4] Write screen tests in `crates/desktop/tests/shelf_edit.rs` and `crates/desktop/tests/correct_paint.rs` for the same way in the app. Maker and range stand at every paint (needs T012, T015)

**Checkpoint**: the program knows 1,630 paints, and series stay apart. Commit after each task.

---

## Phase 6: User Story 2 - Several ways to the same colour (Priority: P1)

**Goal**: up to four recipes from clearly different paints (FR-014 to FR-016).

**Independent test**: plan colours with the owner's shelf, open each, and compare the paints of the recipes.

- [X] T017 [US2] Write tests in `crates/core/tests/solver.rs` and `crates/core/tests/exhaustive.rs` for, then change `choose` in `crates/core/src/solver.rs` and its callers: further recipes as in research.md section 2; each pair has different main paints and shares at most half of the smaller one; a tie of drops goes by catalogue order; recipes of two series beside each other; only one when only one is close. They are picked after the steps of an area share paints, so that they differ from the recipe that is recommended in the end, and the limits for sharing come from the search and not from them. Recommended recipes equal to T001, also in plans. At least 40 % of the 235 colours have two (SC-003, SC-006) (needs T005, T014)
- [X] T018 [US2] Write tests in `crates/paint-helper/tests/mcp.rs`, `crates/paint-helper/tests/projects.rs` and `crates/core/tests/render.rs` for, then change `crates/paint-helper/src/text.rs`, `crates/paint-helper/src/text/projects.rs` and `crates/core/src/render.rs`: `alternatives` of `recipe_find`, `reference_plan` and `project_replan`, all in the image, with a name of the series where two are shown (contracts/mcp-tools.md, "Changed") (needs T017)
- [X] T019 [US2] Write screen tests in `crates/desktop/tests/project_changes.rs` and `crates/desktop/tests/any_colour.rs` for, then change `crates/desktop/src/views/step.rs`, `crates/desktop/src/state/step.rs` and `crates/desktop/src/views/colour.rs`: up to four cards of one size, the closest first, in the same order after another is chosen (contracts/desktop.md, "Recipes of a step") (needs T018)

**Checkpoint**: commit after each task.

---

## Phase 7: User Story 1 - "Can't get it" (Priority: P1)

**Goal**: three ways without the paint, and taking one (FR-007 to FR-010).

**Independent test**: take a plan that needs a paint, press "Can't get it", and follow each of the offered ways.

### Core

- [ ] T020 [US1] Write tests in `crates/core/tests/replacements.rs` for, then add, `crates/core/src/replacements.rs`: the three ways for a set of colours and for a paint alone, by the tables and rules of data-model.md, "Replacement", "Way" and "Rules": own mixes first, the smallest largest difference over all steps, limit `NEAR_LIMIT`, the other maker the other way round for a Warpaints paint, the same type only for metallic, wash, ink, varnish, primer and effect, no colour, an unavailable replacement gives the next one. The difference in words comes from the core. Each of the 38 taken away has at least one way; no kind that is off for the 235 colours (SC-007) (needs T010, T014, T017)
- [ ] T021 [US1] Write tests in `crates/core/tests/project.rs`, `crates/core/tests/replan.rs` and `crates/core/tests/shopping.rs` for, then change `crates/core/src/project.rs`, `crates/core/src/replan.rs`, `crates/core/src/edit.rs` and `crates/core/src/shows.rs`: the saved field data-model.md `project.json` `steps[].suggested_by_user` with its checks, kept when planning again, used up when the paint is on the shelf; taking a paint to buy ends an earlier choice of a recipe, so that the step waits for the paint and uses it once it is owned; an unavailable paint dropped from `suggested` when an own mix is chosen (research.md section 5) (needs T020)
- [ ] T022 [US1] Write tests in `crates/core/tests/replacements.rs`, `crates/core/tests/undo.rs` and `crates/core/tests/edit.rs` for, then add to `crates/core/src/replacements.rs`, `crates/core/src/projects.rs` and `crates/core/src/edit.rs`: which open steps of which projects need a paint, also in effects and as part of a mix; taking a way for all of them; for a paint used as it is, also in the input of the area or effect, so that planning again keeps it; done steps stay; one undo for each project; a project that someone else changed is left out and named (data-model.md, "Rules"; FR-010) (needs T021)

### Agent

- [ ] T023 [US1] Write tests in `crates/core/tests/render.rs`, `crates/paint-helper/tests/mcp.rs` and `crates/paint-helper/tests/projects.rs` for, then add to `crates/core/src/render.rs`, `crates/paint-helper/src/mcp.rs`, `crates/paint-helper/src/mcp/projects.rs`, `crates/paint-helper/src/text.rs` and `crates/paint-helper/src/text/projects.rs`: the tool `paint_replacements` with image, `replace` of `project_update` with its error, `unavailable` in `project_shopping`, replaced paints in `project_undo` (contracts/mcp-tools.md) (needs T011, T022)

### App

- [ ] T024 [US1] Write tests in `crates/desktop/tests/state.rs` and `crates/desktop/tests/work.rs` for, then add, `crates/desktop/src/state/replace.rs` and its work in the background in `crates/desktop/src/work.rs`: open, tiles, taken, undone over several projects with the mark kept, mark taken back, changed by someone else. The mark is saved first (plan.md, "Risks") (needs T022, T023)
- [ ] T025 [US1] Write screen tests in `crates/desktop/tests/shopping.rs` for, then add `crates/desktop/src/views/replace.rs` and change `crates/desktop/src/views/shopping.rs` and `crates/desktop/src/state/shopping.rs`: the switch, tiles of one size with large halves, number of steps and projects, the line with "Undo", nothing close, the list of all projects and of one (contracts/desktop.md, "Can't get it") (needs T024)
- [ ] T026 [US1] Write screen tests in `crates/desktop/tests/project_changes.rs` and `crates/desktop/tests/mix_or_buy.rs` for, then change `crates/desktop/src/views/step.rs`, `crates/desktop/src/views/paint.rs` and `crates/desktop/src/buying.rs`: the same at a paint of a step and on the page of a paint, there not pressable when no step needs it, in place of "Mix or buy?" (needs T019, T025)

**Checkpoint**: the whole request works in both clients. Commit after each task.

---

## Phase 8: User Story 6 - The same through the agent (Priority: P1)

**Goal**: the agent knows the rules, and every outcome is the same in both clients (FR-011, FR-012).

**Independent test**: do stories 1 to 5 through the agent only, then open the app.

- [ ] T027 [US6] Cover every line of contracts/mcp-tools.md, "Parity", in `crates/paint-helper/tests/parity.rs`: set in one client, read and taken back in the other; a mark of the agent shows in the open app within 2 seconds (needs T026)
- [ ] T028 [P] [US6] Change the instructions of the server in `crates/paint-helper/src/mcp.rs`, and `plugin/skills/plan-miniature/SKILL.md`, `plugin/skills/paint-project/SKILL.md` and `plugin/skills/add-paints/SKILL.md`, following contracts/mcp-tools.md, "Instructions of the agent" (needs T023)

**Checkpoint**: commit after each task.

---

## Phase 9: Polish

- [ ] T029 [P] Extend `crates/core/tests/performance.rs`: replacements for 20 open steps within 0.5 s, and recipes with both makers on the shelf (SC-001)
- [ ] T030 [P] Extend `crates/desktop/tests/keyboard.rs` and `crates/desktop/tests/languages.rs`: everything new without the mouse; nothing cut off or left in English at every width
- [ ] T031 [P] Add a marked paint with its tiles, four recipes, and the row of kinds to `crates/desktop/tests/screens.rs`, and look at shopping list, step, paint, shelf and own mix at 480, 700, 1100 and 1440 in both languages
- [ ] T032 [P] Update `README.md`: series, kinds, Warpaints Fanatic, "Can't get it", and what the agent can be asked
- [ ] T033 Run all checks of quickstart.md, "Automatic checks", for `--no-default-features` too, and build with `packaging/mac.sh`
- [ ] T034 Go through quickstart.md, "In the real app" and "Through the agent", with a copy of the data, in both languages, and compare with spec.md, "User Experience"
- [ ] T035 (owner) Try ten Game Color paints you do not own and say whether the offered ways make sense (SC-005) (needs T034)

---

## Dependencies & Execution Order

- **Setup → Foundational → US3 → US5 → US4 → US2 → US1 → US6 → Polish.**
- **Foundational**: T002 → T003 → T004.
- **US3**: T005, T006 and T007 after T004; T006 → T008 → T009.
- **US5**: T010 → T011 → T012.
- **US4**: T013 → T014 → T015 → T016. T013 needs only T002, but the program must not load the new file before US3 and US5 are done, otherwise Warpaints could be mixed with Game Color.
- **US2**: T017 → T018 → T019.
- **US1**: T020 → T021 → T022 → T023 → T024 → T025 → T026.
- **US6**: T027 after everything else; T028 after T023.
- Tasks that name the same file run one after the other, also where they are marked [P].

### Parallel Examples

- **US3**: T005, T006 and T007 beside each other.
- **US5 and US4**: T010 beside T013; T012 beside T014.
- **US2 and US1**: T019 beside T020 to T022.
- **US6**: T028 beside T024 to T026.
- **Polish**: T029 to T032.

## Implementation Strategy

1. **MVP**: Phases 1 to 4. Series are never mixed, and speedpaints and airbrush paints are gone. This is useful without Warpaints.
2. Phases 5 and 6 add Warpaints and several ways. Phase 7 is the request itself and needs both.
3. Each phase ends with a working program in which the agent can do at least what the app can.
4. Commit after each task or group that belongs together, with formatting, lints and tests passing.
