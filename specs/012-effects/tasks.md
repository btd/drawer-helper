# Tasks: Effects

**Input**: Design documents from `specs/012-effects/`

**Prerequisites**: [plan.md](./plan.md), [spec.md](./spec.md), [research.md](./research.md), [data-model.md](./data-model.md), [contracts/mcp-tools.md](./contracts/mcp-tools.md), [contracts/desktop.md](./contracts/desktop.md)

**Tests**: included, because the constitution requires them. Write the tests of a task first and see them fail.

**Organization**: grouped by user story, in the order of plan.md, "Delivery Steps". The constitution asks for the agent's access before the app, so the tools for an outcome come in the story of that outcome, before its page. Story 6 then holds only what is left: instructions and the check of all outcomes.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an unfinished task)
- **[Story]**: the user story the task belongs to
- **(owner)**: needs something from the user
- Paths are relative to the repository root. "Screen tests" operate the app without opening a window, on a temporary data folder.
- A task that adds a text to the app adds it to `crates/desktop/texts/en.ftl` and `crates/desktop/texts/ru.ftl`.
- Test shapes are generated in the tests. Nothing of the owner's models or pictures goes into the repository.
- No conversion and no tests for older project files.

---

## Phase 1: Setup

- [X] T001 Add a shelf like the owner's to `crates/core/tests/common/`: the matte paints, four metallics, two washes and the matt varnish named in research.md sections 4 and 5, without weathering paints; and variants without metallics, with a gloss varnish, and empty

---

## Phase 2: Foundational

**Purpose**: strokes, materials and the fields in the project. Every story needs them.

- [X] T002 [P] Write tests in `crates/core/tests/strokes.rs` for, then add, `crates/core/src/strokes.rs`: strokes and shapes in order, later ones win, with data-model.md `Stroke.points`, `Stroke.radius`, `Stroke.shape` and `Stroke.erase`; their checks; points on a line left out; the cover of each pixel, 0 outside; the rectangle that a stroke changes; an area's outlines as shapes (FR-003, research.md section 3)
- [X] T003 [P] Write tests in `crates/core/tests/effects.rs` for, then add, `crates/core/src/effects.rs`: the five kinds in painting order, the ten materials, what suits with its reason for all 50 pairs, no material, a metallic base with and without a said material, and the glaze at lightness 55, the area on top where two overlap (data-model.md, "Suits"; FR-008 to FR-011, SC-003). All named values of data-model.md stand here
- [X] T004 Let a step belong to an area or an effect: the content of `ProjectStep` shared, `StepAt` and `StepRef` naming either, in `crates/core/src/project.rs`, `crates/core/src/replan.rs`, `crates/core/src/edit.rs`, `crates/core/src/projects.rs` and every use in `crates/paint-helper/src/` and `crates/desktop/src/`. Progress and next step count effects after all areas. No visible change, all present tests pass (research.md section 6)
- [X] T005 Write tests in `crates/core/tests/project.rs` for, then add to `crates/core/src/plan.rs` and `crates/core/src/project.rs`, the saved fields data-model.md `Effect.effect`, `Effect.how_much`, `Effect.places`, `Effect.steps`, `areas[].input.material` and `areas[].leave_out`; errors name file, effect, picture and stroke; labels follow a renamed picture, strokes go with a removed one (FR-002, FR-022) (needs T002, T003, T004)

**Checkpoint**: the program works as before, and the file can hold effects. Commit after each task.

---

## Phase 3: User Story 1 - Brush an effect onto the picture (Priority: P1) 🎯 MVP together with stories 2 and 3

**Goal**: the five effects are drawn, first for the agent, then under the brush (FR-001 to FR-007).

**Independent test**: add each effect to a picture of a 3D model, brush, erase, change how much, remove it.

### Core

- [X] T006 [P] [US1] Write tests in `crates/core/tests/ground.rs` for, then add to `crates/core/src/relief.rs` and `crates/core/src/ground.rs`, what runs down: starts in hollows, fades, stops at jumps in depth and at the border to areas that do not suit, shorter from above, the lower edge of the picture as "down" without a shape (research.md section 1, FR-004)
- [X] T007 [US1] Write tests in `crates/core/tests/weathering.rs` for, then add, `crates/core/src/weathering.rs`: the five effects as fixed patterns from relief and cover, later ones over earlier ones, blood drop by drop, several threads, only a given rectangle. On generated box, grooved plate and ball: SC-004; the same pixels every time and below an earlier stroke after a further one (FR-006); three amounts that differ visibly (SC-005); small and large copies of a picture show the same; bare metal only on metal areas when chips lie on metal and plastic (needs T002, T003, T006)
- [X] T008 [US1] Write tests in `crates/core/tests/weathering.rs` and `crates/core/tests/render.rs` for, then add to `crates/core/src/weathering.rs` and `crates/core/src/render.rs`, the small pictures for choices and amounts, and effects in painted view, overview and black and white, each also clean (FR-005, FR-007) (needs T005, T007)
- [X] T009 [US1] Write tests in `crates/core/tests/effect_changes.rs` for, then add to `crates/core/src/replan/effects.rs`, `crates/core/src/shows.rs` and `crates/core/src/edit.rs`: add, change, remove an effect, places by area, shape and stroke, `on`, `not_on`, `only_on`, strokes that stay when an area below is outlined again or removed, preview, undo, what a change did (contracts/mcp-tools.md, "Effects in `project_replan`"). Until T017 the steps stand with their usual colours and the normal search (needs T005)

### Agent

- [X] T010 [US1] Write tests in `crates/paint-helper/tests/effects.rs` for, then add to `crates/paint-helper/src/mcp/projects.rs` and `crates/paint-helper/src/text/projects.rs`: `effects` and `remove_effects` of `project_replan` with effect, amount and steps in the result and their errors, and `clean` and `effects` of `project_picture` (contracts/mcp-tools.md, "Effects in `project_replan`" and "Pictures") (needs T008, T009)

### App

- [X] T011 [US1] Write tests in `crates/desktop/tests/work.rs` for, then add, `crates/desktop/src/work/effects.rs`: a thread that keeps the painted picture and the maps, so that a new stroke costs only the effects on it, and draws the small pictures; only the newest answer counts. Use it for the pictures of the project in `crates/desktop/src/work.rs` and `crates/desktop/src/keeping.rs` (needs T007, T008)
- [X] T012 [US1] Write tests in `crates/desktop/tests/state.rs` for, then add, `crates/desktop/src/state/effect.rs`: the draft of data-model.md, "State of an effect's page", with brush on, erase, undo of a stroke, how much, "Done" as one change, nothing saved without strokes, changed by someone else (needs T009)
- [X] T013 [US1] Write screen tests in `crates/desktop/tests/effects.rs` for, then add, `crates/desktop/src/views/effect.rs`: heading, line, "How much", bar with "Brush on", "Erase" and "Undo", trace of the brush, which is 64 wide, help text, a draft that stays when the page is left. Add the card without a tick box to `crates/desktop/src/look/colours.rs` and the sheet in `crates/desktop/tests/sheet/mod.rs` (contracts/desktop.md, "Page of an effect"; SC-001) (needs T011, T012)
- [X] T014 [US1] Write screen tests in `crates/desktop/tests/project.rs` for, then add to `crates/desktop/src/views/project.rs`: "Effects" with "Add effect" and its cards, nothing before an area has a colour, "With effects" and "Clean" only with effects, for one picture and the overview (contracts/desktop.md, "Project page"; FR-001, FR-007) (needs T013)

**Checkpoint**: effects can be brushed in the app and set by the agent. Commit after each task.

---

## Phase 4: User Story 2 - Only where it makes sense (Priority: P1)

**Goal**: materials, skipped areas and reasons in both clients (FR-008 to FR-011).

**Independent test**: give areas each material, brush every effect over all, compare with FR-008.

- [X] T015 [US2] Write tests in `crates/paint-helper/tests/effects.rs` for, then add to `crates/paint-helper/src/mcp.rs`, `crates/paint-helper/src/mcp/projects.rs` and `crates/paint-helper/src/text/projects.rs`: `material` of an area in the three tools, `shows_on`, `skipped` with sentence, and the error when nothing suits. A changed material keeps the strokes and hides or shows the effect (FR-010) (needs T010)
- [X] T016 [US2] Write screen tests in `crates/desktop/tests/effects.rs` for, then add to `crates/desktop/src/views/effect.rs` and `crates/desktop/src/state/effect.rs`: "Made of" with the materials as choices in place, metal shown for a metallic base, dimmed areas with reason, "Skipped: …", "Nothing here suits" on a card (contracts/desktop.md; FR-009, FR-010) (needs T013, T015)

**Checkpoint**: commit after each task.

---

## Phase 5: User Story 3 - A recipe for each effect (Priority: P1)

**Goal**: one or two steps with recipe and how, from the owner's shelf (FR-012 to FR-017).

**Independent test**: add all effects with the shelf of T001 and compare with the table in research.md section 4.

- [X] T017 [US3] Write tests in `crates/core/tests/effect_changes.rs` for, then add to `crates/core/src/solver.rs` and `crates/core/src/effects.rs`: the simplest owned recipe within delta E 8, its colour as the planned one with source `usual`, otherwise the rules of areas; the nearest uncoloured metallic as it is, and only on metal; colours of glazes from research.md section 5, kept after the first stroke. With the shelves of T001 (FR-013 to FR-015, SC-006) (needs T001, T009)
- [X] T018 [US3] Write tests in `crates/core/tests/effect_changes.rs` and `crates/paint-helper/tests/effects.rs` for, then change `crates/core/src/replan/effects.rs`, `crates/core/src/project.rs` and `crates/core/src/shows.rs`: `colours` and `paints` of a step, `null` for either, the usual colour saved as `original_colour`, own recipes, done steps and consent to lose them, planning again with the shelf, paints of effects in the shopping list, "hardly differs" (FR-014, FR-015, FR-017) (needs T017)
- [X] T019 [US3] Write tests in `crates/core/tests/effects.rs` and `crates/paint-helper/tests/effects.rs` for, then add to `crates/core/src/effects.rs`, `crates/paint-helper/src/mcp/projects.rs` and `crates/paint-helper/src/text/projects.rs`: `how` of each step with both lines for blood, at most 12 words; `colours`, `paints`, `usual_colour`, notes; steps of effects in `project_open`, `project_update` and `project_shopping` (contracts/mcp-tools.md, "Changed"; FR-016) (needs T015, T018)
- [X] T020 [US3] Write screen tests in `crates/desktop/tests/project.rs`, `crates/desktop/tests/effects.rs`, `crates/desktop/tests/shopping.rs` and `crates/desktop/tests/words.rs` for, then change `crates/desktop/src/views/project.rs`, `crates/desktop/src/views/effect.rs`, `crates/desktop/src/views/shopping.rs`, `crates/desktop/src/state/step.rs` and `crates/desktop/src/words.rs`: steps of effects in painting order with large colour, how and recipe; on the page of an effect, recipes and the colour of a glaze worked out in the background from the draft (also in `crates/desktop/src/work/effects.rs` and `crates/desktop/src/state/effect.rs`); a press on the colour opens the choice of a colour; both languages; "Hardly differs from the colour below." (FR-012, FR-014, FR-016) (needs T014, T016, T019)
- [X] T021 [US3] Go through story 1 to 3 with a copy of the owner's data and their model, and real outlined areas in a light and a dark plain render. Correct values in `crates/core/src/effects.rs` and write what was found into `specs/012-effects/research.md` section 1 (needs T020)
- [ ] T022 (owner) [US3] Look at real pictures of all effects and say whether they look like what one would paint (SC-008). Correct the values in `crates/core/src/effects.rs` (needs T021)

**Checkpoint**: everything about effects works in both clients. The owner gets a build. Commit after each task.

---

## Phase 6: User Story 4 - A highlight only in places (Priority: P2)

**Goal**: each highlight can be taken away in places (FR-018).

**Independent test**: erase edges from half of an area, brush them on again, save, reopen.

- [X] T023 [US4] Write tests in `crates/core/tests/painting.rs` and `crates/core/tests/replan.rs` for, then change `crates/core/src/painting.rs`, `crates/core/src/render.rs` and `crates/core/src/replan.rs`: highlights left out below the strokes of data-model.md `areas[].leave_out` in every picture; recipes, steps and other highlights stay; kept when the highlight is off (needs T005)
- [X] T024 [US4] Write tests in `crates/paint-helper/tests/projects.rs` for, then add `leave_out` to `project_replan` in `crates/paint-helper/src/mcp/projects.rs`, with a note when a highlight shows nowhere (contracts/mcp-tools.md, "Areas") (needs T010, T023)
- [X] T025 [US4] Write screen tests in `crates/desktop/tests/highlighting.rs` for, then change `crates/desktop/src/views/outline.rs`, `crates/desktop/src/state/outline.rs` and `crates/desktop/src/work/highlights.rs`: "Only in places", brush on, erase, back to the outline, undo, "In places", "Shows nowhere" (contracts/desktop.md, "Page of an area") (needs T013, T024)

**Checkpoint**: commit after each task.

---

## Phase 7: User Story 5 - Choose the shadow (Priority: P3)

**Goal**: the shadow is one more small picture (FR-019). The agent can do this already.

**Independent test**: save an area with only a shadow and one with only a highlight, and read both through the agent.

- [X] T026 [US5] Write tests in `crates/core/tests/painting.rs` and `crates/core/tests/render.rs` for, then add the small picture of the shadow to `crates/core/src/painting.rs`, `crates/core/src/highlights.rs` and the image of the choices in `crates/core/src/render.rs` (needs T023)
- [X] T027 [US5] Write screen tests in `crates/desktop/tests/highlighting.rs` for, then change `crates/desktop/src/views/outline.rs`, `crates/desktop/src/state/outline.rs` and `crates/desktop/src/work/highlights.rs`: "Shadow and highlight", the card of the shadow, independent switches, the shadow that comes with the first highlight unless it was switched off (needs T025, T026)

**Checkpoint**: commit after each task.

---

## Phase 8: User Story 6 - The same through the agent (Priority: P2)

**Goal**: the agent knows when and how to use effects, and every outcome is the same in both clients (FR-020, FR-021).

**Independent test**: do stories 1 to 5 through the agent only, then open the project in the app.

- [X] T028 [US6] Cover every line of contracts/mcp-tools.md, "Parity", in `crates/paint-helper/tests/parity.rs`: set in one client, read and taken back in the other, the same pixels from both (needs T020, T027)
- [X] T029 [P] [US6] Change `plugin/skills/plan-miniature/SKILL.md`, `plugin/skills/paint-project/SKILL.md` and the tool descriptions in `crates/paint-helper/src/mcp.rs` and `crates/paint-helper/src/mcp/projects.rs` following contracts/mcp-tools.md, "Instructions of the agent" (needs T019, T024)

**Checkpoint**: both clients can do the same. Commit after each task.

---

## Phase 9: Polish

- [X] T030 [P] Extend `crates/core/tests/performance.rs` and `crates/desktop/tests/performance.rs`: each effect on a whole picture, SC-002 from the end of a stroke to the picture, small pictures within 1 s, a project with 500 strokes
- [X] T031 [P] Extend `crates/desktop/tests/keyboard.rs` and `crates/desktop/tests/languages.rs`: everything but the brush without the mouse; nothing cut off or left in English at every width
- [ ] T032 [P] Add effects to the project that `crates/desktop/tests/screens.rs` shows, and look at project, page of an effect, page of an area and overview at 480, 700, 1100 and 1440 in both languages
- [ ] T033 [P] Update `README.md`: effects, materials, highlights in places, and what the agent can be asked
- [ ] T034 Run all checks of quickstart.md, "Automatic checks", for `--no-default-features` too, and build with `packaging/mac.sh`
- [ ] T035 Go through quickstart.md, "In the real app" and "Through the agent", with a copy of the data, in both languages, and compare with spec.md, "User Experience"

---

## Dependencies & Execution Order

- **Setup → Foundational → US1 → US2 → US3 → US4 → US5 → US6 → Polish.**
- **Foundational**: T002, T003 and T004 → T005.
- **US1**: T006 → T007 → T008 → T010; T009 → T010; T008 → T011 and T009 → T012, both → T013 → T014.
- **US2**: T015 → T016.
- **US3**: T017 → T018 → T019 → T020 → T021 → T022. T017 and T018 need nothing from US2.
- **US4 and US5**: T023 → T024 → T025 → T027; T023 → T026 → T027. They do not wait for the owner in T022.
- **US6**: T028 after everything else; T029 after T019 and T024.
- US5 (P3) comes before US6 (P2), because the check of all outcomes includes the shadow.
- Tasks that name the same file run one after the other, also where they are marked [P].

### Parallel Examples

- **Foundational**: T002 beside T003; T004 beside both.
- **US1**: T006 beside T009.
- **US2 and US3**: T016 beside T017 and T018.
- **US4**: T023 beside T017.
- **Polish**: T030 to T033.

## Implementation Strategy

1. **MVP**: Phases 1 to 5. An effect without a recipe cannot be painted, so stories 1 to 3 belong together.
2. The owner looks at real pictures in T022. Phases 6 to 8 go on meanwhile.
3. Each phase ends with a working program in which the agent can do at least what the app can.
4. Commit after each task or group that belongs together, with formatting, lints and tests passing.
