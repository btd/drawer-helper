# Tasks: Learn from Real Mixes

**Input**: Design documents from `specs/017-learn-from-mixes/`

**Prerequisites**: [plan.md](./plan.md), [spec.md](./spec.md), [research.md](./research.md), [data-model.md](./data-model.md), [contracts/mcp-tools.md](./contracts/mcp-tools.md), [contracts/desktop.md](./contracts/desktop.md)

**Approved by the owner on 2027-01-02**: the file format and the contract of the tools.

**Tests**: included, because the constitution requires them. Write the tests of a task first and see them fail.

**Organization**: grouped by user story. The constitution asks for the agent's access before the app, so each story has the agent's part first. Story 3 then holds only what spans both.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an unfinished task)
- **[Story]**: the user story the task belongs to
- **(owner)**: needs something from the user
- Paths are relative to the repository root. "Screen tests" operate the app without opening a window, on a temporary data folder.
- A task that adds a text to the app adds it to `crates/desktop/texts/en.ftl` and `crates/desktop/texts/ru.ftl`, as in contracts/desktop.md, "Texts".
- Test photos are generated. Never write to the real data folder. Use `--data-dir` or a copy.

---

## Phase 1: Setup

- [X] T001 With the release build from before this feature and a copy of the owner's data, save for later comparison, outside of the repository: recipes for 50 colours, and the plan and shopping list of every project (SC-004). The script and the result of feature 016 in the scratch folder can be used if the build still gives the same

---

## Phase 2: Foundational

**Goal**: mixes can be saved in the file, and every calculation uses them.

- [X] T002 Write tests in `crates/core/tests/swatches.rs` for, then add to `crates/core/src/swatches.rs`, mixes in a photo with the rules of data-model.md, "swatches.json": `Photo.mixes` beside `Photo.readings`, `Mix.paints`, `Mix.drops`, `Mix.area`, `Mix.raw`. Reading and writing, the revision of the photo, errors with their place, and `Removed.mixes` with `place` for removing and putting back. A file without mixes is written with the same bytes as before (FR-001, FR-005)
- [X] T003 Write tests in the new `crates/core/tests/learning.rs` for, then add `crates/core/src/learning.rs` and `crates/core/src/mixer.rs`: data-model.md, "Learned" (`Learned.strength`, `Learned.group`, `Learned.measured`) in its order of work, the search of research.md section 2, the limit of section 4, and the four cases of data-model.md, "Mixer". The mixer gets colour and learned data of a paint. The tests use invented strengths and a photo error of 2.5 with a fixed start of the random numbers: SC-001, SC-002 and SC-003; strengths within their limits; unconnected paints are calculated as before; 2:2 is 1:1; two contradicting mixes; a mix of three; a mix that nothing explains connects nothing; the order of mixes in the file changes nothing (FR-006 to FR-011) (needs T002)
- [X] T004 Write tests in `crates/core/tests/learning.rs` and `crates/core/tests/projects.rs` for, then give the learned data to the mixer everywhere: `ResolvedPaint` in `crates/core/src/catalogue.rs`, `ShelfStore::resolve` in `crates/core/src/shelf.rs`, `Mixable` in `crates/core/src/solver.rs`, and `crates/core/src/advice.rs` and `crates/core/src/compromise.rs`, with a function that says whether a recipe is measured. The tests: a mix changes `recipe_find`, a plan, a replacement, a paint to buy and an own mix; an unconnected recipe stays; a step keeps its recipe and its saved colour and gets the offer as after a changed colour; an open step whose recipe is measured shows the measured colour and is judged by it, in `crates/core/src/project.rs`; a done step stays; a changed colour of a paint changes its strength; the paint can be off the shelf (FR-007, FR-009, FR-010, FR-012). Counts of changed paints, such as `SavedPhoto.also_changed`, still mean colours only (needs T003)
- [X] T005 Repeat T001 and compare: nothing differs without a mix (SC-004). Write a test in `crates/core/tests/learning.rs`: after saving and removing a mix, 20 recipes and a plan are the same as before (SC-005). Extend `crates/core/tests/performance.rs` with 100 paints and 50 mixes within the limits of feature 001 (SC-008) (needs T004)

**Checkpoint**: the program works as before, because no mix can be measured yet. Commit after each task.

---

## Phase 3: User Story 1 - Measure a mix and get better recipes (Priority: P1) 🎯 MVP

**Goal**: measure and save a mix from a photo, in both clients (FR-001 to FR-012, FR-017).

**Independent test**: measure one mix of two paints, and compare the predicted colours of other ratios of the same two with the real ones.

- [X] T006 [US1] Write tests in `crates/core/tests/measure.rs` for, then change `crates/core/src/measure.rs` and `crates/core/src/swatches.rs`: a tile with a mix as in data-model.md, "Tile" (`Tile.mix`, `Tile.expected`, `Tile.delta_e`, `Tile.difference`, `Tile.fit`, paints without a measured colour), with the checks before saving of data-model.md, "swatches.json", "Expected" as in research.md section 5, saving together with paints, and undoing a saved photo with `SavedPhoto.before` as in data-model.md, "Undo of saving". The tests: undo of a new photo, of one that was saved before, and of one that changed since; paints and mixes in one photo; a paint whose only colour is from the same photo; a white paint as reference and in the mix; opening a saved photo again shows the same expected colour; mixes do not count for the hint about the reference; every error of contracts/mcp-tools.md, "Errors", that is not about sheets (FR-002 to FR-005, FR-011) (needs T005)
- [X] T007 [US1] Write tests in `crates/core/tests/render.rs` for, then add to `crates/core/src/render.rs`, expected and measured colour side by side with the drops in the picture of measured colours. Look at it with one mix, and with paints and mixes (needs T006)
- [X] T008 [US1] Write tests in `crates/paint-helper/tests/mcp.rs` and `crates/paint-helper/tests/projects.rs` for, then change `crates/paint-helper/src/mcp.rs`, `crates/paint-helper/src/mcp/projects.rs`, `crates/paint-helper/src/text.rs` and `crates/paint-helper/src/text/projects.rs`: `mix` in `swatch_measure` and `swatch_save` (without the parts for a sheet), `learned` and `before` in the result, and `measured` at recipes in every tool that returns them, with the texts of contracts/mcp-tools.md (FR-003, FR-009, FR-011) (needs T007)
- [X] T009 [US1] Write tests in `crates/desktop/tests/refine.rs` for, then let a place in `crates/desktop/src/state/refine.rs` and `crates/desktop/src/work.rs` belong to a paint or to a mix, and let the page be opened for one mix as it is for one paint. Everything that the page can do with a paint works with a mix: change, remove, save, reopen, load again (needs T006)
- [X] T010 [US1] Write screen tests in `crates/desktop/tests/refine.rs` and `crates/desktop/tests/mixing.rs` for, then add "Measure this mix" to `crates/desktop/src/views/step.rs` and `crates/desktop/src/views/mixing.rs`, and the mix in the list with both colours, words and notes to `crates/desktop/src/views/refine.rs`, as in contracts/desktop.md, "Where a mix is measured from" and "Page for refining". Saving shows its sentence with "Undo" where the user came from, and back leads there too: `crates/desktop/src/state.rs`, `crates/desktop/src/refining.rs` and `crates/desktop/src/work.rs` know only the shelf today. The test counts five presses from the step to the saved mix, with a neutral place of the same kind as before (SC-006), and finds no number for strength or delta E (FR-017). (needs T009)
- [X] T011 [US1] Write screen tests in `crates/desktop/tests/refine.rs` for, then add the choice "A paint" or "A mix" at a pressed place to `crates/desktop/src/views/refine.rs`: the mixes of the projects as tiles, and "Another mix" with the controls of "Mix it yourself". The list comes from the core: data-model.md, "ProjectMix" (`ProjectMix.steps`, `ProjectMix.measured`, distance, `proposed`) in `crates/core/src/projects.rs`, with tests in `crates/core/tests/projects.rs`: each mix once, only with owned paints, done steps and finished projects left out, nearest step, ties, all measured (needs T010)
- [X] T012 [US1] Write screen tests in `crates/desktop/tests/project.rs` and `crates/desktop/tests/offers.rs` for, then add the mark "Measured mix" to `crates/desktop/src/views/ways.rs`, `step.rs`, `project.rs`, `offers.rs` and `colour.rs`, and change the sentence of an offer, as in contracts/desktop.md, "At recipes" and "Changed sentence". Change the same sentence in `crates/paint-helper/src/text/projects.rs` (FR-009, FR-012) (needs T010)

**Checkpoint**: commit after each task. Recipes learn from a mix in both clients.

---

## Phase 4: User Story 2 - Mixes on the printed sheet (Priority: P1)

**Goal**: boxes for mixes, one proposed, measured with one photo (FR-013 to FR-015).

**Independent test**: print a sheet with two paints and two mixes, paint it, and measure it with one photo.

- [X] T013 [US2] Write tests in `crates/core/tests/sheet.rs` for, then change `crates/core/src/sheet/code.rs` as in data-model.md, "SheetCode, version 2": any paints and mixes are the same after writing and reading, a page without mixes has the same text as before, version 1 is read, damaged codes are refused (needs T005)
- [X] T014 [US2] Write tests in `crates/core/tests/sheet.rs` for, then change `crates/core/src/sheet.rs` and `crates/core/src/sheet/page.rs`: `SwatchSheet.paints` and `SwatchSheet.mixes` with the rules of data-model.md, "SwatchSheet", the boxes with their text as in research.md section 10, the three cases of contracts/mcp-tools.md, `swatch_sheet`, with the proposed mix and the added paints, and the longer text at the top only with mixes. Look at a page with mixes of two and three paints and with the longest names: everything inside of its place and readable on paper (FR-013 to FR-015) (needs T013, T011)
- [X] T015 [US2] Write tests in `crates/core/tests/sheet.rs` for, then change `crates/core/src/sheet/find.rs`, `crates/core/src/sheet/found.rs` and `crates/core/src/measure.rs`: boxes of mixes are found, measured, empty or asked about, and can be left out or named as painted. The tests use generated photos as those of feature 015: paints and mixes, a mix with a paint that this computer does not know, and a page with 32 mixes of three paints at 12 megapixels. If that page is not read, allow fewer boxes on a page with mixes, and write it into data-model.md (FR-015) (needs T014, T006)
- [X] T016 [US2] Write tests in `crates/paint-helper/tests/mcp.rs` for, then change `crates/paint-helper/src/mcp.rs` and `crates/paint-helper/src/text.rs`: `mixes`, `added` and `not_measured` in `swatch_sheet`, mixes in `leave_out`, `painted`, `sheet` and `input`, and `project_mixes` in `swatch_list`, with the errors for a sheet (needs T015, T008)
- [X] T017 [US2] Write screen tests in `crates/desktop/tests/swatch_sheet.rs` for, then change `crates/desktop/src/state/swatch_sheet.rs`, `crates/desktop/src/work/sheet.rs` and `crates/desktop/src/views/swatch_sheet.rs` as in contracts/desktop.md, "Page for the sheet": the third group, one chosen already, its paints with the reason, taking them out, all measured, no mixes. Tiles of one size (needs T014, T011)
- [X] T018 [US2] Write screen tests in `crates/desktop/tests/refine.rs` for, then show mixes of a sheet in `crates/desktop/src/state/refine.rs` and `crates/desktop/src/views/refine.rs`: measured without a press, "Is this painted?" and "Not painted" with their drops, a left-out box comes back with a press. A page opened for one mix takes only its box (needs T015, T011)

**Checkpoint**: commit after each task. One photo of a sheet teaches colours and strengths.

---

## Phase 5: User Story 3 - The same through the agent (Priority: P1)

**Goal**: both clients do the same, and the agent knows when to measure (SC-007).

**Independent test**: measure and save the same mixes in the app and through the agent, and compare the recipes for 20 colours afterwards.

- [ ] T019 [P] [US3] Change the instructions of the server in `crates/paint-helper/src/mcp.rs` and `plugin/skills/measure-swatches/SKILL.md`, as in contracts/mcp-tools.md, "Instructions of the agent" (needs T016)
- [ ] T020 [US3] Cover in `crates/paint-helper/tests/parity.rs` every line of contracts/mcp-tools.md, "Parity", that exists by now: measure, save, undo, the mixes of the projects, both sheets, its photo, and recipes for 20 colours (SC-007) (needs T016, T017, T018, T012)

**Checkpoint**: commit.

---

## Phase 6: User Story 4 - See and take back what was learned (Priority: P2)

**Goal**: everything learned can be seen, corrected and removed (FR-010, FR-016).

**Independent test**: save a mix with wrong drops, find it, correct it, remove it, and compare the recipes with those from before.

- [ ] T021 [US4] Write tests in `crates/core/tests/learning.rs` and `crates/core/tests/swatches.rs` for, then add to `crates/core/src/swatches.rs` and `crates/core/src/learning.rs`: the list of mixes with data-model.md, "MixReading" (`MixReading.ingredients`, `colour`, `expected`, `used`, `fit` with its three values), the word for the strength as in research.md section 6, and removing only one mix of a photo (needs T005)
- [ ] T022 [US4] Write tests in `crates/paint-helper/tests/mcp.rs` for, then change `crates/paint-helper/src/mcp.rs` and `crates/paint-helper/src/text.rs`: `strength` with its word and `mixes` in `swatch_list`, with the mixes of a photo in `input`, and `mix` in `swatch_remove` and `swatch_restore` (FR-016) (needs T021, T016)
- [ ] T023 [US4] Write screen tests in `crates/desktop/tests/correct_paint.rs` and `crates/desktop/tests/refine_again.rs` for, then add "In mixes" to `crates/desktop/src/views/paint.rs`, as in contracts/desktop.md, "Page of a paint": the three sentences, both colours, a mix that does not fit, removing with "Undo", and opening the photo to correct the drops. Nothing is shown for a paint without a mix (FR-016, FR-017) (needs T021, T018)
- [ ] T024 [US4] Add the last lines of "Parity" to `crates/paint-helper/tests/parity.rs`: what was learned, correct, remove, undo (needs T022, T023, T020)

**Checkpoint**: commit after each task.

---

## Phase 7: Polish

- [ ] T025 [P] Extend `crates/desktop/tests/languages.rs`: nothing cut off or left in English at every width, with a mix of three paints with long names
- [ ] T026 [P] Add measuring a mix, a photo of a sheet with mixes, the page for the sheet and "In mixes" to `crates/desktop/tests/screens.rs`, and look at them at 480, 700, 1100 and 1440 in both languages
- [ ] T027 [P] Update `README.md`: measuring mixes, and the new list in `swatches.json`
- [ ] T028 Run formatting, lints and all tests with the ignored ones except the one that records recommendations anew in `crates/core/tests/series.rs`, for `--no-default-features` too, and build with `packaging/mac.sh` (needs T019 to T027)
- [ ] T029 Go through quickstart.md with a copy of the data, in both clients and languages, compare with spec.md, "User Experience", and repeat the comparison of T005 (needs T028)
- [ ] T030 (owner) Measure two mixes of the same two paints, one after the other (SC-009). If the second is not closer, look at the two values of research.md section 2 and at other ratios before changing anything (needs T029)

---

## Dependencies & Execution Order

- **Setup → Foundational → US1 → US2 → US3 → US4 → Polish.**
- **Foundational**: T001 → T002 → T003 → T004 → T005.
- **US1**: T006 → T007 → T008, and T006 → T009 → T010 → T011 and T012.
- **US2**: T013 → T014 → T015 → T016 and T018. T017 after T014. T014 needs the list of T011.
- **US3**: T020 after both clients of US1 and US2.
- **US4**: T021 needs only T005. T022 and T023 after it, then T024.
- Tasks that name the same file run one after the other, also where they are marked [P].

### Parallel Examples

- **US1 and US2**: T013 beside T006 to T012.
- **US1**: T008 beside T009.
- **US2**: T016 beside T017.
- **US4**: T021 beside US1 and US2, T022 beside T023.
- **Polish**: T025 to T027, apart from files that they share.

## Implementation Strategy

1. **MVP**: Phases 1 to 3. One mix can be measured in both clients, and recipes learn from it. Nothing depends on a printed sheet.
2. Until phase 6, a wrong mix is corrected by opening its photo again.
3. Each phase ends with a working program in which the agent can do at least what the app can.
4. Commit after each task or group that belongs together, with formatting, lints and tests passing.
