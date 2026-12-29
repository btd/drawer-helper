# Tasks: Measure Paint Colours from Swatch Photos

**Input**: Design documents from `specs/002-measure-swatch-colours/`

**Prerequisites**: [plan.md](./plan.md), [spec.md](./spec.md), [research.md](./research.md),
[data-model.md](./data-model.md), [contracts/mcp-tools.md](./contracts/mcp-tools.md)

**Tests**: included, because the constitution requires tests for every MCP tool outcome. Write a story's tests
before its implementation and see them fail first.

**Organization**: grouped by user story, in the priority order of the spec.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an unfinished task)
- **[Story]**: the user story the task belongs to
- **(owner)**: needs something from the user
- Paths are relative to the repository root. Field rules are cited as `data-model.md`, `Entity.field`.

---

## Phase 1: Setup

- [ ] T001 Add `image` 0.25 (no default features; `jpeg`, `png`, `webp`) and `sha2` 0.11 to `Cargo.toml` and `crates/core/Cargo.toml`, and check that all three systems in `rust-toolchain.toml` still build

---

## Phase 2: Foundational

**Purpose**: safe saving for a second file, and a place for photo colours in every answer. All stories need these.

- [ ] T002 Move locking, change check and atomic saving from `crates/core/src/shelf.rs` to `crates/core/src/file.rs` so that both data files use them with the one lock `shelf.lock`; behaviour and error texts for `shelf.json` stay the same, and the existing tests in `crates/core/tests/shelf_edit.rs` pass unchanged
- [ ] T003 (owner) Confirm the format of `swatches.json` in `specs/002-measure-swatch-colours/data-model.md` and the tools in `specs/002-measure-swatch-colours/contracts/mcp-tools.md`. No later task starts before this
- [ ] T004 [P] Write tests in `crates/core/tests/swatches.rs` for reading `swatches.json`: missing file, valid file, wrong version, unknown field, and one invalid case for each rule of area (except the pixel size, which needs the photo), photo, reference and reading in data-model.md, each error naming file, photo and entry
- [ ] T005 Implement the file format in `crates/core/src/swatches.rs`, following `data-model.md`, `SwatchesFile.version`, `SwatchesFile.photos`, `Photo.id`, `Photo.file`, `Photo.added`, `Photo.references`, `Photo.readings`, `Reference.paint`, `Reference.colour`, `Reference.label`, `Reference.estimated`, `Reference.area`, `Reference.raw`, `Reading.vendor`, `Reading.code`, `Reading.area` and `Reading.raw`

**Checkpoint**: both files can be read and saved safely; nothing has changed for the user.

---

## Phase 3: User Story 1 - Get measured colours from one photo (Priority: P1) 🎯 MVP

**Goal**: one photo and one confirmation give measured colours that recipes use.

**Independent Test**: measure a photo with known codes and a reference, save it, and ask for a recipe. It uses
the photo colours; chart colours and ownership are unchanged.

### Tests for User Story 1

- [ ] T006 [US1] Write a helper in `crates/core/tests/common/mod.rs` that makes test photos: tiles and references of given colours, constant or evenly changing light, colour cast, dust, streaks, overexposure, and a stored rotation
- [ ] T007 [P] [US1] Write tests in `crates/core/tests/photo.rs`: SC-002 with one reference and with four under changing light, two neighbouring references not stretched over the card, darker and brighter photos corrected to closer colours, dust on 5% of a tile changing its colour by less than delta E00 1, an area whose inner part is just below and just at the pixel limit, rotation applied, every limit in research.md section 2 just below and above, and unsupported, damaged and missing files
- [ ] T008 [P] [US1] Add tests to `crates/core/tests/swatches.rs`: saving a photo, the same photo saved twice counting once, a corrected code moving the reading to the right paint, a tile that is also the reference refused, two tiles of one paint averaged, a hand-given colour winning, chart colour and ownership unchanged, and a failed save leaving both files intact
- [ ] T009 [P] [US1] Add tests to `crates/core/tests/render.rs`: outline and code for every tile in the check picture, crop and width limit, measured next to chart colour in the sheet, unsure tiles marked, and a tile without a chart colour
- [ ] T010 [US1] Add tests for `swatch_measure` and `swatch_save` to `crates/paint-helper/tests/mcp.rs`: every outcome, warning and error of these two tools in contracts/mcp-tools.md, including `removed` and an unknown code, but without `saved_before` (T020) and the last reference in the "no reference" error (T024); both images, nothing written by `swatch_measure`, the photo file unchanged and not copied, and a saved colour used by the next `recipe_find` as "photo colour" with the purchase reminder kept

### Implementation for User Story 1

- [ ] T011 [P] [US1] Implement opening and sampling in `crates/core/src/photo.rs`: rotation, profile warning, content id, inner area, middle-half mean and quality checks with named limits, following research.md sections 2, 3, 6 and 7 and the rules of Area in `data-model.md`
- [ ] T012 [US1] Implement light correction in `crates/core/src/photo.rs` following research.md section 1, keeping results in CIELAB without rounding
- [ ] T013 [US1] Implement in `crates/core/src/swatches.rs` the true colour of a reference and the photo colour of a paint for one photo (data-model.md, "True colour of a paint reference" and "Calculated values"), and saving a photo, where saving it again replaces everything saved from it
- [ ] T014 [US1] Add photo colours to `crates/core/src/catalogue.rs` and `crates/core/src/shelf.rs`, following `data-model.md`, `ResolvedPaint.measured_colour`, `ResolvedPaint.colour_used` and `ResolvedPaint.photos`; in `crates/core/src/advice.rs` keep results `estimated` while a photo colour is used
- [ ] T015 [P] [US1] Implement the check picture and the colour sheet in `crates/core/src/render.rs`, following research.md section 8
- [ ] T016 [US1] Add `swatch_measure` and `swatch_save`, including `removed`, to `crates/paint-helper/src/mcp.rs` and their texts to `crates/paint-helper/src/text.rs`, following `data-model.md`, `Tile result.outcome`, `Tile result.paint`, `Tile result.colour`, `Tile result.chart_delta_e` and `Tile result.warnings`, and change the recipe texts to "photo colour" and "Based on chart or photo colours"
- [ ] T017 [US1] Write the skill `plugin/skills/measure-swatches/SKILL.md`: find tiles and codes, check codes with `paint_search`, agree on the reference with the user and never assume one, call `swatch_measure`, show both images, ask once, then call `swatch_save`; send corrected photos completely, and convert paths with `wslpath -w` when a Windows program runs in WSL. Check it with `claude plugin validate plugin`
- [ ] T018 [US1] Measure the user's example card with the finished tools on a separate data folder, look at both images, fix unreadable outlines, labels or colours in `crates/core/src/render.rs`, compare with research.md section 1, and show both images to the user

**Checkpoint**: the user can replace chart colours with measured ones.

---

## Phase 4: User Story 2 - Improve colours by adding photos (Priority: P2)

**Goal**: every further photo adds a reading, and one bad photo has little effect.

**Independent Test**: save three photos of one paint, one clearly off. The colour stays near the two that agree,
and the odd reading is named.

### Tests for User Story 2

- [ ] T019 [P] [US2] Add tests to `crates/core/tests/swatches.rs`: SC-004, one to four readings, the same result in any order, and a reading just below and above the odd limit
- [ ] T020 [US2] Add tests to `crates/paint-helper/tests/mcp.rs`: `saved_before`, before and after colours for a second photo, and an odd reading named in the text

### Implementation for User Story 2

- [ ] T021 [US2] Implement combining over several photos, spread and odd readings in `crates/core/src/swatches.rs`, following research.md section 5
- [ ] T022 [US2] Report `saved_before`, number of photos, odd readings and the three largest changes in `crates/paint-helper/src/mcp.rs` and `crates/paint-helper/src/text.rs`

**Checkpoint**: colours improve with each photo.

---

## Phase 5: User Story 3 - See and undo what was measured (Priority: P3)

**Goal**: the user can see where a colour comes from and remove a bad reading or photo.

**Independent Test**: save two photos and remove one. Every paint has exactly the colour it would have from the
other alone.

### Tests for User Story 3

- [ ] T023 [P] [US3] Add tests to `crates/core/tests/swatches.rs`: SC-006, removing one reading, removing the last reading of a photo, and going back to the chart colour
- [ ] T024 [US3] Add tests for `swatch_list` and `swatch_remove` to `crates/paint-helper/tests/mcp.rs`: by paint, by photo id, by first characters, by file name, several matches, not found, empty list, `input`, `last_references`, and the last reference named in the "no reference" error of `swatch_measure`

### Implementation for User Story 3

- [ ] T025 [US3] Implement listing and removing in `crates/core/src/swatches.rs`
- [ ] T026 [US3] Add `swatch_list` and `swatch_remove` to `crates/paint-helper/src/mcp.rs` and `crates/paint-helper/src/text.rs`, and name the last reference in the "no reference" error
- [ ] T027 [US3] Extend `plugin/skills/measure-swatches/SKILL.md`: propose the reference from `last_references`, compare date and tiles with `swatch_list` before saving so that a copy compressed again is noticed, and answer questions about readings and remove them with `swatch_list` and `swatch_remove`. Check it with `claude plugin validate plugin`

**Checkpoint**: nothing that was saved is hidden or permanent.

---

## Phase 6: User Story 4 - Correct mistakes later (Priority: P4)

**Goal**: a better reference colour or a corrected code takes effect without measuring everything again.

**Independent Test**: save readings, then set another colour for the reference paint. The paints measured against
it change without a photo being sent.

### Tests for User Story 4

- [ ] T028 [P] [US4] Add tests to `crates/core/tests/swatches.rs`: a lighter reference makes its paints lighter, a reference measured with a grey card, two paints used as reference for each other, and a reference that loses its colour or neutrality
- [ ] T029 [US4] Add tests to `crates/paint-helper/tests/mcp.rs`: `also_changed` in `shelf_update`, a correction sent with `input` from `swatch_list`, and left-out readings with a message in `swatch_list`

### Implementation for User Story 4

- [ ] T030 [US4] Complete the reference rules in `crates/core/src/swatches.rs`, including readings left out because of their reference
- [ ] T031 [US4] Return `also_changed` from `shelf_update` in `crates/paint-helper/src/mcp.rs` and `crates/paint-helper/src/text.rs`
- [ ] T032 [US4] Extend `plugin/skills/measure-swatches/SKILL.md` with corrections: take `input` from `swatch_list`, change the wrong code, area or reference and send the whole photo with `swatch_save`; set a better reference colour with `shelf_update`. Check it with `claude plugin validate plugin`

**Checkpoint**: all four stories work.

---

## Phase 7: Polish & Cross-Cutting Concerns

- [ ] T033 Add a speed test for a 12-megapixel photo with 20 tiles and both images to `crates/core/tests/performance.rs` (SC-003)
- [ ] T034 [P] Update `README.md` with measuring swatches, tips for photos and `swatches.json`, and the changed values in `specs/001-find-paint-recipe/contracts/mcp-tools.md`
- [ ] T035 Run all checks in `specs/002-measure-swatch-colours/quickstart.md` section 1
- [ ] T036 Build for all three systems from `Cargo.toml`, run `cargo install --path crates/paint-helper --locked`, and add the four tools to "Check on Windows and WSL" in `specs/001-find-paint-recipe/quickstart.md`
- [ ] T037 Walk through every row of `specs/002-measure-swatch-colours/quickstart.md` section 2 with an agent on a separate data folder, compare it with the UX in spec.md and fix differences
- [ ] T038 (owner) Measure the first card for the real shelf with the skill in `plugin/skills/measure-swatches/SKILL.md`: the user sends the photo and confirms the result

---

## Dependencies & Execution Order

```text
Setup → Foundational → US1 → US2 → US3 → US4 → Polish
```

- **US1** needs only the foundation and is useful alone.
- **US2** and **US3** need US1. They are independent of each other in behaviour, but change the same files, so they
  run one after another.
- **US4** needs US1 and US3, because corrections start from the `input` of `swatch_list`.
- The owner's confirmation (T003) comes before every later task.
- Tasks that edit `SKILL.md`, `swatches.rs`, `photo.rs`, `mcp.rs`, `text.rs` or the same test file run one after another.
- T017 needs T016. T018 needs T015 and T016. T038 needs T036 and the user.

### Parallel Examples

- **US1**: T007, T008 and T009 together after T006; T011 and T015 together
- **US2 to US4**: core tests and MCP tests are in separate files (T019 with T020, T023 with T024, T028 with T029, by different people or agents)

---

## Implementation Strategy

1. **MVP**: Setup, Foundational and US1. The user can then measure the existing cards.
2. **US2** before many photos are added, then **US3** and **US4**.
3. Limits in research.md are starting values. They are adjusted when real photos show the need.
