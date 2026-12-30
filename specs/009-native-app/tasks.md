# Tasks: Native App

**Input**: Design documents from `specs/009-native-app/`

**Prerequisites**: [plan.md](./plan.md), [spec.md](./spec.md), [research.md](./research.md), [data-model.md](./data-model.md), [contracts/desktop.md](./contracts/desktop.md)

**Tests**: included, because the constitution requires tests for GUI logic. Write the tests of a story before its implementation and see them fail first. Where the first version of the code is there already
(`chrome.rs`, `menus.rs`, `dropping.rs`), write the tests from the contract, not from the code, and correct the code where they fail.

**Organization**: grouped by user story, in the order of plan.md, "Delivery Steps". US5 comes right after US2, because it uses the same function; otherwise by priority.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an unfinished task)
- **[Story]**: the user story the task belongs to
- **(owner)**: needs something from the user
- Paths are relative to the repository root. Field rules are cited as `data-model.md` and the field.
- "Screen tests" operate the app without opening a window, on a temporary data folder. They never use the real shelf.
- A task that adds a text to the app adds it to `crates/desktop/texts/en.ftl` and `crates/desktop/texts/ru.ftl`.

---

## Phase 1: Setup

- [X] T001 Make the program build again: add the hidden option `--dock-action` in `crates/paint-helper/src/main.rs` and pass it to `paint_desktop::run`, following contracts/desktop.md, "How the program starts". Then run all checks of quickstart.md, "Automatic checks", and correct what the first version of the code broke in `crates/desktop/src/` and `crates/desktop/tests/`

---

## Phase 2: Foundational

**Purpose**: both kinds of window buttons can be tested on one computer, and the two ways to start stay apart.

- [X] T002 [P] Add to `crates/desktop/tests/common/` a helper that opens the app as `Chrome::Mac`, `Chrome::Windows` or `Chrome::System`, and one that drags files over the window, drops them and drags them out again
- [X] T003 [P] Write tests in `crates/paint-helper/tests/command_line.rs` for contracts/desktop.md, "How the program starts": `paint-helper mcp` answers over stdin and stdout, writes nothing else to stdout, opens no window and ends when stdin closes; the help names `mcp` and `--data-dir`, not `--dock-action`; `--dock-action` with something other than a number is refused

**Checkpoint**: everything passes as before, and the agent's way to start is covered by tests.

---

## Phase 3: User Story 1 - Start it like any other app (Priority: P1) 🎯 MVP

**Goal**: an app with an icon in the Start menu or Applications (FR-001 to FR-005).

**Independent test**: build both packages; start the Mac app from Finder; check the contents of the Windows package.

- [X] T004 [P] [US1] Add the icon and version to the Windows program in `crates/paint-helper/build.rs`, `crates/paint-helper/app.rc` and `crates/paint-helper/Cargo.toml` with `embed-resource`, only for Windows targets, following research.md section 2. Other targets and `--no-default-features` build as before
- [X] T005 [P] [US1] Write `packaging/manifest.py`, following research.md section 1: sets `consoleAllocationPolicy` in the finished program without changing its length, and stops with a reason if the manifest is not found, is there twice or has no room. `packaging/manifest.py --check` fails if the setting, the icon or the version is missing
- [X] T006 [US1] Write `packaging/install.cmd`, following research.md section 3 and `data-model.md`, "Installed files": copies the program for the current user, renames one that is in use and removes the renamed one the next time, adds the Start menu entry, and says what it did or what failed. It never touches the data folder
- [X] T007 [US1] Write `packaging/windows.sh`: builds for `x86_64-pc-windows-gnu`, runs `packaging/manifest.py` on a copy, checks it, and puts the program and `install.cmd` into `target/package/windows/` (needs T004 to T006)
- [X] T008 [P] [US1] Write `packaging/mac.sh` and `packaging/Info.plist`: builds `target/package/Paint Helper.app` with icon, name, version and the languages English and Russian, and signs it for this Mac
- [X] T009 [US1] Run both scripts. Start the Mac app from Finder with an icon in the Dock, and run `paint-helper mcp` from inside the `.app` and list its tools. Read icon, version and manifest back from the Windows program

**Checkpoint**: the app can be installed on both systems. Commit.

---

## Phase 4: User Story 2 - Drop files onto the window (Priority: P1)

**Goal**: files from the system's file window go where a dialog would put them (FR-006 to FR-009).

**Independent test**: at each place, drag a picture and a model folder over the window, compare the message, drop them.

- [X] T010 [P] [US2] Write screen tests in `crates/desktop/tests/dropping.rs` for every cell of contracts/desktop.md, "Dropped or pasted files", with the message before and the result after (SC-004); a model together with pictures; a folder; `.STL` in upper case; dragged out again; a photo while measurements are unsaved; a model while a name or note is being changed and while an area is painted, with nothing lost (FR-008); while a project is created and while a picture of a model is taken
- [X] T011 [US2] Write screen tests in `crates/desktop/tests/dropping.rs` for names of new projects: the folder, the folder above "STL", a single file, a used name with a number, a name at the longest length, a name the user typed already; two pictures at once in an open project, both kept; a file that is no picture and one that cannot be read, with the messages of the dialog; the original files unchanged
- [X] T012 [US2] Correct `crates/desktop/src/dropping.rs`, `crates/desktop/src/outlining.rs` and the handlers in `crates/desktop/src/lib.rs` until T010 and T011 pass. The kind of the files is asked once when they enter, following research.md section 6

**Checkpoint**: a render or model folder dropped on the list of projects starts a project. Commit.

---

## Phase 5: User Story 5 - Paste a picture (Priority: P2)

**Goal**: a copied picture is used like a dropped file (FR-015, FR-016).

**Independent test**: copy a picture in a browser, paste it in the list of projects and in an open project.

- [X] T013 [P] [US5] Write tests in `crates/desktop/tests/work.rs`: PNG, JPEG and WebP bytes are written unchanged, BMP and TIFF become a PNG with the same colours and transparency; the same picture gives the same bytes; damaged bytes give the message for a file that is no picture; the file follows `data-model.md`, "Pasted pictures", and is gone after the app's handler for quitting has run
- [X] T014 [P] [US5] Write screen tests in `crates/desktop/tests/pasting.rs`: a picture and copied files at each place of the table, with the results of dropping; in a text field text goes first and a picture is used if there is no text; a picture that comes with its address as text, inside and outside of a text field; the waiting message while it is read; the same picture again is reported as there already; nothing usable changes nothing; a second picture gets a number
- [X] T015 [US5] Turn a pasted picture into a file in `crates/desktop/src/work.rs`, following research.md section 7, remove its folder in the handler for quitting, with the features `bmp` and `tiff` of `image` in `crates/desktop/Cargo.toml`
- [X] T016 [US5] Paste in `crates/desktop/src/dropping.rs`, `crates/desktop/src/menus.rs` and `crates/desktop/src/lib.rs`: the key, the look at the clipboard before a text field gets "Paste", and the same way as dropped files from there on (needs T012 and T015)

**Checkpoint**: a render from the browser is in a project without saving a file (SC-006). Commit.

---

## Phase 6: User Story 3 - One bar instead of two (Priority: P2)

**Goal**: the top bar is the title bar (FR-010, FR-011).

**Independent test**: move, minimise, maximise, restore and close with the bar, at the smallest width.

- [X] T017 [P] [US3] Write screen tests in `crates/desktop/tests/native.rs` for contracts/desktop.md, "Bar", with all three kinds: room for the Mac's buttons, none in full screen; the Windows buttons at the right end, in the corner also with two rows at 480 points, with their names in both languages; "restore" when maximised; one bar of 60 points when wide enough (SC-005); no control covered at any width; a press on a button of the bar does not move the window; closing with a window button, the menu or a key asks first about unsaved measurements
- [X] T018 [US3] Correct `crates/desktop/src/chrome.rs`, `crates/desktop/src/views/mod.rs` and `crates/desktop/src/lib.rs` until T017 passes
- [X] T019 [US3] Add both kinds of window buttons, wide and at 480 points, and the message while dragging to `crates/desktop/tests/screens.rs`, and look at the pictures in English and Russian

**Checkpoint**: one bar on Windows and Mac. Commit.

---

## Phase 7: User Story 4 - Go straight to a project (Priority: P2)

**Goal**: projects at the icon, and a menu bar on the Mac (FR-012, FR-013).

**Independent test**: with three projects, choose each from the icon and from the menu bar.

- [X] T020 [P] [US4] Write tests in `crates/desktop/tests/memory.rs` for `data-model.md`, `desktop.json`, `recent` and `version`: at most 8, left out if empty, other values kept, a file without it is read
- [X] T021 [P] [US4] Write screen tests in `crates/desktop/tests/native.rs`: the projects in the order of FR-012; written only when they change; on Windows neither the icon's list nor `recent` changes with another data folder, on a Mac both follow the open one; `--dock-action` opens the remembered project also after the agent changed the order; a number that is not there is ignored; a deleted project gives today's message; the entries of contracts/desktop.md, "Menu bar (Mac)" and "Keys", in both languages and after a change of language; Undo and Paste go to a focused text field; an entry that leaves "Refine colours" asks first
- [X] T022 [US4] Correct `crates/desktop/src/menus.rs` and `crates/desktop/src/lib.rs` until T021 passes, and `crates/desktop/src/memory.rs` until T020 passes. `run` in `crates/desktop/src/lib.rs` learns from `crates/paint-helper/src/main.rs` whether the data folder is the usual one, following `data-model.md`, `desktop.json`, `recent` and `version`

**Checkpoint**: another project opens with 2 clicks (SC-003). Commit.

---

## Phase 8: User Story 6 - Get to the files of a project (Priority: P3)

**Goal**: the folder of a project opens in the system's file window (FR-017).

**Independent test**: press "Show in folder" while editing a project.

- [X] T023 [US6] Write a screen test in `crates/desktop/tests/settings.rs` for, then add, the button "Show in folder" in `crates/desktop/src/views/settings.rs`. It shows `project.json` in its folder, and nothing is saved or asked

**Checkpoint**: commit.

---

## Phase 9: User Story 7 - Right-click (Priority: P3)

**Goal**: the actions of a project and an area under the right mouse button (FR-018). Left out if it needs more than the two lists and existing actions; then say so in the spec and tell the owner.

**Independent test**: right-click a project in the list and an area in an open project.

- [X] T024 [US7] Write screen tests in `crates/desktop/tests/native.rs` for, then add, the menus of contracts/desktop.md, "Right-click", with `NativeMenu` in `crates/desktop/src/menus.rs`, `crates/desktop/src/views/projects.rs` and `crates/desktop/src/views/project.rs`: the same results as the buttons, no "Remove" for areas, and the entries in both languages

**Checkpoint**: commit.

---

## Phase 10: Polish

- [X] T025 [P] Extend `crates/desktop/tests/languages.rs`, `crates/desktop/tests/words.rs` and `crates/desktop/tests/look.rs` to the new texts and parts: nothing cut off or left in English, contrast of the message and the window buttons, sizes of contracts/desktop.md
- [X] T026 [P] Write a screen test in `crates/desktop/tests/keyboard.rs` that reaches everything new without the mouse (FR-014), and check that every drop has a button beside it
- [X] T027 [P] Add to `crates/desktop/tests/performance.rs`: the message in the first frame after files enter, and a pasted picture of 3840 × 2160 accepted within 1 second while the window keeps answering
- [X] T028 [P] Update `README.md`: both packages, installing and updating, the two ways to start, `claude mcp add` for an installed program, the warning of Windows about an unknown publisher, and rebuilding everywhere, because an older program resets the language and the window size
- [X] T029 Try the `driver` of `gpui-kit` as a feature that is off by default in `crates/desktop/Cargo.toml`, following research.md section 10. Leave it out if it does not fit; it is never in a release
- [X] T030 Run all checks of quickstart.md, "Automatic checks", and the Linux and Windows builds as `README.md` describes them
- [ ] T031 Build both packages and go through quickstart.md, "On the Mac", with a copy of the data in a separate folder, in English and Russian, with the agent's step, and correct what is found
  Done in the real window: start, areas, right-click menu, both languages, a picture from the agent. Open, by hand: moving and full screen, real dragging and pasting, Dock, Finder
- [X] T032 Build `target/release/paint-helper` with `cargo build --release`, and check that the agent's tools answer as before (SC-007)
- [ ] T033 (owner) Go through quickstart.md, "On Windows", with the package in `target/package/windows/`: first the agent's access from Windows and WSL

---

## Dependencies & Execution Order

- **Setup → Foundational → stories → Polish.** T001 comes first, because the program does not build without it. It has `--dock-action` from then on, because the app offers projects at the icon as soon as it runs.
- **US1**: T004, T005 and T006 → T007 → T009. T008 → T009.
- **US2**: T002 → T010 → T011 → T012.
- **US5**: needs US2. T013 → T015, T014 → T016.
- **US3**: needs T002 only. T017 → T018 → T019.
- **US4**: needs T002 only. T020 and T021 → T022. The part of T021 about "Paste" needs US5.
- **US6** and **US7** stand alone; "Show in folder" in the menu of US7 needs US6.
- Tasks that name the same file run one after the other, also where they are marked [P]: `native.rs` in T017, T021 and T024, and the language files.

### Parallel Examples

- **Foundational**: T002 and T003.
- **US1**: T004, T005 and T008.
- **US5**: T013 and T014.
- **US4**: T020 and T021.
- **Polish**: T025 to T028.

## Implementation Strategy

1. **MVP**: Phases 1 to 3. The app is installed and started like any other; the owner can do the first steps of T033 already then.
2. **US2 and US5**, then **US3**, **US4**, **US6**, **US7**. Each ends with a working program.
3. Commit after each task or group that belongs together, with formatting, lints and tests passing.
