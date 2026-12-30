# Tasks: Pictures from 3D Models

**Input**: Design documents from `specs/007-pictures-from-models/`

**Prerequisites**: [plan.md](./plan.md), [spec.md](./spec.md), [research.md](./research.md), [data-model.md](./data-model.md),
[contracts/mcp-tools.md](./contracts/mcp-tools.md), [contracts/desktop.md](./contracts/desktop.md)

**Tests**: included, because the constitution requires tests for every MCP tool outcome and for GUI logic. Write the tests of a story before its
implementation and see them fail first. Add empty functions or types where needed, so that they fail on a result and not on a compile error.

**Organization**: grouped by user story, in the priority order of the spec. Phase 2 gives the agent models and pictures of them before any screen is built
(constitution, principle VII). `places` for the agent come at the start of US2.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an unfinished task)
- **[Story]**: the user story the task belongs to
- **(owner)**: needs something from the user
- Paths are relative to the repository root. Field rules are cited as `data-model.md` and the field.
- "Screen tests" operate the app without opening a window, on a temporary data folder. They never use the real shelf.
- A task that adds a text to the app adds it to `crates/desktop/texts/en.ftl` and `crates/desktop/texts/ru.ftl` (FR-024).
- "Parity test" means a test as described in contracts/mcp-tools.md, "Parity".
- "Test model" means the owner's model in the folder that `PAINT_HELPER_MODEL` names. Tests that need it are ignored by default. It is only read, and neither its files nor pictures of it go into the
  repository.

---

## Phase 1: Setup

- [X] T001 Record what today's program returns for the shelf, all recipes of the measured colours and all projects of the real data folder, reading only, in the scratch folder, for T050 (`~/paint-helper`)
- [X] T002 [P] Write test helpers in `crates/core/tests/models/mod.rs` that make small models and their STL files, binary and text: a cube on a plate; a ball with a groove around it; a box with a raised button and a belt of three pieces across two files; a part with a hole and one with surfaces the wrong way round; three tilted parts with supports in the same place

---

## Phase 2: Foundational

**Purpose**: the agent can look at a model and use its views as pictures (plan.md, delivery step 1). No recipe can come from the grey of a model.

### Reading a model (FR-001 to FR-006)

- [X] T003 [P] Write tests in `crates/core/tests/stl.rs`: binary and text; a binary file that begins with `solid`; one file, several, a folder; upper case endings; parts in their own positions; files with the same content as one part with all names; a damaged and an empty file named with the reason while the rest opens; nothing readable; a folder with other kinds only, and one with STL files only in folders below; size and number of triangles over the limit, refused before reading; the files unchanged afterwards
- [X] T004 Implement reading in `crates/core/src/stl.rs`, following `data-model.md`, "Model", and research.md section 2, with errors as values that the app can translate
- [X] T005 Write tests in `crates/core/tests/stl.rs` for, then add in `crates/core/src/stl.rs`, the direction up and the usual front, following research.md section 3: a ground on each of the six sides, no ground at all, and +Y for the test model (ignored by default)

### Drawing a view (FR-011, FR-015, FR-022)

- [X] T006 Write tests in `crates/core/tests/model.rs`: the ten sides show the marked face of the cube; the usual front for each of the six directions up; `turn`, `zoom` and `centre`; an enlarged view with the proportions of the view at zoom 1; hidden parts do not count for what fits; no empty borders, and 2400 pixels on the longer side of a saved picture; the same bytes with one thread and with many; a hole and wrong surfaces leave no gap where a surface exists; neighbouring parts differ clearly with part colours; side names from `turn`; each rule of a view that is not valid
- [X] T007 Implement `View` and its checks in `crates/core/src/model.rs`, following `data-model.md`, `ModelView.folder`, `ModelView.files`, `ModelView.hidden`, `ModelView.up`, `ModelView.front`, `ModelView.turn`, `ModelView.zoom`, `ModelView.centre`, `ModelView.part_colours` and "Side names"
- [X] T008 Implement drawing on all cores in `crates/core/src/model.rs`, following `data-model.md`, "Drawn", and research.md section 1: picture and shape from the same view, light fixed to the viewer, smooth edges in the saved picture

### Looking at a model with the agent

- [ ] T009 Write tests in `crates/paint-helper/tests/models.rs`: all inputs, results, images and errors of `model_view` in contracts/mcp-tools.md; four sides in one image without `side` and `turn`; values taken from the newest picture of a model of a `project`; a Windows path in WSL and the other way round; nothing saved
- [ ] T010 Add the tool `model_view` in `crates/paint-helper/src/mcp/models.rs`, `crates/paint-helper/src/mcp.rs` and `crates/paint-helper/src/text/models.rs`, with the image of four sides in `crates/core/src/render.rs`

### Pictures of models in projects (FR-014, FR-016 to FR-018)

- [ ] T011 Write tests in `crates/core/tests/projects.rs` and `crates/core/tests/undo.rs`: a picture of a model saved with its shape file; both kept while `undo.json` names them, and removed together; the same view twice is kept once; everything but new pictures works without the model files; a missing or changed shape file does not make the project damaged; wrong fields in `model` do; projects without models give the same bytes as before
- [ ] T012 Save pictures of models in `crates/core/src/project.rs` and `crates/core/src/projects.rs`, following `data-model.md`, `ProjectPicture.model`, `ModelView.shape` and "Files"
- [ ] T013 Write tests in `crates/paint-helper/tests/models.rs` for, then add, `model` in place of `file` for pictures in `crates/core/src/plan.rs` and `crates/paint-helper/src/mcp/projects.rs`: in `project_save`, `project_update`, `project_replan` and `reference_plan`, with `folder` left out in a project that has a picture of a model, and with all errors in contracts/mcp-tools.md, "A picture from a model"; `project_open` names side, folder and hidden parts in `crates/paint-helper/src/text/projects.rs`

### No colour from a model (FR-020, FR-021)

- [ ] T014 Write tests in `crates/core/tests/plan.rs`, `crates/core/tests/replan.rs` and `crates/paint-helper/tests/models.rs`: an area in a picture of a model is refused without `paint` or `colours.base`, also with only a shadow given, and also when an area moves to such a picture; with a paint or a base it has the recipes that the same colour gives without any outline; its share comes from the outline; no "as seen" colour and no warning of several colours; a point in such a picture is refused as a colour; two areas in a painted picture and a picture of a model in one project (SC-006)
- [ ] T015 Implement this in `crates/core/src/plan.rs`, `crates/core/src/point.rs` and `crates/core/src/replan.rs`, following `data-model.md`, "Area in a picture of a model", and research.md section 6

**Checkpoint**: the agent can look at a model, start a project from its sides, and plan areas there with a given colour. The app shows these pictures like any other.

---

## Phase 3: User Story 1 - Turn a model and take a picture of it (Priority: P1) 🎯 MVP

**Goal**: open the model folder, turn the model, take pictures, and use them in a project.

**Independent Test**: start a project from the folder of a model with many parts, take a picture of the front and one of the back, outline an area in each, and open the project after the model folder was moved away.

### Tests for User Story 1

- [ ] T016 [P] [US1] Write tests in `crates/desktop/tests/work.rs`: a model is read and drawn away from the window; of several waiting turns only the last is drawn; coarse while turning, full when it rests; stopping while reading; a closed model is released
- [ ] T017 [P] [US1] Write screen tests in `crates/desktop/tests/model.rs`: from "New project" and from "Add picture"; choosing a folder and choosing files; the named sides, arrows, enlarging, "Fit"; "Stand upright" and "This is the front"; taking pictures with names by side, a number for a used name; "Undo" only on the newest picture, and on the first one of a new project, also when the agent has changed the project since; the first picture creates the project; a missing name is said before the model opens; leaving without a picture saves nothing; the folder is known the second time, and asked for when it is gone; the states loading, partial and error of the spec; a folder with other kinds only, with STL files only in folders below, and too large; the same view taken twice; files changed since the last picture; the agent changing the project meanwhile; the picture the same in a small and a large window; side, hidden parts and folder in the project settings, also after renaming
- [ ] T018 [P] [US1] Write parity tests in `crates/paint-helper/tests/parity.rs` for looking at a model, turning it, taking a picture for a new and for an existing project (SC-005), and which folder, side and parts a picture shows

### Implementation for User Story 1

- [ ] T019 [US1] Add a thread that reads and draws models in `crates/desktop/src/work/model.rs`, with its requests in `crates/desktop/src/work.rs`, following research.md section 8
- [ ] T020 [US1] Implement the place in `crates/desktop/src/state/model.rs`, following `data-model.md`, "State of the app", "Model" and "New project from a model"
- [ ] T021 [US1] Draw it in `crates/desktop/src/views/model.rs`, with dragging, wheel and keys in `crates/desktop/src/drawing.rs` and `crates/desktop/src/turning.rs`, following contracts/desktop.md, "Turning", "Taking a picture" and "Sizes" (FR-007 to FR-010)
- [ ] T022 [US1] Lead to it from `crates/desktop/src/views/create.rs` and `crates/desktop/src/views/settings.rs`, following contracts/desktop.md, "Ways", with separate choices of folder and files, and show there what a picture of a model shows, following "In the project settings" (FR-018)
- [ ] T023 [US1] Translate everything that can go wrong with a model, and the refusal of an area without a colour, in `crates/desktop/src/words.rs`

**Checkpoint**: usable. Areas in pictures of models are outlined with the present brush or by drawing, and need a paint or a colour from another picture.

---

## Phase 4: User Story 2 - Outline details by their shape (Priority: P2)

**Goal**: the same brush follows grooves and edges in pictures of models.

**Independent Test**: in pictures of three parts of the test model, outline ten named details and compare them with outlines drawn by hand.

### Tests for User Story 2

- [ ] T024 [P] [US2] Write tests in `crates/core/tests/shape.rs` with the models of T002: a click on the button gives the button; a stroke across three pieces gives the belt, also across two files; the border of a file without a groove is not followed; a groove with a gap holds; a nearer thing ends the outline; a stroke that grazes a neighbour does not take it; "Take away" removes a neighbour that was taken; light from another side changes nothing; the shape file read back gives the same outline; undo, drawing and saved outlines as in `crates/core/tests/outline.rs`
- [ ] T025 [P] [US2] Trace ten or more details of three parts of the test model by hand, at least twice as fine as in the trial, among them lens, goggles, glove, belt and boot, with careful and with careless strokes for each, in `crates/core/tests/details/mod.rs`. Commit them before T030. Add the measurement in `crates/core/tests/shape.rs`, ignored by default: overlap with at most 3 strokes (SC-010) and time for a stroke (SC-011)
- [ ] T026 [P] [US2] Write tests in `crates/paint-helper/tests/models.rs` for `places` in `reference_plan`, `project_save` and `project_replan`, in pictures of models and in others, with all errors in contracts/mcp-tools.md, "An area by places"; only the outline is saved
- [ ] T027 [P] [US2] Write parity tests in `crates/paint-helper/tests/parity.rs`: strokes in the app and the same `places` give the same outline (FR-023)
- [ ] T028 [P] [US2] Write screen tests in `crates/desktop/tests/model.rs`: outlining in a picture of a model by clicks, brush and keyboard, also after the model files are gone; the message and "Draw" when the shape file is missing

### Implementation for User Story 2

- [ ] T029 [US2] Make a `Canvas` from a shape in `crates/core/src/outline.rs`, following `data-model.md`, "Canvas", and research.md section 4 (FR-019), with the shape file read in `crates/core/src/model.rs`. All tests in `crates/core/tests/outline.rs` pass unchanged
- [ ] T030 [US2] Tune the values with T025, careful and careless strokes together, until SC-010 holds. Do not change the traced outlines to fit; if one is wrong, record what and why. Record values and results in `specs/007-pictures-from-models/research.md`, section 4
- [ ] T031 [US2] Turn places into outlines in `crates/core/src/outline.rs`, `crates/core/src/plan.rs` and `crates/core/src/replan.rs`, following `data-model.md`, "Places", and add the input in `crates/paint-helper/src/mcp.rs`, `crates/paint-helper/src/mcp/projects.rs` and `crates/paint-helper/src/text/projects.rs`
- [ ] T032 [US2] Use the shape for outlining in `crates/desktop/src/work/sketch.rs` and `crates/desktop/src/state/outline.rs`, and show a lost shape in `crates/desktop/src/views/outline.rs`

**Checkpoint**: one stroke or click outlines most details of a model.

---

## Phase 5: User Story 3 - Show only some parts (Priority: P3)

**Goal**: hide what is in the way.

**Independent Test**: hide one part of a model with many parts, take a picture of what was behind it, then show everything again.

### Tests for User Story 3

- [ ] T033 [P] [US3] Write screen tests in `crates/desktop/tests/model.rs`: the list with file names, also for files with the same content; "Hide", "Show", "Only this", "Show all"; no picture while all are hidden; a colour for each part, with its sample in the list; hidden parts and upright position known when the model is opened again
- [ ] T034 [P] [US3] Write parity tests in `crates/paint-helper/tests/parity.rs` for hiding, showing one part and part colours

### Implementation for User Story 3

- [ ] T035 [US3] Add the parts to `crates/desktop/src/state/model.rs` and `crates/desktop/src/views/model.rs`, following contracts/desktop.md, "Parts" (FR-012, FR-013)
- [ ] T036 [US3] Say that files may be prepared for printing following research.md section 3, "Files for printing", in `crates/core/src/model.rs`, `crates/paint-helper/src/text/models.rs` and `crates/desktop/src/views/model.rs`, with tests in `crates/core/tests/model.rs`: true for the three tilted parts and for the test model's files with supports, false for the box in two files and for the test model (the test model ignored by default)

**Checkpoint**: every place of a model can be shown.

---

## Phase 6: User Story 4 - Paint an area that has no colour yet (Priority: P4)

**Goal**: the app asks for the colour in place of refusing.

**Independent Test**: outline an area in a picture of a model, give its colour once from a painted render and once with a paint, and compare the recipes with those of an area outlined in the painted render.

### Tests for User Story 4

- [ ] T037 [P] [US4] Write screen tests in `crates/desktop/tests/model.rs`: "Choose a colour for it" in place of "Show recipes"; a paint, and a point in another picture; no picture of a model is offered, and "Add picture" if there is no other; the outline stays while a picture is added; editing such an area, and changing the colour of its steps
- [ ] T038 [P] [US4] Write parity tests in `crates/paint-helper/tests/parity.rs`: both sides refuse without a colour, and both give the same recipes with a paint and with a point in another picture

### Implementation for User Story 4

- [ ] T039 [US4] Ask for the colour in `crates/desktop/src/state/outline.rs` and `crates/desktop/src/views/outline.rs`, following contracts/desktop.md, "Outlining in a picture of a model"
- [ ] T040 [US4] Leave out pictures of models wherever a colour is pointed at, in `crates/desktop/src/state/step.rs`, `crates/desktop/src/views/choose.rs` and `crates/desktop/src/choosing.rs` (FR-021)

**Checkpoint**: all stories work in the app and for the agent.

---

## Phase 7: Polish

- [ ] T041 [P] Extend `crates/desktop/tests/words.rs`, `crates/desktop/tests/languages.rs` and `crates/desktop/tests/look.rs` to the new place: no text cut off or left in English, contrast, sizes from contracts/desktop.md, "Sizes", and the outline visible on the grey of a model
- [ ] T042 [P] Write a screen test in `crates/desktop/tests/keyboard.rs` that does every action of contracts/desktop.md without the mouse, and check that no action needs dragging (SC-009)
- [ ] T043 [P] Add pictures of the new place, wide and narrow, English and Russian, to `crates/desktop/tests/screens.rs`, with a model of T002, and look at them
- [ ] T044 [P] Add to `crates/core/tests/performance.rs` with the test model, ignored by default: on screen within 3 seconds (SC-002), a turn within 0.1 seconds, also with one thread (SC-003), and opening a made model of 10 million triangles (FR-006) with the memory it needs. Add to `crates/desktop/tests/performance.rs` the same times from pressing to the picture on screen, and sharp within 0.3 seconds after a turn
- [ ] T045 Go through the tables in the spec, "Agent interface", and in contracts/mcp-tools.md, "Parity", and add what no test in `crates/paint-helper/tests/parity.rs` covers (SC-008)
- [ ] T046 [P] Update `plugin/skills/plan-miniature/SKILL.md` and `plugin/skills/paint-project/SKILL.md`: looking at a model, pictures from it, places, that a model has no colours, and that a file of such a picture is not given to `recipe_find`
- [ ] T047 [P] Update `README.md`: pictures from models, the new tool, and that the programs on Windows and in WSL are rebuilt before they use the same data folder
- [ ] T048 Compare views of the test model from three sides with the renders supplied with it, in the scratch folder (SC-004), and correct `crates/core/src/model.rs` where they differ in shape
- [ ] T049 Run all checks of quickstart.md, "Automatic checks", and the Linux and Windows builds as `README.md` describes them
- [ ] T050 Compare today's shelf, recipes and projects of the real data folder (`~/paint-helper`) with T001, reading only; explain each difference
- [ ] T051 Go through `specs/007-pictures-from-models/quickstart.md`, "By hand in the app" and "With an agent", with the test model and a copy of the data in a separate folder, in English and Russian, and correct what is found (SC-007)
- [ ] T052 Build `target/release/paint-helper` with `cargo build --release`, so that the plugin has the new tool
- [ ] T053 (owner) Take the first picture of a model within 1 minute (SC-001), and plan one miniature with a side that no supplied render shows (SC-012), as in `specs/007-pictures-from-models/quickstart.md`
- [ ] T054 (owner) Rebuild on Windows and check the app there, with turning a model, together with T072 of `specs/006-projects-in-the-app/tasks.md`

---

## Dependencies & Execution Order

- **Setup → Foundational → stories → Polish.** T001 comes before any change to the core.
- **Foundational**: T002 → T003 → T004 → T005. T006 → T007 → T008, after T004. T009 → T010, after T008; the part of T009 about a `project` passes only after T012. T011 → T012 → T013, after T008. T014 → T015, after T013. T036 needs the folder with supports beside the test model for its ignored test.
- **US1**: needs Phase 2. T019 → T020 → T021 → T022. T023 after T020.
- **US2**: T024 to T026 and T029 to T031 need only Phase 2. T027, T028 and T032 need US1.
- **US3**: needs the place of US1. T036 needs only T008 for the core part.
- **US4**: needs US1. Better after US2, because both change the outlining place.
- `work.rs`, `state/outline.rs`, `views/model.rs`, `tests/model.rs`, `parity.rs`, the MCP files and the language files are touched by several tasks. Tasks that name the same file run one after the
  other, also where they are marked [P].

### Parallel Examples

- **Foundational**: T001 and T002; later T009 beside T011, because they change different files.
- **US1**: T016, T017 and T018.
- **US2**: T024, T026 and T027; T025 beside T029.
- **US3**: T033 and T034; T035 beside the core part of T036.
- **US4**: T037 and T038.
- **Polish**: T041 to T044, T046 and T047.

## Implementation Strategy

1. **Agent first**: Phase 2. Projects without models give the same files as before.
2. **MVP**: Phase 3. The user turns a model and takes pictures of it.
3. **US2 to US4** in this order. Each ends with a release build that is usable.
4. Commit after each task or group that belongs together, with formatting, lints and tests passing.
