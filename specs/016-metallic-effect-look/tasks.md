# Tasks: Look of Metallics and Effects

**Input**: Design documents from `specs/016-metallic-effect-look/`

**Prerequisites**: [plan.md](./plan.md), [spec.md](./spec.md), [research.md](./research.md), [data-model.md](./data-model.md), [contracts/mcp-tools.md](./contracts/mcp-tools.md), [contracts/desktop.md](./contracts/desktop.md)

**Tests**: included, because the constitution requires them. Write the tests of a task first and see them fail.

**Organization**: grouped by user story. The constitution asks for the agent's access before the app, so each story has the agent's part first. Story 4 then holds only what spans both.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an unfinished task)
- **[Story]**: the user story the task belongs to
- **(owner)**: needs something from the user
- Paths are relative to the repository root. "Screen tests" operate the app without opening a window, on a temporary data folder.
- A task that adds a text to the app adds it to `crates/desktop/texts/en.ftl` and `crates/desktop/texts/ru.ftl`, as in contracts/desktop.md, "Texts".
- Never write to the real data folder. Use `--data-dir` or a copy.

---

## Phase 1: Setup

- [X] T001 With the release build from before this feature and a copy of the owner's data, save for later comparison, outside of the repository: recipes for 50 colours spread over the colour space, the plan and shopping list of every project, and pictures of chipped paint on a dark and on a light area. Use a script in the scratch folder that runs against any build (SC-006)

---

## Phase 2: Foundational

- [X] T002 Write tests in `crates/core/tests/catalogue.rs` and `crates/core/tests/own_lists.rs` for, then add to `crates/core/src/catalogue.rs`, `CataloguePaint.estimated_colour`, `CataloguePaint.estimated_from` and `CataloguePaint.look` with the rules of data-model.md, "CataloguePaint", and the enum `Look` with its values from data-model.md, "Look", in the new `crates/core/src/look.rs`. An own list can give all three, and `estimated_from` alone is an error that names the file and the paint
- [X] T003 Write tests in `crates/core/tests/shelf_read.rs` and `crates/core/tests/swatches.rs` for, then add to `crates/core/src/catalogue.rs`, `crates/core/src/shelf.rs` and `crates/core/src/swatches.rs`: `ResolvedPaint.estimated_colour`, `ResolvedPaint.estimated_from`, `ResolvedPaint.look` and the new value of `ResolvedPaint.colour_used`, each as in data-model.md, "ResolvedPaint", the order of colours, and the catalogue colour as one function (FR-005, FR-009). Look at every use of `chart_colour` and `ColourUsed::Chart` in `crates/`, and let it decide between chart and catalogue colour: the choice of paints for the swatch sheet in `crates/desktop/src/state/swatch_sheet.rs` treats an estimate as not measured (needs T002)

**Checkpoint**: the program works as before, because no paint has an estimate yet. Commit.

---

## Phase 3: User Story 1 - Metallics have believable colours (Priority: P1) 🎯 MVP

**Goal**: 17 metallics get estimates that are used everywhere and called estimates (FR-001 to FR-008, FR-014).

**Independent test**: open the shelf with a copy of the owner's data. Silver is grey, Glorious Gold yellow-brown, Hammered Copper red-brown, Tinny Tin dark and brownish.

- [X] T004 [US1] Write tests in `crates/core/tests/catalogue.rs` for, then add to `crates/core/examples/import_catalogue.rs`, the table of estimates of research.md section 2, and the types of 77.657 and 77.660. The program stops if a code in the table is missing or has no colour. Run it, and check that `data/catalogue/` differs only in the named lines. The tests: all 17 have an estimate below lightness 80 with its basis, and keep their chart colour (SC-001); no other paint has an estimate; paints without a colour still have none (FR-001 to FR-007) (needs T003)
- [X] T005 [US1] Write tests in `crates/core/tests/effect_changes.rs` and `crates/core/tests/replacements.rs` for, then change `crates/core/src/effects.rs` and `crates/core/src/replan/effects.rs` to the rule of data-model.md, "Bare metal". The tests go through all metallics of both makers: none with copper, tin, gold, bronze or brass in its name counts, and every silver, aluminium and chrome does, except Evil Chrome WP3185, which is brown. With the owner's metallics, Silver 72.052 is proposed (SC-004), without it none of the three others. For Glorious Gold, Vallejo's replacement is a gold, and that of The Army Painter is True Copper (FR-008) (needs T004)
- [X] T006 [US1] Write tests in `crates/core/tests/measure.rs` for, then change `crates/core/src/measure.rs` and `crates/core/src/swatches.rs` as in research.md section 3: comparison with the catalogue colour as `catalogue_delta_e` instead of `chart_delta_e`, no estimates in the drift warning, and no reference whose colour is only estimated (needs T004)
- [X] T007 [US1] Write tests in `crates/paint-helper/tests/mcp.rs` for, then change `crates/paint-helper/src/mcp.rs` and `crates/paint-helper/src/text.rs` as in contracts/mcp-tools.md, "Results" (FR-014) (needs T006)
- [X] T008 [US1] Write screen tests in `crates/desktop/tests/shelf.rs` and `crates/desktop/tests/refine.rs` for, then change `crates/desktop/src/views/paint.rs`, `crates/desktop/src/views/refine.rs`, `crates/desktop/src/look/colours.rs` and `crates/desktop/src/words.rs`: the three states of contracts/desktop.md, "Details of a paint", the mark on cards, and the comparison with an estimate while measuring (FR-014, FR-015) (needs T007)
- [X] T009 [US1] Repeat T001 with the new build and compare. Recipes of matt and satin paints are the same (SC-006). Look at chips on dark and light areas before and after; if they are hard to see, change only how bright a chip is drawn in `crates/core/src/weathering.rs`, not the colour of bare metal (needs T005, T007)

**Checkpoint**: commit after each task. The colours are right, the squares are still flat.

---

## Phase 4: User Story 2 - A metallic looks like metal (Priority: P1)

**Goal**: a sheen on every metallic, in the agent's pictures and in the app (FR-009 to FR-013).

**Independent test**: a gold metallic beside a matt paint of the same colour.

- [X] T010 [US2] Write tests in the new `crates/core/tests/look.rs` for, then add to `crates/core/src/look.rs`, the drawing of `metal` and `flat` as SVG and as pixels, for any width and height, with the rules of data-model.md, "Look": at least half unchanged at 44, 80 and 120 pixels and in a wide field, the dark part and the reflection differ visibly from each other for black, white and every metallic of the catalogue, and the reflection also from the own colour unless that is nearly white, the same input gives the same pixels (FR-010, FR-011) (needs T003)
- [X] T011 [US2] Write tests in `crates/core/tests/catalogue.rs` for, then set the look of metallics with another type in `crates/core/examples/import_catalogue.rs`, as in research.md section 5, and run it: 43 airbrush metallics that the source calls metallic, 7 of Game Air, 13 of Premium Airbrush, 5 of Arte Deco, 8 of Liquid Gold. "Gold Yellow", "Chrome Yellow" and "Cold Grey" stay flat (FR-009) (needs T004)
- [X] T012 [US2] Write tests in `crates/core/tests/render.rs` for, then draw looks on balls in `crates/core/src/render.rs`, below light and shade, for the balls named in contracts/mcp-tools.md, "Pictures". The line below a ball says "estimated" where the catalogue colour is an estimate. Balls of mixes and wanted colours do not change (FR-012). Look at one picture of each kind (needs T010, T006)
- [X] T013 [US2] Write tests in the new `crates/desktop/tests/looks.rs` for, then add `crates/desktop/src/look/paints.rs`: a square and a wide field of a paint, and a pair in which each half has its own look, drawn with the pixels of the core at the scale of the screen and kept by look, colour and size. Flat paints need no picture. At most 100 pictures are kept, and those removed are given back to the window. Edge, crossed-out square and label as in contracts/desktop.md, "Squares" (needs T010)
- [X] T014 [US2] Use them in every place of the left column of contracts/desktop.md, "Squares": `crates/desktop/src/look/colours.rs` (both cards), `crates/desktop/src/views/paint.rs`, `refine.rs`, `step.rs`, `project.rs`, `offers.rs`, `ways.rs`, `replace.rs`, `shopping.rs`, `colour.rs` and `mixing.rs`. Extend `crates/desktop/tests/looks.rs`: each place shows the look of a metallic, and a mix, a wanted colour and an area stay flat (FR-012) (needs T013, T012, T008)

**Checkpoint**: commit after each task. Metallics look like metal in both clients.

---

## Phase 5: User Story 3 - An effect looks like what it is (Priority: P2)

**Goal**: wet, rough and glowing effects.

**Independent test**: show all 25 effects and sort them without reading their names.

- [X] T015 [US3] Write tests in `crates/core/tests/look.rs` for, then add `wet`, `glow` and `rough` to `crates/core/src/look.rs`, with the same rules as in T010 for every effect of the catalogue, and without a colour in neutral grey (needs T010)
- [X] T016 [US3] Write tests in `crates/core/tests/catalogue.rs` for, then set the look of each effect in `crates/core/examples/import_catalogue.rs` from the table of research.md section 5, and run it. The program stops if an effect is in no row. Extend `crates/desktop/tests/looks.rs`: Dark Rust is crossed out on a rough grey square (needs T015, T011, T014)

**Checkpoint**: commit.

---

## Phase 6: User Story 4 - The same through the agent (Priority: P1)

**Independent test**: ask for each of the nine Game Color metallics in both clients, and compare.

- [X] T017 [US4] Cover every line of contracts/mcp-tools.md, "Parity", in `crates/paint-helper/tests/parity.rs`, with colour, origin and look of the nine metallics (SC-005) (needs T016, T012)
- [X] T018 [P] [US4] Change the instructions of the server in `crates/paint-helper/src/mcp.rs` and `plugin/skills/measure-swatches/SKILL.md`, as in contracts/mcp-tools.md, "Instructions of the agent" (needs T007)

**Checkpoint**: commit.

---

## Phase 7: Polish

- [X] T019 [P] Extend `crates/desktop/tests/performance.rs`: scrolling a list of 200 metallics and effects draws each frame within 100 ms, the limit that the search has today (SC-007)
- [X] T020 [P] Extend `crates/desktop/tests/languages.rs`: nothing cut off or left in English at every width
- [X] T021 [P] Add the details of an estimated and of a measured metallic, and a catalogue search for effects, to `crates/desktop/tests/screens.rs`, and look at them at 480, 700, 1100 and 1440 in both languages
- [X] T022 [P] Update `README.md`: the new fields of own catalogue files, and what "estimated" means
- [X] T023 Run formatting, lints and all tests with the ignored ones, for `--no-default-features` too, and build with `packaging/mac.sh` (needs T017 to T022)
- [X] T024 Go through quickstart.md with a copy of the data, in both clients and languages, and compare with spec.md, "User Experience" (needs T023, T009)
- [ ] T025 (owner) Compare Silver, Glorious Gold, Hammered Copper and Tinny Tin on the screen with the pots (SC-002), and pick the metallics out of a mixed list of 20 paints (SC-003). Change the table in `crates/core/examples/import_catalogue.rs` if a colour is wrong (needs T024)

---

## Dependencies & Execution Order

- **Setup → Foundational → US1 → US2 → US3 → US4 → Polish.**
- **US1**: T004 → T005 and T006 → T007 → T008. T009 after T005 and T007.
- **US2**: T010 needs only T003. T011 needs T004. T012 after T010 and T006. T013 after T010, T014 after T013, T012 and T008.
- **US3**: T015 → T016.
- **US4**: T017 after everything before it; T018 after T007.
- Tasks that name the same file run one after the other, also where they are marked [P].

### Parallel Examples

- **US1**: T005 beside T006.
- **US1 and US2**: T010 beside T004 to T008.
- **US2**: T012 beside T013.
- **US2 and US3**: T015 beside T012 to T014.
- **Polish**: T019 to T022.

## Implementation Strategy

1. **MVP**: Phases 1 to 3. The colours are right in both clients, and proposals use them.
2. Phase 4 gives the sheen. The drawing comes first, because both clients need it.
3. Each phase ends with a working program in which the agent can do at least what the app can.
4. Commit after each task or group that belongs together, with formatting, lints and tests passing.
