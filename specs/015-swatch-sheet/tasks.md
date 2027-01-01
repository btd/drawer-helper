# Tasks: Printable Swatch Sheet

**Input**: Design documents from `specs/015-swatch-sheet/`

**Prerequisites**: [plan.md](./plan.md), [spec.md](./spec.md), [research.md](./research.md), [data-model.md](./data-model.md), [contracts/mcp-tools.md](./contracts/mcp-tools.md), [contracts/desktop.md](./contracts/desktop.md)

**Tests**: included, because the constitution requires them. Write the tests of a task first and see them fail.

**Organization**: grouped by user story, in the order of spec.md. The constitution asks for the agent's access before the app, so the tool for an outcome comes in the story of that outcome, before its page. Story 3 then holds only what spans them.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an unfinished task)
- **[Story]**: the user story the task belongs to
- **(owner)**: needs something from the user
- Paths are relative to the repository root. "Screen tests" operate the app without opening a window, on a temporary data folder.
- A task that adds a text to the app adds it to `crates/desktop/texts/en.ftl` and `crates/desktop/texts/ru.ftl`, as in contracts/desktop.md, "Texts".
- Never write to the real data folder. Use `--data-dir` or a copy. Photos in tests are generated.

---

## Phase 1: Setup

- [X] T001 Add `rqrr` 0.12 without default features, `qrcodegen` 1.8 and `flate2` to `Cargo.toml` and `crates/core/Cargo.toml`, and check that `cargo tree -d` names no second version of `image` or `resvg`, and that the licences of the new libraries are accepted by the list that the release uses

---

## Phase 2: Foundational

- [X] T002 Write tests in `crates/core/tests/sheet.rs` for, then add `crates/core/src/sheet.rs` and `crates/core/src/sheet/code.rs`: writing and reading data-model.md, "SheetCode", with all its rules; every paint of the catalogue in random orders, mixed makers, a maker with other letters than Latin, codes of different lengths; a newer version and a damaged text give their problem; 32 Game Color paints need at most 149 characters (FR-005) (needs T001)

**Checkpoint**: the program works as before. Commit.

---

## Phase 3: User Story 1 - Print a sheet (Priority: P1) 🎯 MVP

**Goal**: a PDF with a box for each chosen paint and four for the primer (FR-001 to FR-005).

**Independent test**: make a sheet with a copy of the owner's data. It has Night Blue, Black, Dead White and four places for 74.601.

- [X] T003 [US1] Write tests in `crates/core/tests/sheet.rs` for, then add to `crates/core/src/sheet.rs`, the choice of paints: data-model.md `SwatchSheet.primer` and `SwatchSheet.paints` with their rules and defaults, and `SwatchSheet.note`; a paint that is not owned or given twice, and no grey primer, with the reason for each owned primer that does not fit (FR-001, FR-004). Problems in `crates/core/src/message.rs`, with their texts in `crates/core/tests/messages.txt` (needs T002)
- [X] T004 [US1] Write tests in `crates/core/tests/sheet.rs` for, then add to `crates/core/src/sheet.rs` and `crates/core/src/render.rs`, the pages as images with 300 dots per inch: the layout of research.md section 7 as named constants in one place, the name below the box, and maker and code below the name, each in one line (a smaller text if needed), also for the longest name of the catalogue, nothing inside a box, 33 paints on two pages, each with its own code and primer places, and the code readable in the image (FR-002, FR-003) (needs T003)
- [X] T005 [US1] Write tests in `crates/core/tests/sheet.rs` for, then add to `crates/core/src/render.rs` and `crates/core/src/sheet.rs`, the PDF (research.md section 3) and saving it (research.md section 4): A4, one grey image for each page that is the same as the preview, correct offsets in the table of the file, a second sheet on the same day does not replace the first. Open one with Preview and check it with `qpdf --check` or another reader, if one is installed (needs T004)
- [X] T006 [US1] Write tests in `crates/paint-helper/tests/mcp.rs` for, then add the tool `swatch_sheet` to `crates/paint-helper/src/mcp.rs` and its text to `crates/paint-helper/src/text.rs`, with every default and error of contracts/mcp-tools.md, "New" (needs T005)
- [X] T007 [US1] Write screen tests in `crates/desktop/tests/swatch_sheet.rs` for, then add `crates/desktop/src/state/swatch_sheet.rs`, `crates/desktop/src/views/swatch_sheet.rs`, the button in `crates/desktop/src/views/shelf.rs`, the place and the work in `crates/desktop/src/state.rs` and `crates/desktop/src/work.rs` (which keeps only the names of the paints worth a swatch today, and needs the paints), and "Open" in `crates/desktop/src/system.rs`, as in contracts/desktop.md, "Page "Swatch sheet"": two presses to the file (SC-001), the page follows a choice at once, several pages, no paint chosen, no grey primer, a narrow window, the choice stays, switched off types are not shown, and a change of the shelf by the agent is taken over (needs T006)

**Checkpoint**: a sheet can be printed. Its photo can be measured as today. Commit after each task.

---

## Phase 4: User Story 2 - Measure the sheet from one photo (Priority: P1)

**Goal**: all boxes are found and measured without a click (FR-006 to FR-011).

**Independent test**: a generated photo of a sheet gives the colours that were put into it.

- [X] T008 [US2] Add `crates/core/tests/common/photo_of.rs`, which turns pages of T004 into photos: colours in the boxes, empty boxes, rotation, tilt, size, bent paper, slope and warmth of the light, blur, noise, JPEG, a table with a pattern, glare on a place, a covered disc, several sheets in one photo. Each is made from a number, so that it is the same in every run. Start from the prototype in research.md section 1 (needs T004)
- [X] T009 [US2] Write tests in `crates/core/tests/sheet.rs` for, then add `crates/core/src/sheet/find.rs`: the code with the repeated attempts of research.md section 2, the discs, and data-model.md `FoundSheet.primer` and the areas of `FoundSheet.boxes` (research.md section 5). 12 photos in each run, all 50 in an ignored test, with the limits of SC-003. Test also whether the four discs without a readable code tell a sheet, in blurred photos and in photos without a sheet. Photos at 12 megapixels within the limits of FR-006. Run the 50 on several threads (needs T008)
- [X] T010 [US2] Write tests in `crates/core/tests/sheet.rs` for, then add to `crates/core/src/sheet.rs`, whether a box is painted: data-model.md `FoundSheet.boxes` `state` by the table of research.md section 6, for light and dark paints, a wash, a paint without a known colour, uneven light, and unpainted primer places (FR-009) (needs T009)
- [X] T011 [US2] Write tests in `crates/core/tests/sheet.rs` and `crates/core/tests/swatches.rs` for, then add measuring and saving a sheet to `crates/core/src/measure.rs` and `crates/core/src/swatches.rs`: own references instead of the primer places, paints to leave out, paints that are painted, primer places that are shiny or dark are left out as long as one remains, a known paint that is not on the shelf is saved as today, an unknown one is shown and not saved, a corrected primer changes the colours as today, the saved file has the form of today (FR-007, FR-008, FR-010, FR-011). SC-004 on the photos of T009 (needs T010)
- [X] T012 [US2] Write tests in `crates/paint-helper/tests/mcp.rs` for, then change `swatch_measure` and `swatch_save` in `crates/paint-helper/src/mcp.rs` and their texts in `crates/paint-helper/src/text.rs`, as in contracts/mcp-tools.md, "Changed": no areas and no codes, `leave_out`, `painted`, `is_painted`, a photo that was saved before, the returned tiles can be sent to `swatch_save` with another paint for a box, and both tools as today with tiles (needs T011)
- [ ] T013 [US2] Write screen tests in `crates/desktop/tests/refine.rs` and `crates/desktop/tests/dropping.rs` for, then change `crates/desktop/src/work.rs`, `crates/desktop/src/state/refine.rs`, `crates/desktop/src/refining.rs` and `crates/desktop/src/views/refine.rs`, as in contracts/desktop.md, "Page for refining": one press from the photo to saved colours (SC-002), "Is this painted?", "Not painted", leaving out a box and bringing it back by pressing it, measuring an empty one in the same way, changing its paint, a file that is saved already, only one paint is refined, a dropped photo, the question before leaving (needs T012, T007)

**Checkpoint**: the request is done. Commit after each task.

---

## Phase 5: User Story 4 - Know when a photo is not good enough (Priority: P2)

**Goal**: a sentence that says what to do (FR-012). Before story 3, because both clients have to say it.

**Independent test**: photos with a covered disc, glare, strongly uneven light and two sheets.

- [ ] T014 [US4] Write tests in `crates/core/tests/sheet.rs` for, then complete the problems of data-model.md, "SheetProblem", in `crates/core/src/sheet/find.rs`, `crates/core/src/measure.rs` and `crates/core/src/message.rs`: each gives no areas, and `Unreadable` also for discs without a code; glare on one box leaves out only that box; the warning for strongly uneven light is there (needs T011)
- [ ] T015 [US4] Write tests in `crates/paint-helper/tests/mcp.rs` and screen tests in `crates/desktop/tests/refine.rs` for, then show the problems in `crates/paint-helper/src/mcp.rs`, `crates/desktop/src/words.rs` and `crates/desktop/src/views/refine.rs`: the photo stays open and can be measured by clicking, a photo without a code has no message in the app, and the boxes of a sheet without primer wait for something neutral (needs T014, T013)

**Checkpoint**: commit after each task.

---

## Phase 6: User Story 3 - The same through the agent (Priority: P1)

**Independent test**: make the same sheet and measure the same photo in both clients, and compare.

- [ ] T016 [US3] Cover every line of contracts/mcp-tools.md, "Parity", in `crates/paint-helper/tests/parity.rs`: same pages, boxes, colours and saved file (SC-006) (needs T015)
- [ ] T017 [P] [US3] Change the instructions of the server in `crates/paint-helper/src/mcp.rs` and `plugin/skills/measure-swatches/SKILL.md`, following contracts/mcp-tools.md, "Instructions of the agent" (FR-013) (needs T012)

**Checkpoint**: commit after each task.

---

## Phase 7: Polish

- [ ] T018 [P] Extend `crates/core/tests/performance.rs`: a photo of 12 megapixels with a sheet is measured within 5 s (SC-005), and the search adds less than 1 s to a photo without one
- [ ] T019 [P] Extend `crates/desktop/tests/keyboard.rs` and `crates/desktop/tests/languages.rs`: everything new without the mouse; nothing cut off or left in English at every width
- [ ] T020 [P] Add the page for the sheet, and a measured sheet with a question, to `crates/desktop/tests/screens.rs`, and look at them at 480, 700, 1100 and 1440 in both languages
- [ ] T021 [P] Update `README.md`: how to make, paint and photograph a sheet, and what the agent can be asked
- [ ] T022 Run all checks of quickstart.md, "Automatic", with the ignored ones, for `--no-default-features` too, and build with `packaging/mac.sh` (needs T016 to T021)
- [ ] T023 Go through quickstart.md, "In the app" and "With the agent", with a copy of the data, in both languages, and compare with spec.md, "User Experience" (needs T022)
- [ ] T024 (owner) Print a sheet, paint it, take one photo with the phone, and open it. All painted boxes have the right paint (SC-007). Adjust the limit for empty boxes in `crates/core/src/sheet.rs` if an answer is wrong (needs T023)

---

## Dependencies & Execution Order

- **Setup → Foundational → US1 → US2 → US4 → US3 → Polish.**
- **US1**: T003 → T004 → T005 → T006 → T007.
- **US2**: T008 → T009 → T010 → T011 → T012 → T013. T008 needs only T004.
- **US4**: T014 → T015.
- **US3**: T016 after everything else; T017 after T012.
- Tasks that name the same file run one after the other, also where they are marked [P].

### Parallel Examples

- **US1 and US2**: T008 beside T005 to T007. T009 beside T006 and T007.
- **US2 and US4**: T013 beside T014.
- **Polish**: T018 to T021.

## Implementation Strategy

1. **MVP**: Phases 1 to 3. The sheet can be printed and painted, and its photo is measured as today.
2. Phase 4 saves the clicks. Its first task builds the photos that all later checks use.
3. Each phase ends with a working program in which the agent can do at least what the app can.
4. Commit after each task or group that belongs together, with formatting, lints and tests passing.
