# Tasks: When No Paint Comes Close

**Input**: Design documents from `specs/014-no-close-paint/`

**Prerequisites**: [plan.md](./plan.md), [spec.md](./spec.md), [research.md](./research.md), [data-model.md](./data-model.md), [contracts/mcp-tools.md](./contracts/mcp-tools.md), [contracts/desktop.md](./contracts/desktop.md)

**Tests**: included, because the constitution requires them. Write the tests of a task first and see them fail.

**Organization**: grouped by user story, in the order of plan.md, "Delivery Steps". Story 3 comes first, because it changes which colours are not reached. Story 2 comes before story 1, because a paint to buy is compared with the ways from the shelf. The constitution asks for the agent's access before the app, so the tools for an outcome come in the story of that outcome, before its page. Story 5 then holds only what spans them.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an unfinished task)
- **[Story]**: the user story the task belongs to
- **(owner)**: needs something from the user
- Paths are relative to the repository root. "Screen tests" operate the app without opening a window, on a temporary data folder.
- A task that adds a text to the app adds it to `crates/desktop/texts/en.ftl` and `crates/desktop/texts/ru.ftl`, as in contracts/desktop.md, "Texts".
- Never write to the real data folder. Use `--data-dir` or a copy.

---

## Phase 1: Setup

- [X] T001 Before any other change, add to `crates/core/tests/common/mod.rs` a shelf like `PAINTER` with the 18 measured colours of the owner, and 100 colours that it does not reach (wide spread of hue and lightness, listed in a fixed order). Run the saved recommendations of `crates/core/tests/series.rs` (`crates/core/tests/figures/recommended.json`) and note which of them are not reached or are worked-out shadows: only these may change in this feature (SC-002)

---

## Phase 2: Foundational

- [X] T002 Write tests in `crates/core/tests/difference.rs` for, then add to `crates/core/src/colour.rs`, the measure for large differences (data-model.md, "Rules", "Large difference"), with the distances of research.md section 2 for `#130747`, and the order of Dark Green before Night Blue for `#003010` (FR-007)

**Checkpoint**: the program works as before.

---

## Phase 3: User Story 3 - Shadows that paint can reach (Priority: P2)

**Goal**: shadows that are worked out lose vividness as they get darker (FR-008, FR-009).

**Independent test**: work out the shadows of the 110 matte Game Color paints and count those within 5 on the shelf of T001.

- [X] T003 [US3] Write tests in `crates/core/tests/highlights.rs` for, then change `worked_out` in `crates/core/src/highlights.rs`: lightness as today, hue exactly kept, chroma as in data-model.md, "Rules", "Shadow"; a grey base as today; highlights as today. In `crates/core/tests/plan.rs`: at least 90 of 110 within 5 (SC-003), and a shadow that was given stays exactly. Update only the worked-out shadows in `crates/core/tests/figures/recommended.json` and check the difference by hand (needs T001)

**Checkpoint**: commit.

---

## Phase 4: User Story 2 - Choose a compromise by eye (Priority: P1)

**Goal**: up to three own ways that are wrong in different directions, with names (FR-005, FR-006).

**Independent test**: the saved shadow `#130747` gives Royal Purple, Night Blue and Hexed Lichen, with the names of spec.md, story 2.

- [X] T004 [US2] Write tests in `crates/core/tests/compromise.rs` for, then add `crates/core/src/compromise.rs`: the search over all recipes of one series for colours that are not reached, with every limit of data-model.md, "Rules", just inside and just outside; greys without a hue; no owned recipe with the hue; an empty shelf; the 100 colours of T001 give one to three different ways each. Share the walk through recipes with `crates/core/src/solver.rs`, once for all colours of a plan (needs T002)
- [X] T005 [US2] Write tests in `crates/core/tests/compromise.rs` for, then add to `crates/core/src/compromise.rs`, the names of the ways from their colours (data-model.md, "Best in"): one way with two names, the user's own mix without a name, recipes saved before this feature (needs T004)
- [X] T006 [US2] Write tests in `crates/core/tests/advice.rs` and `crates/core/tests/plan.rs` for, then use the compromises in `answer` of `crates/core/src/advice.rs` and `solve` of `crates/core/src/plan.rs` after the search for less vivid versions: the first way is recommended, the others are the alternatives, no sharing of paints through them, colours that are reached unchanged against `crates/core/tests/figures/recommended.json` (SC-002). A way that the user chose keeps the advice `not_reachable` (`choose_saved` in `crates/core/src/project.rs`), and `best_mixes` of `crates/core/src/replacements.rs` gives the first way for such a colour. Existing tests that expect the closest recipe change with it. Check in `crates/core/tests/replan.rs` and `crates/core/tests/edit.rs` that a way the user took stays when the plan is worked out again (needs T005)
- [X] T007 [US2] Write tests in `crates/core/tests/render.rs` and `crates/paint-helper/tests/mcp.rs` for, then add the names to the pictures in `crates/core/src/render.rs`, `best_in` to recipes in `crates/paint-helper/src/mcp.rs` and the names to `crates/paint-helper/src/text.rs`, for all tools named in contracts/mcp-tools.md, "Changed" (needs T006)
- [ ] T008 [US2] Write screen tests in `crates/desktop/tests/project.rs` and `crates/desktop/tests/mix_or_buy.rs` for, then change `crates/desktop/src/views/step.rs`, `crates/desktop/src/views/colour.rs` `crates/desktop/src/views/mixing.rs` and `crates/desktop/src/state/step.rs`; the tests in `crates/desktop/tests/start.rs` and `crates/desktop/tests/mixing.rs` that expect the old text change too: the first line, "From your paints", names and difference on cards of one height, "Closest in brightness" from a lightness of 50, colours that are reached or less vivid as today (contracts/desktop.md, "A colour that is not reached") (needs T007)

**Checkpoint**: nothing is called close that is not. Commit after each task.

---

## Phase 5: User Story 1 - "Nothing I own is close" (Priority: P1) 🎯 MVP together with story 2

**Goal**: the closest paints to buy, pure or for a mix with one owned paint, and taking one (FR-001 to FR-004).

**Independent test**: open the saved shadow: Triumphant Navy and Imperial Blue. Open `#00FF40`: Bile Green with Jade Green.

- [X] T009 [US1] Write tests in `crates/core/tests/compromise.rs` for, then add to `crates/core/src/compromise.rs`, the paints to buy (data-model.md, "Result for a colour" `closer`, and "Rules", "Paint to buy" and "Mix instead of the pure paint"): that of the user's series first, pure for the other maker; not unavailable, discontinued or of a kind that is off, then the next one; none that is less than 1 closer than every way; a paint in `suggested` first, as the one of its series; the examples of research.md sections 4 and 5; Game Color as the other maker for a shelf of Warpaints (needs T006)
- [X] T010 [US1] Write tests in `crates/core/tests/project.rs` for, then add to `crates/core/src/project.rs`: the saved field data-model.md `project.json` `steps[].suggested_mix`, with its checks when it is read; `closer` of a saved step worked out with the shelf of today; a bought paint is used in its mix, with its colour of today; the shopping list names the paint once (FR-003) (needs T009)
- [X] T011 [US1] Write tests in `crates/core/tests/edit.rs`, `crates/core/tests/replan.rs` and `crates/core/tests/undo.rs` for, then add taking a paint to buy to `crates/core/src/edit.rs`, `crates/core/src/project.rs` and `crates/core/src/replan.rs`: pure or with one owned paint of the same series, the errors of contracts/mcp-tools.md `project_update`, kept when the plan is worked out again for the same colour, dropped and planned again when the owned paint of the mix is gone, steps that differ only in the mix are listed as changed, "Can't get it" for it removes the mix too, undo (needs T010)
- [X] T012 [US1] Write tests in `crates/core/tests/render.rs`, `crates/paint-helper/tests/mcp.rs` and `crates/paint-helper/tests/projects.rs` for, then add to `crates/core/src/render.rs`, `crates/paint-helper/src/mcp.rs`, `crates/paint-helper/src/mcp/projects.rs` and `crates/paint-helper/src/text.rs`: `closer` with the rows in the picture, the sentences of contracts/mcp-tools.md for `not_reachable` and `buy`, and the input `buy` of `project_update` (needs T011, T007)
- [ ] T013 [US1] Write screen tests in `crates/desktop/tests/offers.rs`, `crates/desktop/tests/mix_or_buy.rs` and `crates/desktop/tests/shopping.rs` for, then add "To buy" to `crates/desktop/src/views/step.rs`, `crates/desktop/src/views/colour.rs` and `crates/desktop/src/state/step.rs`: cards as high as the others, a mix with "Not owned" only at the paint to buy, "No paint you can buy gets closer.", "On your list", "Undo", "Can't get it", and not pressable outside of projects (contracts/desktop.md) (needs T012, T008)

**Checkpoint**: the request is done. Commit after each task.

---

## Phase 6: User Story 4 - Know which colours are only from the catalogue (Priority: P2)

**Goal**: the mark at a paint, and the few paints that are worth a swatch (FR-010, FR-011).

**Independent test**: a copy of the owner's data names exactly Night Blue, Black and Dead White.

- [ ] T014 [US4] Write tests in `crates/core/tests/projects.rs` for, then add to `crates/core/src/projects.rs`, the paints that are worth a swatch (data-model.md, "Worth a swatch"): only the recipe in use of open steps in projects that are not finished, not for alternatives, measured or rough colours or paints that are not mixed, those in most steps first, tested with an invented project; a project that cannot be read does not hide the others (FR-011)
- [ ] T015 [US4] Write tests in `crates/paint-helper/tests/mcp.rs` for, then add `worth_a_swatch` to `swatch_list` in `crates/paint-helper/src/mcp.rs` and its sentence to `crates/paint-helper/src/text.rs`. Check that every paint in every answer says where its colour is from (FR-010) (needs T014, T012)
- [ ] T016 [US4] Write screen tests in `crates/desktop/tests/shelf.rs` and `crates/desktop/tests/correct_paint.rs` for, then add "Catalogue colour" to `crates/desktop/src/look/colours.rs` and the line to `crates/desktop/src/views/shelf.rs`, both as in contracts/desktop.md: never beside "Rough colour", not in the list of colours to refine, six names and the number of the others, no line without such paints, and the line follows a change by the agent (needs T014)

**Checkpoint**: commit after each task.

---

## Phase 7: User Story 5 - The same through the agent (Priority: P2)

**Independent test**: ask for 100 colours that are not reached in both clients and compare.

- [ ] T017 [US5] Cover every line of contracts/mcp-tools.md, "Parity", in `crates/paint-helper/tests/parity.rs`, with the 100 colours of T001: same ways, names and paints to buy (SC-006); a paint that the agent took shows in the open app within 2 seconds (needs T013, T015, T016)
- [ ] T018 [P] [US5] Change the instructions of the server in `crates/paint-helper/src/mcp.rs`, and `plugin/skills/plan-miniature/SKILL.md`, `plugin/skills/paint-project/SKILL.md` and `plugin/skills/measure-swatches/SKILL.md`, following contracts/mcp-tools.md, "Instructions of the agent" (FR-012) (needs T015)

**Checkpoint**: commit after each task.

---

## Phase 8: Polish

- [ ] T019 [P] Extend `crates/core/tests/performance.rs`: a project with 20 colours that are not reached opens within 0.5 s, and planning them (SC-005)
- [ ] T020 [P] Extend `crates/desktop/tests/keyboard.rs` and `crates/desktop/tests/languages.rs`: everything new without the mouse; nothing cut off or left in English at every width
- [ ] T021 [P] Add a colour that is not reached, with three ways and a mix to buy, and the line of the shelf to `crates/desktop/tests/screens.rs`, and look at step, colour and shelf at 480, 700, 1100 and 1440 in both languages
- [ ] T022 [P] Update `README.md`: what happens when nothing is close, paints to buy for a mix, catalogue colours and swatches, and what the agent can be asked
- [ ] T023 Run all checks of quickstart.md, "Automatic checks", for `--no-default-features` too, and build with `packaging/mac.sh` (needs T017 to T022)
- [ ] T024 Go through quickstart.md, "In the real app" and "Through the agent", with a copy of the data (also the three names of SC-004), in both languages, and compare with spec.md, "User Experience" (needs T023)
- [ ] T025 (owner) Look at five colours that nothing is close to, and say which way you would take (SC-007) (needs T024)

---

## Dependencies & Execution Order

- **Setup → Foundational → US3 → US2 → US1 → US4 → US5 → Polish.**
- **US3**: T003 after T001. Does not need T002.
- **US2**: T004 → T005 → T006 → T007 → T008.
- **US1**: T009 → T010 → T011 → T012 → T013. T009 needs T006 only.
- **US4**: T014 → T015 and T016. T014 needs nothing of the other stories.
- **US5**: T017 after everything else; T018 after T015.
- Tasks that name the same file run one after the other, also where they are marked [P].

### Parallel Examples

- **US3 and Foundational**: T002 beside T003.
- **US2 and US1**: T008 beside T009 to T011.
- **US4**: T014 beside any task of US1; T016 beside T012.
- **Polish**: T019 to T022.

## Implementation Strategy

1. **MVP**: Phases 1 to 5. Story 2 alone is useful already: wrong mixes are no longer shown as answers. Story 1 adds what to buy.
2. Phase 6 can be left out or moved without an effect on the others.
3. Each phase ends with a working program in which the agent can do at least what the app can.
4. Commit after each task or group that belongs together, with formatting, lints and tests passing.
