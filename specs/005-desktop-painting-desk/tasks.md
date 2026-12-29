# Tasks: Desktop Painting Desk

**Input**: Design documents from `specs/005-desktop-painting-desk/`

**Prerequisites**: [plan.md](./plan.md), [spec.md](./spec.md), [research.md](./research.md), [data-model.md](./data-model.md),
[contracts/mcp-tools.md](./contracts/mcp-tools.md), [contracts/desktop.md](./contracts/desktop.md), [ux-sketch.html](./ux-sketch.html)

**Tests**: included, because the constitution requires tests for every MCP tool outcome and for GUI logic. Write the tests of a story before its
implementation and see them fail first. Add empty functions or types where needed, so that they fail on a result and not on a compile error.

**Organization**: grouped by user story, in the priority order of the spec. Within a story, the core and the MCP tools come before the screens
(constitution, principle VII).

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an unfinished task)
- **[Story]**: the user story the task belongs to
- **(owner)**: needs something from the user
- Paths are relative to the repository root. Field rules are cited as `data-model.md`, section or value, and field.
- "Screen tests" operate the app without opening a window, with the test support of `gpui-kit`, on a temporary data folder. They never use the real shelf.

---

## Phase 1: Setup

- [X] T001 Add the crate `paint-desktop` with an empty `run(data_dir)` in `crates/desktop/Cargo.toml` and `crates/desktop/src/lib.rs`, the dependencies of plan.md with exact versions in `Cargo.toml`, and the feature `desktop`, on by default, in `crates/paint-helper/Cargo.toml`. On macOS, GPUI needs `font-kit` and `runtime_shaders` (research.md section 1). Check that `cargo tree -p paint-helper --no-default-features` contains no GPUI
- [X] T002 In the same change, add `--no-default-features` to the Linux (musl) and Windows builds and to the install command for Windows and WSL in `README.md`, and check that both builds and `cargo test -p paint-helper --no-default-features` pass. Without this, the documented Windows build fails as soon as T001 is in
- [X] T074 Record the 18 measured colours, all recipes for them and the projects of the real shelf as today's program returns them, reading only, in the scratch folder, for T072

---

## Phase 2: Foundational

**Purpose**: what every screen needs. The agent's texts stay the same, except for the additions in contracts/mcp-tools.md.

### Core: messages as data

- [X] T003 Before changing them, record today's English texts that no test compares yet: differences, advice, warnings, picture problems, missing details, conflicts and damaged files, in `crates/core/tests/message.rs`
- [X] T004 Return `Difference` as data in `crates/core/src/colour.rs`, following `data-model.md`, "Values in place of texts", `Difference`; its `Display` gives today's text
- [X] T005 Add `MeasureWarning`, `TileProblem`, `ReadingProblem`, `PictureProblem` and `Missing` with their `Display` to `crates/core/src/message.rs`, following `data-model.md`, "Values in place of texts", `MeasureWarning` (without `Drift`, see T051), `TileProblem`, `ReadingProblem`, `PictureProblem` and `Missing`, and use them in `crates/core/src/measure.rs`, `crates/core/src/photo.rs`, `crates/core/src/shelf.rs`, `crates/core/src/swatches.rs`, `crates/core/src/project.rs` and `crates/core/src/projects.rs`
- [X] T006 Give `DataError` the kind of request problem as a value in `crates/core/src/file.rs`, following `data-model.md`, "Values in place of texts", `DataError`, and use it in `crates/core/src/shelf.rs`, `crates/core/src/swatches.rs`, `crates/core/src/project.rs` and `crates/core/src/projects.rs`. The detail of a JSON or system error stays available on its own (FR-053). All existing tests pass unchanged

### Core and MCP: rough readings (FR-028)

- [X] T007 [P] Write tests in `crates/core/tests/swatches.rs`: an estimated reference makes a reading rough; so does a reference paint known only from rough readings, but not a chart colour; the median uses only readings that are not rough, and the rough ones if there are no others; spread and odd reading only from used readings; removing the only better reading brings the rough ones back; two photos that refer to each other's paints end without an endless loop
- [X] T008 [P] Write tests in `crates/paint-helper/tests/mcp.rs` and `crates/paint-helper/tests/projects.rs` for `rough` in `shelf_list`, `paint_search`, `recipe_find`, `project_open` and `reference_plan`, for `rough` and `used` in `swatch_list`, and for the texts in contracts/mcp-tools.md
- [X] T009 Implement rough readings in `crates/core/src/swatches.rs`, `crates/core/src/shelf.rs` and `crates/core/src/catalogue.rs`, following `data-model.md`, "Changes to calculated values", `ResolvedPaint.rough`, `PhotoReading.rough`, `PhotoReading.used`, "Photo colour of a paint" and "Spread, odd reading"
- [X] T010 Show them in `crates/paint-helper/src/mcp.rs`, `crates/paint-helper/src/text.rs`, `crates/paint-helper/src/mcp/projects.rs` and `crates/paint-helper/src/text/projects.rs`

### Core: noticing changes

- [X] T011 [P] Write tests for and implement `watch.rs` in `crates/core/src/watch.rs` and `crates/core/tests/watch.rs`, following research.md section 4: a changed, new, deleted and replaced file, a renamed project folder, a data folder that does not exist yet, and nothing reported without a change

### App: frame

- [X] T012 Start the app from `crates/paint-helper/src/main.rs`, following contracts/desktop.md, "Command line": `--data-dir` before or after `mcp`, the error in a build without app, and the error without a screen. The window runs on the main thread outside the async runtime, which only `mcp` starts. The app needs no agent and no network (FR-001) and uses the same default folder as the agent (FR-003). Test the command line in `crates/paint-helper/tests/command_line.rs`, also that `mcp` prints nothing but JSON-RPC and needs no screen (FR-004)
- [X] T013 [P] Write tests for and implement the app memory in `crates/desktop/src/memory.rs`, following `data-model.md`, "App memory", `version`, `language`, `project` and `window`: a damaged file reported and replaced only at the next change, a window that is on no screen, a missing folder, saving that fails, and two windows changing different values
- [X] T014 [P] Write tests in `crates/desktop/tests/words.rs`, following contracts/desktop.md, "Languages": same keys and variables in all languages, all plural forms (1, 2, 5, 11, 21, 22), every value of T004 to T006 and every value that `data-model.md` lists below its table has a text, a missing key falls back to English, dates and decimal signs, choice of the language from system and memory (FR-052), and no text in the code of `crates/desktop/src/views/`
- [X] T015 Implement `crates/desktop/src/words.rs` with `crates/desktop/texts/en.ftl`, `crates/desktop/texts/ru.ftl` and the artificial test language made from the English texts, following research.md section 3 (FR-050, FR-051). Each later task that adds a text adds it in both languages
- [X] T016 [P] Write tests in `crates/desktop/tests/look.rs`: all pairs of greys that FR-042 names, and colour samples that are white, black and equal to the background with both borders at 3:1 or more; surfaces, text and controls have equal red, green and blue, except the one accent (FR-041); sizes from contracts/desktop.md, "Sizes" (FR-045, FR-046)
- [X] T017 Implement greys, sizes, colour sample, paint line, buttons, text field, choice of language and message line in `crates/desktop/src/look.rs`, following the spec, "Look", FR-016, FR-017, FR-041 to FR-045 and FR-048: at most one filled button per view, a visible focus, no animation, and own texts where the kit lacks a Russian one
- [X] T018 Implement the two background threads and their messages in `crates/desktop/src/work.rs`, following research.md section 5, with changes from `watch.rs`. Tests in the same file: results in order, a failed call reported with cause, file and what to do (FR-059) and not ending the thread, and no call to the core from the window's thread
- [X] T019 Implement places, going back and messages in `crates/desktop/src/state.rs`, following `data-model.md`, "State of the app", "Place"; errors stay until solved or closed (FR-049), and nothing is shown as saved before it is (FR-056). Tests in the same file, without GPUI
- [X] T020 Open the window with the place that belongs to the state in `crates/desktop/src/lib.rs`: size and position from the memory, smallest size 480 × 480, title, and the reminder of FR-040. Tab order and keys follow contracts/desktop.md, "Keys"
- [X] T021 Add helpers for screen tests in `crates/desktop/tests/common/mod.rs`: start on a prepared data folder, wait for the background threads, press, type, read names of controls; also check that no text is cut off or left in English in the test language (FR-054, SC-012)

**Checkpoint**: `paint-helper` opens an empty dark window, and the agent works as before, with rough readings.

---

## Phase 3: User Story 1 - Paint an area from its recipe (Priority: P1) 🎯 MVP

**Goal**: pick an area, see where it is and how to mix each of its colours.

**Independent Test**: save a project with an agent, open it in the app, and mix the colours of any area without asking the agent.

### Tests for User Story 1

- [X] T022 [P] [US1] Write screen tests in `crates/desktop/tests/projects.rs`: no projects (the offer of the shelf follows in T033), order with unfinished ones first, picture, name and progress, a damaged project with file and problem while others open, start with the last project, and start with one that is gone
- [X] T023 [P] [US1] Write screen tests in `crates/desktop/tests/project.rs` for the recipes: only the chosen area, dark to light, a single step without a name, drops, done, optional, not owned, rough, a paint used as it is, nothing but a purchase helping, wanted colour with "less vivid than the picture", notes, alternatives and shelf changes only where they apply, and no delta E (FR-008, FR-010, FR-013, FR-014)
- [X] T024 [P] [US1] Write screen tests in `crates/desktop/tests/project_picture.rs`: choosing an area shows its picture with its outline; choosing it on the picture; overlapping outlines; another picture keeps the recipes and has no outline of this area; an added photo; an area without a picture; a missing and an unreadable picture; and place kept free while loading (FR-009, FR-011, FR-012)
- [X] T025 [P] [US1] Write screen tests in `crates/desktop/tests/project_changes.rs`: the agent marks a step, changes a shown recipe, renames, deletes or damages the open project, removes the chosen area, and damages the shelf. Each appears within 2 seconds with the message of the spec, and the place changes only if what was shown is gone (FR-006, SC-009)

### Implementation for User Story 1

- [X] T026 [US1] Add projects, chosen area and shown picture to `crates/desktop/src/state.rs`, following `data-model.md`, "State of the app", "Chosen area" and "Shown picture", and the comparison that finds which shown recipe changed
- [X] T027 [US1] Load the list and a project with `ProjectStore` and `Project::view`, recipes before pictures, in `crates/desktop/src/work.rs`; pictures reduced to 2048 pixels on the second thread, those of the list one after the other
- [X] T028 [P] [US1] Draw the list of projects in `crates/desktop/src/views/projects.rs` (FR-007), with the empty state and its sentence for the agent
- [X] T029 [US1] Draw areas, recipes and pictures of a project in `crates/desktop/src/views/project.rs`, following the sketch, FR-008 to FR-014 and the widths in contracts/desktop.md. The outline is a dark and a light line, visible on any picture. There is nothing that changes a project (FR-015)
- [X] T030 [US1] Remember the open project, the window and the language when they change, in `crates/desktop/src/lib.rs` with `crates/desktop/src/memory.rs` (FR-002)
- [X] T031 [P] [US1] Write the performance test in `crates/desktop/tests/performance.rs`: 50 projects and 3 pictures of 12 megapixels, recipes within 3 seconds and pictures within 5 seconds of starting, in a release build (SC-001)

**Checkpoint**: the user can paint from the app. The shelf button and the text field of T017 appear with the next story. Warnings of a plan are not shown in the app; the agent reports them when it makes the plan.

---

## Phase 4: User Story 2 - Keep the shelf (Priority: P2)

**Goal**: see what is owned, add bought paints quickly, remove used-up ones.

**Independent Test**: with no projects, find a paint, add three paints by code, remove one, undo that, and compare with the agent's list.

### Tests for User Story 2

- [X] T032 [P] [US2] Add tests for searching by type to `crates/core/tests/search.rs` ("wash black", a type in another language given by the client) and to `crates/paint-helper/tests/mcp.rs` for `paint_search`
- [X] T033 [P] [US2] Write screen tests in `crates/desktop/tests/shelf.rs`: groups by type with numbers, order by code, every paint with manufacturer, range and type without repeating the type (FR-016, FR-018); search with owned ones first and "not owned" below, the number of those not shown (FR-019), types in English and Russian (FR-053); two paints called "Black"; a varnish without colour; an empty and a damaged shelf; the shelf without any project, and reaching it from the empty list of projects and with Ctrl/Cmd+F from every place (FR-005)
- [X] T034 [P] [US2] Write screen tests in `crates/desktop/tests/shelf_edit.rs`: add by button and by Enter, search ready for the next code (FR-020), Enter with none or several matches adding nothing, a paint that is not in the catalogue with each missing detail (FR-021), remove and undo with details and readings kept (FR-022), a paint the agent added in the meantime, a full disk or a folder that cannot be written (FR-056), and an agent and the app changing the shelf at the same time without a loss (FR-057)

### Implementation for User Story 2

- [X] T035 [US2] Let the search match types and further words given by the client in `crates/core/src/catalogue.rs`, and describe it at `paint_search` in `crates/paint-helper/src/mcp.rs`
- [X] T036 [US2] Add search text, "only for" and undo to `crates/desktop/src/state.rs`, following `data-model.md`, "State of the app", `Search text, "only for"` and "Undo", and the calls to `ShelfStore` to `crates/desktop/src/work.rs`
- [X] T037 [US2] Draw search, groups and the form for an unknown paint in `crates/desktop/src/views/shelf.rs`, following the sketch and FR-018 to FR-023. At most 24 paints that are not owned are drawn, with the number of all. The form asks again for exactly what the core reports as `Missing`
- [X] T038 [US2] Draw the page of a paint in `crates/desktop/src/views/paint.rs`: details, large colour, where the colour comes from (FR-024), rough, add, and remove with undo
- [X] T039 [US2] Lead to the shelf from projects and project and back, and Ctrl/Cmd+F to its search, in `crates/desktop/src/views/projects.rs` and `crates/desktop/src/views/project.rs`; the empty list of projects offers the shelf
- [X] T040 [P] [US2] Add to `crates/desktop/tests/performance.rs`: results within 0.1 seconds of each typed character with the whole catalogue (SC-004)

**Checkpoint**: bought paints can be added without the agent.

---

## Phase 5: User Story 3 - Mix it or buy it (Priority: P3)

**Goal**: know whether owned paints can replace one that is not owned.

**Independent Test**: open a paint that is not owned, and compare the answer with the agent's for the same paint.

- [X] T041 [P] [US3] Write screen tests in `crates/desktop/tests/mix_or_buy.rs`: a good mix with drops, colour, difference in words and "buying is not needed"; no usable mix with "buying makes more sense" and the closest one named as such; a metallic and a varnish without a mix; an empty shelf; an owned paint without this part; and a new answer after the shelf changed (FR-025)
- [X] T042 [US3] Ask `advice::answer` for the opened paint in `crates/desktop/src/work.rs`. An answer for a paint that is no longer open is dropped
- [X] T043 [US3] Draw mix and advice in `crates/desktop/src/views/paint.rs`, with the recipe as in `crates/desktop/src/views/project.rs`; move the shared part to `crates/desktop/src/look.rs`

**Checkpoint**: the page of a paint answers "mix or buy" as the agent does.

---

## Phase 6: User Story 4 - Refine colours with a photo (Priority: P4)

**Goal**: measure own dry paints in a photo by clicking.

**Independent Test**: measure a swatch card in the app and with the agent, and compare the colours.

### Tests for User Story 4

- [X] T044 [P] [US4] Write tests in `crates/core/tests/measure.rs` for the same-direction warning: the user's 18 saved colours warn "bluer" (as numbers in the test, not read from the real shelf), four paints never warn, moves in different directions do not, and each named value of research.md section 7 at its limit
- [X] T045 [P] [US4] Add tests to `crates/core/tests/photo.rs`: the area around a point is 4 % of the shorter side, also at edges and in very small pictures, and the corrected view has the same colours as `Light::correct` at sample points, with one and with several references
- [X] T046 [P] [US4] Add tests to `crates/core/tests/swatches.rs`: restoring gives back the same file content; a photo that was removed completely comes back; a paint with a newer reading is left and named; restoring twice changes nothing; an unknown paint; and saving a photo that was saved before needs its current revision: without one or with an old one nothing is saved, while a new photo needs none (FR-057)
- [X] T047 [P] [US4] Add tests to `crates/core/tests/catalogue.rs` for finding a paint by the last digits, following contracts/desktop.md, "Refining": exactly one owned, else exactly one in the catalogue, several, none, one digit, and the full code
- [X] T048 [P] [US4] Add tests to `crates/paint-helper/tests/mcp.rs` for the new warning, the corrected photo and `revision` in `swatch_measure`, `revision` in `swatch_save` and `swatch_list`, `removed` in `swatch_remove`, and `swatch_restore` with its result, errors and hints (contracts/mcp-tools.md)
- [X] T049 [P] [US4] Write screen tests in `crates/desktop/tests/refine.rs`: the whole way from choosing a photo to saving; each kind of neutral area with the last one proposed (FR-027); the photo in corrected colours (FR-029); a second neutral area changing the colours at once (FR-030); measuring by click and with the cross (FR-031, FR-047); code, last digits and name, ambiguous and unknown (FR-032); no question when coming from a paint; changing and removing a tile; comparison in words (FR-033); all warnings and rough (FR-028, FR-034); spots too bright or dark not saved; metallics and washes; an unreadable file such as HEIC; and the photo file unchanged (FR-038)
- [X] T050 [P] [US4] Write screen tests in `crates/desktop/tests/refine_again.rs`: a photo saved before is recognised, also at another path, and keeps what was not changed (FR-036); changed by the agent in the meantime (research.md section 10); leaving with unsaved measurements asks once (FR-058); nothing saved before "Save" (FR-035); and on the page of a paint its photos, one far from the others, a colour given by hand, remove and undo (FR-037)

### Implementation for User Story 4

- [X] T051 [US4] Add `Drift` to `crates/core/src/message.rs`, following `data-model.md`, "Values in place of texts", `MeasureWarning`, and the rule with its named values to `crates/core/src/measure.rs`, following research.md section 7
- [X] T052 [P] [US4] Add the area around a point and the corrected view to `crates/core/src/photo.rs`, following research.md section 8
- [X] T053 [US4] Return removed readings, restore them, and save only with the current revision in `crates/core/src/swatches.rs`, following `data-model.md`, "Removed readings", `id`, `file`, `added`, `references` and `readings`, and research.md sections 9 and 10
- [X] T054 [P] [US4] Add finding by last digits to `crates/core/src/catalogue.rs`
- [X] T055 [US4] Add the warning, the corrected photo (drawn in `crates/core/src/render.rs`), `revision`, `removed` and `swatch_restore` to `crates/paint-helper/src/mcp.rs` and `crates/paint-helper/src/text.rs`; tell the agent in `plugin/skills/measure-swatches/SKILL.md` about rough readings, the warning, the revision and taking a removal back. Check with `claude plugin validate plugin`
- [X] T056 [US4] Add refining to `crates/desktop/src/state.rs`, following `data-model.md`, "State of the app", "Refining", and the text below the table about a photo that was saved before
- [X] T057 [US4] Open, correct, measure and save photos in `crates/desktop/src/work.rs`; measuring uses the original picture, the view the reduced one
- [X] T058 [US4] Draw refining in `crates/desktop/src/views/refine.rs`, following the sketch: one step at a time, the last paint on top, "Save" above the list, and the cross for the keyboard with the keys of contracts/desktop.md
- [X] T059 [US4] Add chart and own colour side by side, measurements with remove and undo, and "Refine with a photo" to `crates/desktop/src/views/paint.rs`, and refining for several paints to `crates/desktop/src/views/shelf.rs` (FR-026, FR-037)

**Checkpoint**: all four stories work on the Mac.

---

## Phase 7: Windows with app

**Purpose**: the user mainly works on Windows. This phase needs only Phase 2, holds up nothing, and can be done at any time after it. Until T064, nobody
knows whether the app opens on Windows; the agent's access works either way.

- [X] T060 Find out whether the 16 shader files can be made on the Mac, and record the way in `specs/005-desktop-painting-desk/research.md` section 2
- [ ] T061 Write the script that makes them in a container from the source of the pinned GPUI version, following research.md section 2, in `crates/desktop/shaders/make.sh`, make the files, and write the hash of their source to `crates/desktop/shaders/source.sha256`.
- [ ] T062 Name the folder as `GPUI_SHADERS_DIR` in `.cargo/config.toml`, build with app for `x86_64-pc-windows-gnu`, and remove `--no-default-features` from the Windows build in `README.md`. Close the console after a double-click in `crates/paint-helper/src/main.rs` (research.md section 2)
- [ ] T063 [P] Test in `crates/desktop/tests/shaders.rs` that all 16 files exist, are not empty, and that the hash equals the shader source of the locked GPUI version
- [ ] T064 (owner) Check on Windows by `specs/005-desktop-painting-desk/quickstart.md` section 3, together with the open task T055 of feature 001. If the app does not open or draws something wrongly, make the files with `fxc.exe` there and repeat

---

## Phase 8: Polish and checks

- [ ] T065 [P] Write the parity test in `crates/paint-helper/tests/parity.rs`: every row of contracts/mcp-tools.md, "Parity", through the functions of the app and through the tool, with the same recipes, colours, progress and advice (FR-039, SC-006), also with the app in Russian: saved files and the agent's texts stay the same (FR-055)
- [ ] T066 [P] Write `crates/desktop/tests/keyboard.rs`: every action of the spec's table "Agent interface" with the keyboard alone, visible focus at each step, and focus that moves only after a user action (FR-047, SC-011)
- [ ] T067 [P] Write `crates/desktop/tests/screens.rs`, a test program with its own `main`, because drawing needs the main thread on macOS. It is started with the first screens of US1 and saves to `target/screens/`: all screens and states of the spec's table "States" in three languages at 480, 700, 1100 and 1440 points width; contrast read from the pictures (SC-008), controls of 44 points or more (FR-048), and nothing cut off (SC-012)
- [ ] T075 Build the app and run its tests in a Linux container, and list the packages it needs for WSL in `README.md` (FR-001). The build without app stays the documented way until this passes
- [ ] T068 Compare the pictures in `target/screens/` with the sketch and the spec's "UX Design". Give black-and-white copies to an agent that has not seen the app, and let it name the state of every step and the ownership and type of every paint (SC-007). Correct what is wrong in `crates/desktop/src/views/`
- [ ] T069 Let a second reader compare `crates/desktop/texts/ru.ftl` with `crates/desktop/texts/en.ftl` for the same meaning and numbers (FR-051)
- [ ] T070 [P] Describe the app, its data file and its languages in `README.md`, and how to add a language
- [ ] T071 Run all commands of `specs/005-desktop-painting-desk/quickstart.md` section 1, and walk through section 2 with the app and an agent on a copy of the data folder. Measure SC-009 in it
- [ ] T072 Build `target/release/paint-helper`, which the plugin starts, and compare the real shelf with what T074 recorded, reading only
- [ ] T073 (owner) Paint one session with `target/release/paint-helper` alone (SC-010), and on the way read a recipe within 5 seconds (SC-002), add ten paints in 2 minutes (SC-003), and measure a card of 18 in 5 minutes (SC-005)

---

## Dependencies & Execution Order

- **Setup → Foundational → stories.** T002 belongs in the same commit as T001. T074 comes before any change to the core. T074 and T075 were added by the analysis, so their numbers are out of order.
- **Foundational**: T003 before T004 to T006. T007 and T008 before T009 and T010. T014 before T015, T016 before T017. T015, T017 to T019 before T020, then T021.
- **US1**: needs only Phase 2.
- **US2**: needs Phase 2. Only T039 and "only for" in T036 touch screens of US1.
- **US3**: needs the page of a paint (T038) and the recipe of T029.
- **US4**: its core and MCP tasks (T044 to T048, T051 to T055) need only Phase 2. Its screens need T037 and T038.
- **Windows**: needs Phase 2. **Polish**: needs all stories, except T070.
- `state.rs`, `work.rs`, `mcp.rs` and the language files are touched by several stories, so tasks that name them run one after the other.

### Parallel Examples

- **Foundational**: T007, T011, T013, T014 and T016 at the same time.
- **US1**: T022 to T025, then T028 beside T029.
- **US2**: T032 to T034.
- **US3**: T041 beside the core tasks of US4.
- **US4**: T044 to T050, then T052 and T054 beside T051.

## Implementation Strategy

1. **MVP**: Phases 1 to 3. The user can paint from the app; stop, show the screens, and correct the look before more screens follow.
2. **US2, US3, US4** in this order. Each ends with a release build that is usable.
3. **Windows** (T061 to T063) right after the MVP, because the user mainly works there.
4. Commit after each task or group that belongs together, with formatting, lints and tests passing.
