# Tasks: Design Foundation

**Input**: Design documents from `specs/010-design-foundation/`

**Prerequisites**: [plan.md](./plan.md), [spec.md](./spec.md), [research.md](./research.md), [data-model.md](./data-model.md), [contracts/elements.md](./contracts/elements.md)

**Tests**: included, because the constitution requires tests for GUI logic. Write the tests of a story before its implementation and see them fail first.

**Organization**: grouped by user story, in the order of plan.md, "Delivery Steps".

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an unfinished task)
- **[Story]**: the user story the task belongs to
- **(owner)**: needs something from the user
- Paths are relative to the repository root. "Screen tests" operate the app without opening a window, on a temporary data folder.
- A task that adds a text to the app adds it to `crates/desktop/texts/en.ftl` and `crates/desktop/texts/ru.ftl`.
- A task that changes a page takes its file off the list in `crates/desktop/tests/foundation.rs` (T003).
- Apart from what a task names, no existing screen test changes: they show that everything can still be done (FR-016).

---

## Phase 1: Setup

- [X] T001 Move `crates/desktop/src/look.rs` to `crates/desktop/src/look/mod.rs` (focus, scrolling) and `crates/desktop/src/look/old.rs` (everything else, so that the new elements can have their final names beside it), following plan.md, "Source Code". Nothing looks different: compare `target/screens/` before and after
- [X] T002 Save the present size of the picture for SC-004: run `screens` with a copy of the project with eleven pictures as quickstart.md, "All screens", says, and confirm the 456 × 570 points of research.md section 4

---

## Phase 2: Foundational

**Purpose**: the values exist once, and a page cannot bring its own unnoticed.

- [X] T003 Write `crates/desktop/tests/foundation.rs`, which replaces `crates/desktop/tests/look.rs`: contrast of text, quiet text, accent and edge on every surface (FR-003, FR-004, FR-007); neutral greys with one accent; the numbers of SC-002; and the reading of the source of research.md section 1 (FR-001, FR-002, FR-018), with its exceptions and with a list of the pages that are not done yet. A page on the list that has no own values any more fails too, so that the list shrinks
- [X] T004 Add `crates/desktop/src/look/foundation.rs` with every name of data-model.md and the values of spec.md, "Foundation". The old names in `crates/desktop/src/look/` stay until the last page is done (needs T001, T003)

**Checkpoint**: everything passes, and nothing looks different yet. Commit.

---

## Phase 3: User Story 1 - See the foundation and all elements on one sheet (Priority: P1) 🎯 MVP

**Goal**: one sheet with everything, drawn by the app's own elements (FR-005 to FR-011, FR-017).

**Independent test**: every role and every element of spec.md is on `target/screens/sheet-*.png`, with its states.

- [X] T005 [US1] Write tests in `crates/desktop/tests/foundation.rs` for contracts/elements.md, "States": the colours of each element in each state, text readable in all of them, and no two of button, choice and on-or-off with the same shape (FR-009)
- [X] T006 [US1] Add the elements beside the old ones in `crates/desktop/src/look/elements.rs`: main, normal and quiet button, button without text with its tooltip (FR-010, research.md section 10), choices, on or off, text field, row, bar on the picture, panel, message, mark. Each takes its colours from one function of its state (research.md section 8), has the ring of the focus outside, and tells screen readers name, role and selected
- [X] T007 [P] [US1] Write tests in `crates/desktop/tests/foundation.rs` for, then add to `crates/desktop/src/look/colours.rs`: colour with an edge only below 1.5:1 to its surface, no colour, pair with one edge around both, equal pair as one field, tones of an area, paint, paint card, preview and project card with the ring of research.md section 7
- [X] T008 [US1] Set the colours and corners of gpui-kit's own parts from the foundation in `dress_kit` in `crates/desktop/src/look/mod.rs`, following research.md section 2: text cursor, selected text, menus, tooltips, scroll bars. Until T010 only the sheet uses them, so the app does not change before the owner has seen it; T012 calls it in `prepare` in `crates/desktop/src/lib.rs`
- [X] T009 [US1] Draw the sheet in `crates/desktop/tests/sheet/mod.rs` from `crates/desktop/tests/screens.rs`, in one picture for the foundation, one for the elements and one for colours and pictures: each value with name and use, each element in all its states, colours also in black, white and the greys of the surfaces. A test fails when an element of contracts/elements.md is missing. The checks of contrast, size and fit apply to it (needs T006, T007)
- [X] T010 (owner) [US1] Look at the sheet and say what feels wrong. Correct the values in `crates/desktop/src/look/foundation.rs` and in spec.md

**Checkpoint**: the owner agrees with the sheet. Commit. No page is changed before.

---

## Phase 4: User Story 2 - Every screen is calm and follows the same rules (Priority: P1)

**Goal**: all pages only from the elements (FR-005, FR-006, FR-008, FR-012, FR-019, FR-020).

**Independent test**: the list in `foundation.rs` is empty; the screenshots of all screens follow spec.md, "Screens".

- [X] T011 [US2] Change the checks in `crates/desktop/tests/screens.rs` to research.md section 9: edge of a colour, no frame around a control, what is selected differs in black and white. Pages that are not done yet are checked as before
- [X] T012 [US2] Change what surrounds every page: top bar on the ground with quiet buttons, line at the bottom, messages, panels with the ground between them, and the two widths of side panels, in `crates/desktop/src/views/mod.rs`, `crates/desktop/src/chrome.rs`, `crates/desktop/src/dropping.rs` and `crates/desktop/src/lib.rs`
- [X] T013 [US2] Write unit tests in `crates/desktop/src/drawing.rs` for, then add there, the room for the bar of research.md section 3: shown whole, the picture ends above the bar; enlarged, each of its edges can be scrolled free; the place under the pointer stays when the zoom changes; a bar of two lines takes more room
- [X] T014 [US2] Write screen tests in `crates/desktop/tests/project_picture.rs` and `crates/desktop/tests/painting.rs` for contracts/elements.md, "Bar on the picture": the views on the project, the tools while painting with the views in the side panel, a press on the bar never paints or chooses an area, all by keyboard too. Change the places of these controls in `crates/desktop/tests/keyboard.rs` only where the order of Tab changes
- [X] T015 [US2] Change the project page in `crates/desktop/src/views/project.rs`: areas as rows with colours of 44, the sentence below "Add area" only without areas, picture to the edges of its panel with the views in the bar, recipe in the wide panel, overview (needs T012, T013, T014)
- [X] T016 [US2] Change outlining in `crates/desktop/src/views/outline.rs`: tools, undo, close shape and zoom in the bar, views in the side panel at every width (needs T013, T014)
- [X] T017 [P] [US2] Change `crates/desktop/src/views/step.rs`, `crates/desktop/src/views/mixing.rs`, `crates/desktop/src/views/colour.rs` and `crates/desktop/src/views/offers.rs`
- [X] T018 [P] [US2] Change `crates/desktop/src/views/shelf.rs`, `crates/desktop/src/views/paint.rs` and `crates/desktop/src/views/choose.rs`: paints as cards with a field of colour over the full width
- [X] T019 [P] [US2] Change `crates/desktop/src/views/refine.rs` with the zoom in the bar, and `crates/desktop/src/views/model.rs` and `crates/desktop/src/turning.rs` with the sides, arrows and sizes in the bar. A screen test in `crates/desktop/tests/model.rs` finds each of them there
- [X] T020 [P] [US2] Change `crates/desktop/src/views/projects.rs`, `crates/desktop/src/views/create.rs`, `crates/desktop/src/views/settings.rs` and `crates/desktop/src/views/shopping.rs`. The cards of projects get their large picture in T024
- [X] T021 [US2] Remove `crates/desktop/src/look/old.rs`, and the empty list from `crates/desktop/tests/foundation.rs`. Look at the screenshots of every screen at 480, 700, 1100 and 1440 in both languages and correct what does not follow spec.md, "Screens" (FR-016, SC-003, SC-006, SC-008) (needs T012 to T020)

**Checkpoint**: one look everywhere. Commit after each task.

---

## Phase 5: User Story 3 - Choose pictures by looking at them (Priority: P2)

**Goal**: previews in one row, large pictures of projects (FR-013, FR-014).

**Independent test**: in the project with eleven pictures, the back of the miniature is found without a name.

- [X] T022 [US3] Write tests in `crates/desktop/tests/work.rs` for, then change in `crates/desktop/src/work.rs` and `crates/desktop/src/lib.rs`: decoding a picture for its large form also gives the small one, each picture is decoded once, the shown one comes first, and the small form is 800 points long (research.md section 5)
- [X] T023 [US3] Write screen tests in `crates/desktop/tests/project_picture.rs` for, then add to `crates/desktop/src/views/project.rs` and `crates/desktop/src/views/outline.rs`, the row of contracts/elements.md, "Previews": order, one row that follows the keyboard, plain field while loading, icon for a damaged picture that can still be chosen, name under the pointer, right-click menu as before. Name of the current picture in the top bar in `crates/desktop/src/views/mod.rs`, cut in the middle (needs T022)
- [X] T024 [US3] Write a screen test in `crates/desktop/tests/projects.rs` for, then add, the cards with a picture 200 high in `crates/desktop/src/views/projects.rs`: without a picture, with a damaged one, right-click menu as before (needs T022)
- [X] T025 [US3] Measure SC-004 with the copy of the project with eleven pictures: at least 624 points high at 1440 × 900. Correct the arrangement if it is less

**Checkpoint**: commit.

---

## Phase 6: User Story 4 - See the difference between mix and wanted colour (Priority: P2)

**Goal**: both colours touch (FR-015).

**Independent test**: a mix that differs slightly shows an edge between the halves.

- [X] T026 [US4] Write screen tests in `crates/desktop/tests/project.rs`, `crates/desktop/tests/mixing.rs` and `crates/desktop/tests/correct_paint.rs` for, then use the pair for mix and wanted colour in `crates/desktop/src/views/project.rs`, `crates/desktop/src/views/step.rs`, `crates/desktop/src/views/mixing.rs` and `crates/desktop/src/views/colour.rs`, and for chart and own colour in `crates/desktop/src/views/paint.rs` and `crates/desktop/src/views/refine.rs`. One field when they are the same; screen readers hear both names and colours

**Checkpoint**: commit.

---

## Phase 7: Polish

- [X] T027 [P] Extend `crates/desktop/tests/keyboard.rs`: everything new without the mouse, and the chosen preview and the one with the focus differ
- [X] T028 [P] Extend `crates/desktop/tests/languages.rs`: nothing cut off or left in English in bar, previews and tooltips, also in the artificial language
- [X] T029 [P] Extend `crates/desktop/tests/performance.rs`: a project with eleven pictures shows the first one as soon as before, and moving the pointer over the previews keeps the window answering
- [X] T030 [P] Update `README.md` where it names places of buttons, and add how to see the sheet
- [ ] T031 Run all checks of quickstart.md, "Automatic checks", for `--no-default-features` too, and build with `packaging/mac.sh`
- [ ] T032 Go through quickstart.md, "In the real app", with a copy of the data, in both languages, with the agent's step. Compare the black-and-white screenshots with SC-007
- [ ] T033 (owner) Use the app for a real project, on Windows too, and say whether it looks like one modern app (SC-001) and whether the pictures are found without names (SC-005)

---

## Dependencies & Execution Order

- **Setup → Foundational → US1 → US2 → US3 and US4 → Polish.** T010 holds back everything after it: the sheet is there to change values while that is cheap.
- **US1**: T005 → T006 → T009, T007 → T009, T008 → T009 → T010.
- **US2**: T011 and T012 first. T013 and T014 → T015 → T016. T017, T018, T019 and T020 need T012; T019 needs T013 too. T021 comes last.
- **US3**: T022 → T023 and T024 → T025.
- **US4**: needs T021 only.
- Tasks that name the same file run one after the other, also where they are marked [P]: `foundation.rs`, `project.rs` and the language files.

### Parallel Examples

- **US2**: T017, T018, T019 and T020.
- **Polish**: T027 to T030.

## Implementation Strategy

1. **MVP**: Phases 1 to 3. The owner has the sheet and can change the look before any page does.
2. **US2** page by page. The app works after each task, but old and new pages stand side by side until T021. The owner gets a new version after that.
3. **US3**, then **US4**. Each ends with a working program.
4. Commit after each task or group that belongs together, with formatting, lints and tests passing.
