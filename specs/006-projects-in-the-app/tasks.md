# Tasks: Plan and Change Projects in the App

**Input**: Design documents from `specs/006-projects-in-the-app/`

**Prerequisites**: [plan.md](./plan.md), [spec.md](./spec.md), [research.md](./research.md), [data-model.md](./data-model.md),
[contracts/mcp-tools.md](./contracts/mcp-tools.md), [contracts/desktop.md](./contracts/desktop.md), [ux-sketch.html](./ux-sketch.html)

**Tests**: included, because the constitution requires tests for every MCP tool outcome and for GUI logic. Write the tests of a story before its
implementation and see them fail first. Add empty functions or types where needed, so that they fail on a result and not on a compile error.

**Organization**: grouped by user story, in the priority order of the spec. As agreed in plan.md, Phase 2 gives the agent everything new before any screen is built
(constitution, principle VII).

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an unfinished task)
- **[Story]**: the user story the task belongs to
- **(owner)**: needs something from the user
- Paths are relative to the repository root. Field rules are cited as `data-model.md` and the field.
- "Screen tests" operate the app without opening a window, on a temporary data folder. They never use the real shelf.
- A task that adds a text to the app adds it to `crates/desktop/texts/en.ftl` and `crates/desktop/texts/ru.ftl` (FR-038).
- "Parity test" means a test as described in contracts/mcp-tools.md, "Parity": once through the app's functions, once through the tool, then the saved files are compared.

---

## Phase 1: Setup

- [X] T001 Record what today's program returns for the shelf, all recipes of the measured colours and all projects of the real data folder, reading only, in the scratch folder, for T067 (`~/paint-helper`)
- [X] T002 [P] Move the figure renders with known edges and the simulated user from `specs/006-projects-in-the-app/prototype/outline.rs` into test helpers in `crates/core/tests/figures/mod.rs`

---

## Phase 2: Foundational

**Purpose**: the agent gets everything new (plan.md, delivery step 1), and the app can save changes. T010 to T013 block only US3 and US4.

### Projects without areas (FR-003)

- [X] T003 [P] Write tests in `crates/core/tests/projects.rs` and `crates/paint-helper/tests/projects.rs`: `project_save` without areas or with an empty list, and its error without a picture; opening and listing such a project with "no areas yet" and its pictures instead of the plan picture; adding the first area; removing all areas; shopping list and `reference_plan` as before
- [X] T004 Allow projects without areas in `crates/core/src/project.rs`, `crates/core/src/projects.rs`, `crates/core/src/plan.rs` and `crates/core/src/replan.rs`, following `data-model.md`, `Project.areas`, and show them in `crates/paint-helper/src/mcp/projects.rs` and `crates/paint-helper/src/text/projects.rs`. A plan that is not saved still needs an area

### Changes of a project in the core

- [X] T005 Move the changes of `project_update` from `crates/paint-helper/src/mcp/projects.rs` into `ProjectEdit` in `crates/core/src/edit.rs`, following `data-model.md`, "ProjectEdit", with what was done returned as values and the agent's texts made from them. All existing tests of `project_update` pass unchanged. Add tests in `crates/core/tests/edit.rs`
- [X] T006 Write tests for, then add, `rename_areas` to `project_replan` in `crates/core/src/replan.rs` and `crates/paint-helper/src/mcp/projects.rs`: recipes, notes and progress stay; an unknown name, a name used twice, and two areas that swap names. Tests in `crates/paint-helper/tests/projects.rs`

### Taking back the last change (FR-035)

- [X] T007 [P] Write tests in `crates/core/tests/undo.rs`: each kind of change taken back gives the same bytes as before (SC-009); twice restores the change; an old revision; `undo.json` that belongs to another revision, is damaged or missing; pictures of the former content kept until the next change; the former name used by another project; a stop between writing the two files; deleting removes everything
- [X] T008 Implement the last change in `crates/core/src/projects.rs`, following `data-model.md`, `undo.json`, `version`, `after` and `project`, and research.md section 5
- [X] T009 Write tests in `crates/paint-helper/tests/projects.rs` for, then add, the tool `project_undo` in `crates/paint-helper/src/mcp/projects.rs` and `crates/paint-helper/src/text/projects.rs`, with all errors in contracts/mcp-tools.md. The texts of `project_save` with `replace`, `project_replan` and `project_update` end with how to take the change back, and the description of `project_delete` says that it cannot be

### Colour of a mix (FR-026)

- [X] T010 [P] Write tests in `crates/core/tests/mix.rs` and `crates/paint-helper/tests/mcp.rs`: 2:2 stays 2:2 and one more drop gives 3:2; the same colour as `recipe_find` for the same mix; each kind of `wanted`; no `one_more` at 6 drops; more than 6 drops or 3 paints, the same paint twice, and paints that are not owned, not mixable or without colour; nothing saved
- [X] T011 Implement `try_mix` in `crates/core/src/mix.rs`, following `data-model.md`, `Mix.ingredients`, `Mix.predicted`, `Mix.wanted`, `Mix.delta_e`, `Mix.difference`, `Mix.verdict` and `Mix.one_more`, its picture in `crates/core/src/render.rs`, and the tool `mix_try` in `crates/paint-helper/src/mcp.rs` and `crates/paint-helper/src/text.rs`

### Keeping recipes after the shelf changed (FR-029)

- [X] T012 Write tests in `crates/core/tests/replan.rs` and `crates/paint-helper/tests/projects.rs`: `keep` saves only the declined offers; the same offer comes back with `declined`, another one without; an offer without recipe; `declined` goes away with another recipe or a new plan; `keep` without `use_shelf` or with other changes is an error; done steps are never touched
- [X] T013 Implement keeping in `crates/core/src/project.rs` and `crates/core/src/replan.rs`, following `data-model.md`, `ProjectStep.declined`, `declined.ingredients`, `declined.suggested` and "Offer", and add `keep` and `declined` in `crates/paint-helper/src/mcp/projects.rs` and `crates/paint-helper/src/text/projects.rs`

### Colour by picture and point (FR-014, FR-027)

- [X] T073 Write tests in `crates/core/tests/plan.rs`, `crates/paint-helper/tests/projects.rs` and `crates/paint-helper/tests/mcp.rs`: a point gives the colour that `area_around` reads; a picture of the project and one of the same call; shadow and highlight follow a base; only the colour is saved; `recipe_find` with a point; the marked place in the image; all errors in contracts/mcp-tools.md, "Colour by picture and point"
- [X] T074 Implement it in `crates/core/src/photo.rs` and `crates/core/src/plan.rs`, following `data-model.md`, "Colour by picture and point", with the marked place in `crates/core/src/render.rs`, and add the input in `crates/paint-helper/src/mcp.rs`, `crates/paint-helper/src/mcp/projects.rs`, `crates/paint-helper/src/text.rs` and `crates/paint-helper/src/text/projects.rs`

### App: saving changes

- [X] T014 [P] Write tests in `crates/desktop/src/work.rs`: a change is applied to the newest state on disk; it is refused only if the area or step it touches has changed since it was opened; a failed save changes nothing; results in order
- [X] T015 Add requests for changing a project and taking a change back to `crates/desktop/src/work.rs`, following research.md section 9 (FR-037)
- [X] T016 Add the new places, the line with "Undo" and Ctrl+Z or Cmd+Z in `crates/desktop/src/state.rs`, `crates/desktop/src/lib.rs` and `crates/desktop/src/look.rs`, following `data-model.md`, "State of the app", "Place", "Undo" and "Entered but not saved". "Undo" shows only for the app's own last change and goes away with another revision. Tests in `crates/desktop/src/state.rs`

**Checkpoint**: the agent can start a project without areas, rename areas, try mixes, keep recipes, take changes back and give a colour by picture and point. The app looks as before.

---

## Phase 3: User Story 1 - Start a project from a picture (Priority: P1) 🎯 MVP

**Goal**: without an agent, from a picture to the recipes of its parts.

**Independent Test**: start a project from a picture in the app, add three areas, and read their recipes. Then open and continue the project with an agent.

### Tests for User Story 1

- [X] T017 [P] [US1] Write tests in `crates/core/tests/outline.rs` with the figures of T002: outline after 1, 3 and 5 strokes; a marked place stays as marked after later marks (FR-006); "Take away"; undo of each mark; several pieces; a hole; small islands dropped; saved outlines as the start; a shape added and taken away; a mark at the edge and outside the picture. Marked to run only when asked, in release: SC-003 (near for at least 85 % of the steps, none missing) and SC-004 (each stroke within 0.1 seconds)
- [X] T018 [P] [US1] Write tests in `crates/desktop/src/state/outline.rs` and `crates/desktop/src/state/create.rs`, without GPUI: tools, name missing, too long or used, nothing outlined, the unfinished area kept when the user leaves and returns, marks made while an outline is worked out, late results dropped, colour from a picture or a paint
- [X] T019 [P] [US1] Write screen tests in `crates/desktop/tests/start.rs`: from "New project" to recipes with the brush, with single clicks only, and with the keyboard only (FR-007, SC-011); "Draw"; the second area in another picture; a project with only a grey render, where each area gets its colour from a paint before its recipes are shown; a picture added while choosing a colour, with the outline kept; a colour that no recipe comes close to, with the paint that would help labelled "not owned"; a used name; a damaged, too large or unknown picture; the same picture twice; an empty shelf; the agent changing the project meanwhile; saving that fails
- [X] T020 [P] [US1] Write parity tests in `crates/paint-helper/tests/parity.rs` for creating a project, adding an area, and a colour from another picture or a paint, with the colour read at the same point on both sides, and one project that is started in the app and continued through the tools (FR-004, SC-006)

### Implementation for User Story 1

- [X] T021 [US1] Implement `Canvas`, `Mark` and `Selection` in `crates/core/src/outline.rs`, following `data-model.md`, "Outlining", `Canvas`, `Mark` and `Selection`, and research.md section 1, with `CANVAS`, `REACH`, `TAKE_AWAY` and `STROKE_COLOURS` as named values
- [X] T022 [US1] Turn the chosen pixels into outlines in `crates/core/src/outline.rs`, following `data-model.md`, "Outlining", `Outline`, and research.md section 2, and skip edges that also run backwards in `crates/core/src/render.rs`
- [X] T023 [US1] Add the thread for outlines and the requests for creating a project and adding an area to `crates/desktop/src/work.rs`
- [X] T024 [US1] Implement the picture that can be enlarged 1, 2 and 4 times and moved, with strokes, outline and keyboard cross, in `crates/desktop/src/drawing.rs`, following contracts/desktop.md, "Outlining" (FR-010). Build clicks and the cross first, then the brush. Use it in `crates/desktop/src/views/refine.rs` in place of the cross there
- [X] T025 [US1] Implement "New project" in `crates/desktop/src/state/create.rs` and `crates/desktop/src/views/create.rs`, reached from `crates/desktop/src/views/projects.rs`, also as the main action of an empty list (FR-001, FR-002)
- [X] T026 [US1] Implement outlining a new area in `crates/desktop/src/state/outline.rs` and `crates/desktop/src/views/outline.rs`, following `data-model.md`, "State of the app", "Outlining", and the spec, "What the user sees while outlining", without "Black and white", which follows in T053 (FR-005 to FR-009, FR-011 to FR-013)
- [X] T027 [US1] Let the user give an area its colour by pointing at another picture or choosing a paint, in `crates/desktop/src/views/outline.rs`, with a paint chooser in `crates/desktop/src/views/choose.rs` that later stories use too, following research.md section 3 (FR-014). It can be given before "Show recipes", because grey renders and renders of the printed parts do not show the real colours. "Add picture" is there too, following contracts/desktop.md, "Ways", with its request in `crates/desktop/src/work.rs`. A paint given as the base also leads to shadow and highlight. A paint that cannot be mixed becomes the area's only step
- [X] T028 [US1] Show "Add area" and a project without areas in `crates/desktop/src/views/project.rs` and `crates/desktop/src/views/projects.rs`, with recipes appearing in their place when they are ready, steps that are missing with the reason, a wanted colour that no recipe comes close to beside the best mix with the helpful paint labelled "not owned", and an outline with several colours named

**Checkpoint**: MVP. The user plans a miniature without an agent.

---

## Phase 4: User Story 2 - Correct the plan and mark what is done (Priority: P2)

**Goal**: areas can be changed, removed and put in order; steps are marked at the desk.

**Independent Test**: change outline, name and colours of an area, remove another, take that back, mark two steps as done, and compare with what the agent reads.

### Tests for User Story 2

- [X] T029 [P] [US2] Write screen tests in `crates/desktop/tests/correct.rs`: each change of an area; other areas and done steps keep their recipes, and the app says so (FR-016); the question before done steps are lost; removing, also the last area, and "Undo"; marking a step and a whole area, and taking it back; notes; order; both sides changing the same area, with the entered data kept; everything with the keyboard
- [X] T030 [P] [US2] Write parity tests in `crates/paint-helper/tests/parity.rs` for changing, renaming, removing and ordering areas, marking, notes and undo

### Implementation for User Story 2

- [X] T031 [US2] Add requests for changing, removing and ordering areas to `crates/desktop/src/work.rs`
- [X] T032 [US2] Implement "Edit area" with outline, picture, name, surface, number of colours and "Remove area" in `crates/desktop/src/state/outline.rs` and `crates/desktop/src/views/outline.rs`, following contracts/desktop.md, "Questions before something is lost" (FR-015)
- [X] T033 [US2] Add "Mark as done" for a step and an area, and the note of an area, to `crates/desktop/src/views/project.rs` (FR-017, FR-018)
- [X] T034 [US2] Add the order of areas with "Earlier" and "Later", and the note of the project, to `crates/desktop/src/views/settings.rs`, reached with "Edit" from `crates/desktop/src/views/project.rs` (FR-015, FR-018)

**Checkpoint**: a plan can be corrected and followed in the app.

---

## Phase 5: User Story 3 - Choose another recipe or mix it yourself (Priority: P3)

**Goal**: the user's eye decides about each recipe.

**Independent Test**: for one step each, choose an alternative, point at another colour, and build a mix of three paints. Compare the colours with those of `mix_try`.

### Tests for User Story 3

- [ ] T035 [P] [US3] Write tests in `crates/desktop/src/state/mixing.rs` and `crates/desktop/src/state/step.rs`, without GPUI: plus, minus, adding and removing a paint; both limits named; the last drop stays; "Start again"; a paint that is no longer owned; the start of a mix
- [ ] T036 [P] [US3] Write screen tests in `crates/desktop/tests/mixing.rs`: ready recipes with the one in use marked; choosing one, with the former still available; another colour from a picture, also one added there, or a paint; a colour that no recipe comes close to, as in T019; mixing and "Use this mix", also for a done step; leaving without saving; everything with the keyboard; sizes from contracts/desktop.md
- [ ] T037 [P] [US3] Write parity tests in `crates/paint-helper/tests/parity.rs` for choosing a recipe, an own mix, a new colour of a step, and the colours of a mix and of one more drop

### Implementation for User Story 3

- [ ] T038 [US3] Add requests for recipes of a step and for its new colour or recipe to `crates/desktop/src/work.rs`. An own mix is saved in lowest terms, and the former recipe stays (FR-024)
- [ ] T039 [US3] Implement the step in `crates/desktop/src/state/step.rs` and `crates/desktop/src/views/step.rs`, with `crates/desktop/src/views/choose.rs` (FR-019, FR-020), and a colour that no recipe comes close to shown as in T028
- [ ] T040 [US3] Implement mixing in `crates/desktop/src/state/mixing.rs` and `crates/desktop/src/views/mixing.rs`, following `data-model.md`, "State of the app", "Mixing", with `try_mix` called directly (FR-021 to FR-023, FR-025)

**Checkpoint**: every recipe can be replaced, with the result visible first.

---

## Phase 6: User Story 4 - Keep plan and shelf together (Priority: P4)

**Goal**: new paints improve open steps only if the user wants it, and the user sees what to buy.

**Independent Test**: add a paint that improves a step, update the plan in the app, and compare the shopping list with the agent's.

### Tests for User Story 4

- [ ] T041 [P] [US4] Write screen tests in `crates/desktop/tests/offers.rs`: before and after for each step; "Update these steps"; "Keep as they are" still valid after a restart, until another offer appears; done steps; all steps done; a late result for an older state dropped; marking a step while the comparison runs
- [ ] T042 [P] [US4] Write screen tests in `crates/desktop/tests/shopping.rs`: needed and optional paints with project and area, "Only" one project, the copied text in both languages, nothing to buy
- [ ] T043 [P] [US4] Write parity tests in `crates/paint-helper/tests/parity.rs` for the offers, taking and keeping them, and the shopping list

### Implementation for User Story 4

- [ ] T044 [US4] Add the thread that compares a project with today's shelf, and the requests for updating, keeping and the shopping list, to `crates/desktop/src/work.rs`, following research.md section 7
- [ ] T045 [US4] Show the offers in `crates/desktop/src/state.rs` and `crates/desktop/src/views/project.rs`, following `data-model.md`, "State of the app", "Offers" (FR-028, FR-029)
- [ ] T046 [US4] Implement the shopping list in `crates/desktop/src/state/shopping.rs` and `crates/desktop/src/views/shopping.rs`, reached from the list and from a project, following contracts/desktop.md, "Copied shopping list" (FR-030)

**Checkpoint**: shelf, plans and shopping list agree.

---

## Phase 7: User Story 5 - Look after projects and pictures (Priority: P5)

**Goal**: projects and their pictures can be kept in order over months.

**Independent Test**: add, rename and remove a picture, rename, finish, reopen and delete the project, and compare with the agent's list after each.

### Tests for User Story 5

- [ ] T047 [P] [US5] Write screen tests in `crates/desktop/tests/settings.rs`: name, finished and reopened; adding a picture, its name and kind; the same picture twice; removing refused with the areas named (FR-033); the one question before deleting, with done steps and pictures (FR-036); "Undo" after each change except deleting; the project deleted by the agent while it is open
- [ ] T048 [P] [US5] Write tests in `crates/core/tests/render.rs` for the grey copies: L* of the picture, L* of the planned base in each area with the later one on top, and an area without a base
- [ ] T049 [P] [US5] Write parity tests in `crates/paint-helper/tests/parity.rs` for name, finished, pictures and deleting, and for the areas named as too alike, and one project that is started in the app, continued through the tools and finished in the app, without a step lost or done twice (SC-007)

### Implementation for User Story 5

- [ ] T050 [US5] Add requests for project settings, pictures and deleting to `crates/desktop/src/work.rs`
- [ ] T051 [US5] Implement project settings in `crates/desktop/src/views/settings.rs`, with adding pictures also beside the pictures in `crates/desktop/src/views/project.rs` (FR-032, FR-033, FR-036)
- [ ] T052 [US5] Draw the grey copies in `crates/core/src/render.rs`, following research.md section 10
- [ ] T053 [US5] Add "Black and white" for the picture and for the planned colours, with the sentence about areas that are too alike, to `crates/desktop/src/views/project.rs` and `crates/desktop/src/views/outline.rs` (FR-034)

**Checkpoint**: nothing about a project needs the agent any more.

---

## Phase 8: User Story 6 - Mix any colour and correct a paint (Priority: P6)

**Goal**: recipes without a project, and paints corrected in the app.

**Independent Test**: without projects, find a mix for a colour in a picture, for a paint and for a code. Correct a paint. Compare with the agent.

### Tests for User Story 6

- [ ] T054 [P] [US6] Write screen tests in `crates/desktop/tests/any_colour.rs`: the three ways to give a colour, a code that is not valid, "Mix it yourself", no project changed
- [ ] T055 [P] [US6] Write screen tests in `crates/desktop/tests/correct_paint.rs`: name, range, type and colour; a colour by hand marked as such; removing it brings back the measured or chart colour (FR-031); taking a correction back; a value that is not valid
- [ ] T056 [P] [US6] Write parity tests in `crates/paint-helper/tests/parity.rs` for recipes of any colour and for correcting a paint

### Implementation for User Story 6

- [ ] T057 [US6] Add requests for recipes of any colour and for correcting a paint to `crates/desktop/src/work.rs`
- [ ] T058 [US6] Implement "Mix a colour" in `crates/desktop/src/state/step.rs` and `crates/desktop/src/views/step.rs`, reached from `crates/desktop/src/views/shelf.rs`, with mixing opened without a step (FR-027)
- [ ] T059 [US6] Implement "Correct" in `crates/desktop/src/views/paint.rs` (FR-031)

**Checkpoint**: both parity tables of the spec are complete.

---

## Phase 9: Polish

- [ ] T060 [P] Extend `crates/desktop/tests/words.rs` and `crates/desktop/tests/look.rs` to all new places: no text cut off or left in English in the test language, contrast, the outline visible on white, black and middle grey, and sizes from contracts/desktop.md, "Sizes"
- [ ] T061 [P] Write a screen test in `crates/desktop/tests/keyboard.rs` that does every action of contracts/desktop.md, "Ways" and "Outlining", without the mouse, and check that no action needs dragging (SC-011)
- [ ] T062 [P] Add to `crates/core/tests/performance.rs`: recipes of a new area within 1 second with 38 mixable paints (SC-004), and a mix within 0.1 seconds (SC-005)
- [ ] T063 Go through both tables in the spec, "Agent interface", and the table in contracts/mcp-tools.md, "Parity", and add what no test in `crates/paint-helper/tests/parity.rs` covers (SC-008)
- [ ] T064 [P] Update `plugin/skills/paint-project/SKILL.md` (taking back, keeping recipes, renaming areas, projects without areas) and `plugin/skills/plan-miniature/SKILL.md` (trying a mix, a colour by picture and point, areas later in the app)
- [ ] T065 [P] Update `README.md`: starting a project in the app, taking back, the two new tools, and that the programs on Windows and in WSL are rebuilt before they use the same data folder
- [ ] T066 Run all checks of quickstart.md, "Automatic checks", and the Linux and Windows builds as `README.md` describes them
- [ ] T067 Compare today's shelf, recipes and projects of the real data folder (`~/paint-helper`) with T001, reading only; explain each difference
- [ ] T068 Go through `specs/006-projects-in-the-app/quickstart.md`, "By hand in the app" and "With an agent", with a copy of the data in a separate folder, in English and Russian, and correct what is found
- [ ] T069 Build `target/release/paint-helper` with `cargo build --release`, so that the plugin has the new tools
- [ ] T070 (owner) Start projects in the app: recipes of the first area within 1 minute (SC-001), eight areas in 6 minutes (SC-002), as in `specs/006-projects-in-the-app/quickstart.md`
- [ ] T071 (owner) Plan and paint one miniature without an agent (SC-010), as in `specs/006-projects-in-the-app/quickstart.md`
- [ ] T072 (owner) Rebuild on Windows and check the app there, as in `specs/006-projects-in-the-app/quickstart.md`, together with T064 of `specs/005-desktop-painting-desk/tasks.md`

---

## Dependencies & Execution Order

- **Setup → Foundational → stories → Polish.** T001 comes before any change to the core. T073 and T074 were added by the analysis, so their numbers are out of order.
- **Foundational**: T003 → T004. T005 → T006. T007 → T008 → T009. T010 → T011. T012 → T013, after T003. T073 → T074, after T010 and T012. T014 → T015 → T016, after T005 and T008.
- **US1**: needs T002 and Phase 2 without T010 to T013. T017 → T021 → T022 → T023 → T026. T024 before T026. T027 and T028 after T026.
- **US2**: needs the outlining place of US1.
- **US3**: needs T011, the paint chooser (T027) and the picture of T024.
- **US4**: needs T013. The shopping list (T042, T046) needs only Phase 2.
- **US5**: T048 and T052 need only Phase 2. The settings place starts in T034.
- **US6**: needs the step and mixing places of US3; T055 and T059 need only Phase 2.
- `work.rs`, `state.rs`, `project.rs` of the views, `parity.rs`, the MCP files and the language files are touched by several stories. Tasks that name them run one
  after the other, also where they are marked [P] for their own story.

### Parallel Examples

- **Foundational**: T003, T007 and T010.
- **US1**: T017, T018, T019 and T020; then T021 beside T024.
- **US2**: T029 and T030.
- **US3**: T035, T036 and T037.
- **US4**: T041, T042 and T043.
- **US5**: T047, T048 and T049; then T051 beside T052.
- **US6**: T054, T055 and T056.
- **Polish**: T060, T061, T062, T064 and T065.

## Implementation Strategy

1. **Agent first**: Phase 2. Existing tests of `project_update` pass unchanged after T005.
2. **MVP**: Phase 3. The user starts and plans a project alone. Clicks and the keyboard work before the brush.
3. **US2 to US6** in this order. Each ends with a release build that is usable.
4. Commit after each task or group that belongs together, with formatting, lints and tests passing.
