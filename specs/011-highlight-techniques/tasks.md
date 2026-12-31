# Tasks: Highlight Techniques

**Input**: Design documents from `specs/011-highlight-techniques/`

**Prerequisites**: [plan.md](./plan.md), [spec.md](./spec.md), [research.md](./research.md), [data-model.md](./data-model.md), [contracts/mcp-tools.md](./contracts/mcp-tools.md), [contracts/desktop.md](./contracts/desktop.md)

**Tests**: included, because the constitution requires them. Write the tests of a task first and see them fail.

**Organization**: grouped by user story, in the order of plan.md, "Delivery Steps". Story 2 comes before story 1: both are P1, story 1 shows the steps that story 2 adds, and the constitution asks for the agent's access before the app.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an unfinished task)
- **[Story]**: the user story the task belongs to
- **(owner)**: needs something from the user
- Paths are relative to the repository root. "Screen tests" operate the app without opening a window, on a temporary data folder.
- A task that adds a text to the app adds it to `crates/desktop/texts/en.ftl` and `crates/desktop/texts/ru.ftl`.
- Test shapes are generated in the tests. Nothing of the owner's models or pictures goes into the repository.

---

## Phase 1: Setup

- [X] T001 [P] Add generated shapes to `crates/core/tests/common/shapes.rs`: ball, box, plate, plate with grooves, cylinder, folds, fine roughness on a ball. Each can be drawn as a picture of a model at zoom 1, 2 and 3 and gives its `Shape`, and box and grooved plate know which of their pixels are edges and hollows
- [X] T002 [P] Add `crates/core/tests/details/project-before-highlights.json`: a project as version 1 writes it today, with a textured, a flat (optional steps), a small and a metallic area, one with chosen steps, and one with a done step and an own recipe

---

## Phase 2: Foundational

**Purpose**: the core knows where highlights lie and can draw them. Every story needs it.

- [X] T003 [P] Write tests in `crates/core/tests/relief.rs` for, then add, `crates/core/src/relief.rs` following research.md section 4 and data-model.md, "In the core, not saved": the four maps from a `Shape`, with distances times zoom and in several threads; the same maps from light and dark for one area, without an edge at the border of its outline; a picture without a usable shape takes the second way (FR-017, SC-005 for edges and hollows of the maps) (needs T001)
- [X] T004 Add the steps `DryBrush` and `Edges` to `Step` in `crates/core/src/plan.rs`, with data-model.md `areas[].steps[].step` as definition, and carry them through `Tones`, `StepColours` (data-model.md `areas[].input.colours`), the reading of colours and points in `crates/core/src/point.rs`, `crates/core/src/project.rs` and `crates/core/src/replan.rs`, and every match on a step in `crates/paint-helper/src/` and `crates/desktop/src/` so that all crates build. Tests in `crates/core/tests/project.rs`: the file of T002 opens and is written back unchanged (FR-022, SC-007)
- [X] T005 Move today's painting from `crates/core/src/render.rs` to `crates/core/src/painting.rs` without a change to any picture, then write tests in `crates/core/tests/painting.rs` for, and add, the painter of research.md section 5: order, bands that get smaller towards the light, grain only on raised parts and never in hollows, thin edges, the same pixels every time, an area without highlights drawn as today (FR-016, FR-018, SC-005) (needs T003, T004)

**Checkpoint**: old projects open unchanged, and their highlight is drawn as layers. Commit after each task.

---

## Phase 3: User Story 2 - A recipe step for each highlight (Priority: P1)

**Goal**: up to five steps with colours, recipes and one line on how to do them, first through the agent (FR-005 to FR-010, FR-015).

**Independent test**: plan an area with all three highlights through the agent and compare its steps with spec.md, story 2.

- [X] T006 [US2] Write tests in `crates/core/tests/highlights.rs` for, then add to `crates/core/src/highlights.rs`, the colours of research.md section 7 as named values: each step lighter than all before, also when layers were measured or given; a step that cannot be told apart is left out and named, unless the user gave its colour; white and nearly white bases (FR-007, FR-008)
- [X] T007 [US2] Write tests in `crates/core/tests/plan.rs` for, then change `crates/core/src/plan.rs`: chosen steps as in data-model.md `areas[].input.steps`, `optional` no longer set for new steps, `paint` with `colours` of other steps, highlights of a paint that cannot be mixed from its known colour, and its error without one (research.md section 11); a colour without `steps` adds its step, a colour for a step that is not in `steps` is an error; an area with a highlight has a shadow, except on a base such as black that cannot get darker (FR-006); steps that do not show are kept in data-model.md `areas[].not_visible`. Until T023, an area without chosen steps gets the steps it gets today (needs T006)
- [X] T008 [US2] Write tests in `crates/core/tests/replan.rs` and `crates/core/tests/undo.rs` for, then change `crates/core/src/replan.rs`: an unchanged area keeps its steps and their "optional" marks (research.md section 10), also when other areas were added, `paint` stays when only other colours are given, `null` for `steps`, done steps and own recipes stay, undo brings the highlights back (FR-014, FR-022, FR-023) (needs T007)
- [X] T009 [P] [US2] Write tests in `crates/core/tests/shopping.rs` and `crates/core/tests/performance.rs` for five steps: paints of all are in the list and shared within the area (FR-010), and planning five areas with five steps stays below the present limit (needs T007)
- [X] T010 [US2] Show the highlights in all pictures of a plan in `crates/core/src/render.rs`: painted view, overview with up to five colours for each area, plan, black and white with the highlights in it. Each picture is given the relief of its shape. Tests in `crates/core/tests/render.rs` (FR-015) (needs T005, T007)
- [X] T011 [US2] Write tests in `crates/paint-helper/tests/mcp.rs` and `crates/paint-helper/tests/projects.rs` for, then change `crates/paint-helper/src/mcp.rs`, `crates/paint-helper/src/mcp/projects.rs` and `crates/paint-helper/src/text.rs`: `steps`, `colours`, `how`, texts and errors of contracts/mcp-tools.md, "An area" and "Changed". `highlights` in the result comes in T024 (FR-009 in English, FR-020) (needs T008, T010)
- [X] T012 [US2] Write screen tests in `crates/desktop/tests/project.rs` for, then change `crates/desktop/src/views/project.rs`, `crates/desktop/src/words.rs` and `crates/desktop/src/state/step.rs`: titles and lines of contracts/desktop.md, "Project page", in both languages, at most 12 words each (tested in `crates/desktop/tests/words.rs`); the colour of each step can be changed while the others stay, also on a metallic base; only the steps in `not_visible` are named as missing (FR-008, FR-009) (needs T004, T007)
- [X] T013 [US2] Show up to five colours of an area in `crates/desktop/src/look/colours.rs`, with the base the widest, and on the sheet in `crates/desktop/tests/sheet/mod.rs`

**Checkpoint**: the agent can set any combination, and the app shows its steps. Commit after each task.

---

## Phase 4: User Story 1 - Choose highlights by looking (Priority: P1) 🎯 MVP together with story 2

**Goal**: small pictures to tick, and the large picture follows (FR-001 to FR-004, FR-015, FR-018, FR-019).

**Independent test**: in a picture of a model, switch each highlight on and off, alone and together, and compare the large picture.

- [X] T014 [US1] Write tests in `crates/core/tests/painting.rs` for, then add to `crates/core/src/painting.rs`, the small pictures of research.md section 9: the same square for all, inside the picture, with edges visible on a large plate; small and narrow areas; the three can be told apart in black and white on the shapes of T001 (SC-006)
- [X] T015 [US1] Write tests in `crates/core/tests/highlights.rs` for, then add to `crates/core/src/highlights.rs`, the wanted colours of an area that is not saved: data-model.md `Choices.tones` and `Choices.not_visible`, for a measured, given, mixed, paint and special-paint colour (research.md section 8) (needs T006)
- [X] T016 [US1] Write tests in `crates/core/tests/render.rs` for, then add to `crates/core/src/render.rs`, the image of the choices: three small pictures with name and "in use" or "will not show". "Suggested" follows in T027 (needs T014, T015)
- [X] T017 [US1] Write tests in `crates/paint-helper/tests/mcp.rs` and `crates/paint-helper/tests/projects.rs` for, then add, `show_highlights` in `crates/paint-helper/src/mcp.rs` and `highlights` of `project_picture` in `crates/paint-helper/src/mcp/projects.rs`, with the errors of contracts/mcp-tools.md, "Image of the choices". Before the app gets its small pictures, as the constitution asks (needs T016)
- [X] T018 [US1] Draw the large picture from the relief in `crates/desktop/src/work.rs` and `crates/desktop/src/keeping.rs`: the relief of the last opened picture stays in memory, drawing runs in the background and in several threads, only the newest answer counts, a damaged shape falls back to light and dark. Before saving the wanted colours, after saving those of the recipes. "Plan in black and white" shows the highlights too. Tests in `crates/desktop/tests/work.rs` and `crates/desktop/tests/project_picture.rs` (FR-003, FR-015) (needs T005, T015)
- [X] T019 [US1] Work out the small pictures and `Choices` in the background in `crates/desktop/src/work/highlights.rs`, after each change of outline, colour or highlight; the old ones stay until the new ones are ready. Tests in `crates/desktop/tests/work.rs` (needs T014, T018)
- [X] T020 [P] [US1] Add the tick card of contracts/desktop.md, "New element", to `crates/desktop/src/look/colours.rs`, all its states to the sheet in `crates/desktop/tests/sheet/mod.rs`, and its contrast and name for screen readers to `crates/desktop/tests/foundation.rs`
- [X] T021 [US1] Write screen tests in `crates/desktop/tests/highlighting.rs` for, then replace "Surface" and "Colours" by "Highlight" in `crates/desktop/src/views/outline.rs` and `crates/desktop/src/state/outline.rs`: tick, combine, all off, before outline and colour, not ready, not visible, help text, save and "Undo", all by keyboard. A press sends shadow, base and the ticked highlights, or only the base. Until T025 all three are offered. A saved `surface` of the agent stays. Remove the texts that are no longer used (FR-001 to FR-004, FR-019, SC-001) (needs T019, T020)
- [ ] T022 (owner) [US1] Look at real pictures of the model with all combinations and say whether edges and dry brush look like those on a miniature (SC-008). Correct the values in `crates/core/src/highlights.rs` and `crates/core/src/relief.rs`, and in research.md

**Checkpoint**: highlights can be chosen by looking. The owner gets a build. Commit after each task.

---

## Phase 5: User Story 3 - Only what suits the area (Priority: P2)

**Goal**: suggestions, and what does not suit is out of the way (FR-011 to FR-014).

**Independent test**: a small, a textured, a round and a flat area with edges follow the table of data-model.md.

- [X] T023 [US3] Write tests in `crates/core/tests/highlights.rs` for, then add to `crates/core/src/highlights.rs`, the surface of research.md section 2 at zoom 1, 2 and 3, and data-model.md `Choices.size`, `Choices.surface`, `Choices.suggested`, `Choices.offered` and `Choices.reason` with its table. Use them in `crates/core/src/plan.rs` and `crates/core/src/replan.rs` for areas without chosen steps, with the values of data-model.md `areas[].input.surface`; what the agent said wins; the size follows research.md section 12, with a test in which the smallest area is outlined first (FR-011, FR-012, FR-014, SC-003) (needs T007, T008)
- [X] T024 [US3] Write tests in `crates/paint-helper/tests/mcp.rs` and `crates/paint-helper/tests/projects.rs` for, then add, the new values of `surface` and `highlights` with its line in the result, following contracts/mcp-tools.md, "An area", in `crates/paint-helper/src/mcp.rs`, `crates/paint-helper/src/mcp/projects.rs` and `crates/paint-helper/src/text.rs` (needs T023)
- [X] T025 [US3] Write screen tests in `crates/desktop/tests/highlighting.rs` for, then add to `crates/desktop/src/views/outline.rs` and `crates/desktop/src/state/outline.rs`: "Suggested", the lines for small areas and special paints, "Show the others", "Show highlights"; a highlight that is on is always visible; suggestions follow the outline until the first press (contracts/desktop.md, "Page of an area"; FR-013, FR-014) (needs T021, T023)
- [ ] T026 [US3] Check SC-002 with the owner's model as quickstart.md, "With the owner's model", says, and write the result into research.md section 3. If fewer than 6 of 7 match, correct the values in `crates/core/src/highlights.rs` and run T023's tests again

**Checkpoint**: commit after each task.

---

## Phase 6: User Story 4 - The same through the agent (Priority: P2)

**Goal**: the agent shows the choices and knows what suits (FR-020, FR-021).

**Independent test**: do stories 1 to 3 through the agent only, then open the project in the app.

- [X] T027 [US4] Add "suggested" to the image of the choices in `crates/core/src/render.rs`, with a test in `crates/core/tests/render.rs`, and to its text in `crates/paint-helper/src/text.rs` (needs T023)
- [X] T028 [US4] Cover every line of contracts/mcp-tools.md, "Parity", in `crates/paint-helper/tests/parity.rs`: set in one client, read and taken back in the other, the same picture from both (needs T021, T017)
- [X] T029 [P] [US4] Change `plugin/skills/plan-miniature/SKILL.md`, `plugin/skills/paint-project/SKILL.md` and the tool descriptions in `crates/paint-helper/src/mcp.rs` and `crates/paint-helper/src/mcp/projects.rs` following contracts/mcp-tools.md, "Instructions of the agent" (FR-021) (needs T017)

**Checkpoint**: both clients can do the same. Commit after each task.

---

## Phase 7: Polish

- [X] T030 [P] Extend `crates/core/tests/performance.rs` and `crates/desktop/tests/performance.rs` with SC-004: large picture within 0.5 s and small pictures within 1 s after a press, in a picture of a model at the size the app shows
- [X] T031 [P] Extend `crates/desktop/tests/keyboard.rs` and `crates/desktop/tests/languages.rs`: tick cards without the mouse; nothing cut off or left in English at every width, also in the artificial language
- [X] T032 [P] Add an area with dry brush and edges to the project that `crates/desktop/tests/screens.rs` shows, and look at project, outlining, overview and black and white at 480, 700, 1100 and 1440 in both languages
- [X] T033 [P] Update `README.md`: the rules about textured, small and flat areas, how to choose highlights, and that all computers need the new version to open projects with dry brush or edges
- [ ] T034 Run all checks of quickstart.md, "Automatic checks", for `--no-default-features` too, and build with `packaging/mac.sh`
- [ ] T035 Go through quickstart.md, "In the real app", with a copy of the data, in both languages, with the agent's steps, and compare with spec.md, "User Experience"
- [ ] T036 (owner) Use it for a real miniature, on Windows too, and say whether the suggestions are seldom in the way (SC-008)

---

## Dependencies & Execution Order

- **Setup → Foundational → US2 → US1 → US3 → US4 → Polish.**
- **Foundational**: T001 → T003 → T005; T004 → T005. T002 → T004.
- **US2**: T006 → T007 → T008 → T011; T007 → T009, T010, T012; T010 → T011; T004 → T013.
- **US1**: T014 and T015 → T016 → T017 → T021; T014 and T015 → T018 → T019 → T021; T020 → T021 → T022.
- **US3**: T023 → T024 and T025 → T026. It does not wait for T022, but the owner's corrections there may change values it uses.
- **US4**: T027 → T028 and T029.
- Tasks that name the same file run one after the other, also where they are marked [P]: `highlights.rs`, `painting.rs`, `plan.rs`, `mcp.rs`, `sheet/mod.rs` and the language files.

### Parallel Examples

- **Setup**: T001 and T002.
- **Foundational**: T003 beside T004.
- **US2**: T009, T010 and T012 after T007.
- **US1**: T020 beside T014 to T019.
- **Polish**: T030 to T033.

## Implementation Strategy

1. **MVP**: Phases 1 to 4. Highlights can be chosen by looking and have recipes, in both clients. A new area starts as today until US3.
2. The owner looks at real pictures in T022, before suggestions and instructions build on the values.
3. **US3**, then **US4**. Each ends with a working program.
4. Commit after each task or group that belongs together, with formatting, lints and tests passing.
