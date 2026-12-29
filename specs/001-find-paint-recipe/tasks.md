# Tasks: Find a Paint Recipe

**Input**: Design documents from `specs/001-find-paint-recipe/`

**Prerequisites**: [plan.md](./plan.md), [spec.md](./spec.md), [research.md](./research.md),
[data-model.md](./data-model.md), [contracts/mcp-tools.md](./contracts/mcp-tools.md)

**Tests**: included, because the constitution requires automated tests for the recipe rules and for every
MCP tool. Write a story's tests before its implementation and see them fail first.

**Organization**: grouped by user story, in the priority order of the spec.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an unfinished task)
- **[Story]**: the user story the task belongs to
- **(owner)**: needs something from the user
- Paths are relative to the repository root. Field rules are cited as `data-model.md`, `Entity.field`.

---

## Phase 1: Setup

**Purpose**: a minimal server that runs on macOS and builds for Linux and Windows.

- [X] T001 Create `rust-toolchain.toml` (Rust 1.101.0, `rustfmt`, `clippy`, the three targets in research.md section 9), `.gitignore` for `target/` and `data/sources/`, and the workspace `Cargo.toml` with edition 2024 and the dependency versions in plan.md
- [X] T002 [P] Create the core crate in `crates/core/Cargo.toml` (package `paint-core`) and `crates/core/src/lib.rs`, without any MCP or GUI dependency
- [X] T003 [P] Create the executable crate in `crates/paint-helper/Cargo.toml`, with `crates/paint-helper/src/lib.rs` exposing the server so tests can run it in process, and `crates/paint-helper/src/main.rs` with `paint-helper mcp [--data-dir <path>]` and logs on stderr only
- [X] T004 Add an MCP server without tools over stdio in `crates/paint-helper/src/mcp.rs`, and a test in `crates/paint-helper/tests/mcp.rs` that connects an `rmcp` client over `tokio::io::duplex` and completes the handshake
- [X] T005 On macOS, build release executables for macOS, `x86_64-unknown-linux-musl` (linker `rust-lld`, set in `.cargo/config.toml`) and, after installing `mingw-w64`, `x86_64-pc-windows-gnu`; correct the Setup section of `specs/001-find-paint-recipe/quickstart.md` if a step differs
- [X] T006 Complete the section "Check on Windows and WSL" in `specs/001-find-paint-recipe/quickstart.md` so that a separate agent on Windows can follow it without other context

**Checkpoint**: the executable answers an MCP handshake on macOS, and Linux and Windows executables exist.

---

## Phase 2: Foundational

**Purpose**: colours, catalogue and reading the shelf. Every story needs these.

- [X] T007 [P] Write colour tests in `crates/core/tests/colour.rs`: every accepted form, invalid values, unchanged stored form, equal CIELAB for the same colour in different forms, and CIEDE2000 reference pairs
- [X] T008 Implement `Colour` in `crates/core/src/colour.rs`: parsing, serialising in the given form, CIELAB conversion, delta E00 and the outside-sRGB check, following `data-model.md`, `Colour.hex`, `Colour.rgb` and `Colour.lab`
- [X] T009 Write the import in `crates/core/examples/import_catalogue.rs`: download both sources at the commits in research.md section 1 to `data/sources/`, then let the import read them, join them by code, repair the broken names and write sorted JSON, following `data-model.md`, `Catalogue paint.vendor`, `Catalogue paint.code`, `Catalogue paint.name`, `Catalogue paint.range`, `Catalogue paint.product_type`, `Catalogue paint.chart_colour` and `Catalogue paint.discontinued`
- [X] T010 Run the import to create `data/catalogue/vallejo.json`; compare its counts with research.md section 1 and list every paint without a colour
- [X] T011 [P] Write catalogue tests in `crates/core/tests/catalogue.rs`: unique vendor and code, every product type that the mapping in data-model.md can produce is present, all 80 current standard Game Color paints have a colour, and lookup by code, by name, ambiguous and unknown
- [X] T012 Implement the built-in catalogue in `crates/core/src/catalogue.rs`: load, look up a `PaintRef` as one match, several matches or none, and return the closest matches for an unknown paint
- [X] T013 [P] Write shelf reading tests in `crates/core/tests/shelf_read.rs`: missing file, valid file, missing or unknown version, unknown field, invalid value, duplicate paint, and measured colour winning over chart colour
- [X] T014 Implement shelf reading and the resolved paint in `crates/core/src/shelf.rs`, with errors naming the file and entry, following `data-model.md`, `Shelf.version`, `Shelf.vendor`, `Shelf.code`, `Shelf.owned`, `Shelf.measured_colour` and `Shelf.details`; use `~/paint-helper/shelf.json` unless a data folder is given

**Checkpoint**: catalogue and a hand-written shelf file can be read and combined.

---

## Phase 3: User Story 1 - Get a recipe from my own paints (Priority: P1) 🎯 MVP

**Goal**: ask for one colour and get a whole-drop recipe from owned paints, with its error.

**Independent Test**: with a hand-written `shelf.json` of known paints, ask for a colour. The recipe uses
only owned matte or satin paints, follows the drop rules and reports predicted colour and error.

### Tests for User Story 1

- [X] T015 [P] [US1] Write mixer tests in `crates/core/tests/mixer.rs`: the reference mix in research.md section 3, a single paint returns its own colour, blue and yellow give green, and ingredient order does not matter
- [X] T016 [P] [US1] Write recipe rule tests in `crates/core/tests/solver.rs`: ownership and product type filtering, drop and paint limits, lowest terms, ties, a 3-paint gain just below and at the margin, a simpler recipe with a worse verdict not recommended (errors 3.0 and 1.5), exact owned colour gives one paint, including two owned paints with the same colour (SC-005), and repeated runs give the same result
- [X] T017 [P] [US1] Write a check in `crates/core/tests/exhaustive.rs` over at least 50 fixed colours: compare with a separate brute-force search (SC-004), check the rules (SC-003) and compare hex, RGB and CIELAB input (SC-008)
- [X] T018 [US1] Add `recipe_find` tests for one target to `crates/paint-helper/tests/mcp.rs`: colour target, paint target, empty shelf, no mixable paints, only one mixable paint, owned paint without a colour, target paint without a colour, unreadable colour, and a shelf file edited between two calls

### Implementation for User Story 1

- [X] T019 [P] [US1] Implement the `PigmentMixer` trait and the 38-band Kubelka-Munk model in `crates/core/src/mixer.rs`, following research.md section 3 and keeping results in XYZ or CIELAB
- [X] T020 [US1] Implement the search in `crates/core/src/solver.rs`: calculate each mix once, compare it with all given targets, then choose the recommended recipe and alternatives with `THIRD_PAINT_MARGIN`, following `data-model.md`, `Recipe.ingredients`, `Recipe.total drops`, `Recipe.predicted` and `Recipe.delta_e`
- [X] T021 [US1] Implement the verdict and confidence in `crates/core/src/advice.rs` with named limits, following `data-model.md`, `Target result.verdict` and `Target result.confidence`
- [X] T022 [US1] Add `recipe_find` for one target to `crates/paint-helper/src/mcp.rs`: text and structured result as in contracts/mcp-tools.md, colour used per paint, paints left out, excluded product types, dry-swatch reminder and errors with a fix; until later stories, leave out advice and shopping list, reject more than one target, and explain that an unmixable target paint cannot be mixed

**Checkpoint**: usable on its own with a shelf file edited by hand.

---

## Phase 4: User Story 2 - Keep my shelf up to date (Priority: P2)

**Goal**: add, correct, use up and list paints through the agent.

**Independent Test**: from an empty shelf, add paints by code and by name, mark one as used up, and check
that the list shows exactly the expected paints.

### Tests for User Story 2

- [X] T023 [P] [US2] Write shelf editing tests in `crates/core/tests/shelf_edit.rs`: used up and owned again keeps details, setting and removing a measured colour leaves the chart colour unchanged, two simultaneous edits both survive, a hand edit during a save is detected, and a failed save leaves the old file intact
- [X] T024 [P] [US2] Write search tests in `crates/core/tests/search.rs`: by vendor, name and code, ignoring case, limit and total, hand-added shelf paints included, and no match
- [X] T025 [US2] Add tests for `paint_search`, `shelf_add`, `shelf_update` and `shelf_list` to `crates/paint-helper/tests/mcp.rs`: every outcome and error in contracts/mcp-tools.md, a mixed batch, and an added paint used by the next `recipe_find`

### Implementation for User Story 2

- [X] T026 [P] [US2] Implement search over catalogue and shelf paints in `crates/core/src/catalogue.rs`
- [X] T027 [US2] Implement safe saving in `crates/core/src/shelf.rs`: lock file, reread, change, hash check, temporary file and rename, as in research.md section 8, working on all three systems
- [X] T028 [US2] Implement adding and updating paints in `crates/core/src/shelf.rs`, with one outcome per added paint, following `data-model.md`, `Shelf.owned`, `Shelf.measured_colour` and `Shelf.details`; additionally require a colour for a mixable paint outside the catalogue (FR-011)
- [X] T029 [US2] Add `paint_search`, `shelf_add`, `shelf_update` and `shelf_list` to `crates/paint-helper/src/mcp.rs`, telling apart a missing `measured_colour` from `null`
- [X] T030 [US2] Create the Claude plugin in `plugin/`: `plugin/.claude-plugin/plugin.json`, the MCP server in `plugin/.mcp.json` as decided in research.md section 10, and a skill in `plugin/skills/add-paints/SKILL.md` that reads vendor, code and name from photos of paint pots, checks each with `paint_search`, follows "Adding paints from photos" in spec.md, and calls `shelf_add` only after the user confirms (FR-040); list it in `.claude-plugin/marketplace.json` (marketplace `paint-helper-local`) and check both with `claude plugin validate`
- [X] T031 [US2] Install the plugin in the user's Claude Code from `.claude-plugin/marketplace.json` with the Setup steps in quickstart.md, remove any earlier `claude mcp add` entry for it, and check that its five tools answer in a new session
- [ ] T032 [US2] (owner) Send photos of the paint pots; the agent then fills `~/paint-helper/shelf.json` with the skill from T030 and notes paints that are missing or have the wrong product type

**Checkpoint**: the plugin is installed and the shelf holds the real collection.

---

## Phase 5: User Story 3 - Know when to stop mixing and buy a paint (Priority: P3)

**Goal**: one clear piece of advice per colour, naming the paint to buy when mixing falls short.

**Independent Test**: with only dark, dull paints, a bright colour matched by a catalogue paint gives
"buy" with that paint. A colour the shelf can reach gives no purchase suggestion.

### Tests for User Story 3

- [X] T033 [P] [US3] Write advice tests in `crates/core/tests/advice.rs`: every row of the advice table in data-model.md, values at the limits 2 and 5 and at the margin, no owned, discontinued, unmixable or colourless paint suggested, no purchase when an offered recipe is close, an empty shelf, and SC-009 over the colours from T017
- [X] T034 [P] [US3] Write tests for difference words in `crates/core/tests/difference.rs`: lighter, darker, duller, more colourful, hue shifts, and near-grey colours without a hue claim
- [X] T035 [US3] Add advice tests to `crates/paint-helper/tests/mcp.rs`: `mix`, `usable_mix`, `buy`, `not_reachable`, and an owned, an unowned and a discontinued metallic target, with empty verdict and recipe

### Implementation for User Story 3

- [X] T036 [P] [US3] Implement the difference in words in `crates/core/src/colour.rs`, following `data-model.md`, `Target result.difference`
- [X] T037 [US3] Implement purchase candidates and advice in `crates/core/src/advice.rs`, following `data-model.md`, `Target result.advice` and `Target result.suggested`
- [X] T038 [US3] Put advice first in the `recipe_find` result in `crates/paint-helper/src/mcp.rs`, label suggested paints as not owned, add the "compare the pot" note for estimated advice, and replace the temporary answer for unmixable target paints

**Checkpoint**: every single-colour answer says whether to mix or buy.

---

## Phase 6: User Story 4 - Plan a whole miniature and get one paint list (Priority: P4)

**Goal**: several named colours in one request, with one shopping list.

**Independent Test**: ask for colours where some can be mixed and two similar ones are matched by the same
unowned paint. Each has its own advice, and the list contains that paint once.

### Tests for User Story 4

- [X] T039 [P] [US4] Write shopping list tests in `crates/core/tests/shopping.rs`: one paint covering two targets, a stand-in just inside and outside the margin, fewest paints, ties, unmixable targets needed unless discontinued, optional paint removed when a needed one covers it, and nothing to buy
- [X] T040 [US4] Add tests for several targets to `crates/paint-helper/tests/mcp.rs`: names kept, one invalid target among valid ones, all targets invalid, unnamed targets, a stand-in named in both the list and the target's own result, and the shopping list before the results

### Implementation for User Story 4

- [X] T041 [US4] Implement the shopping list in `crates/core/src/advice.rs`, following `data-model.md`, `Shopping list.Needed` and `Shopping list.Optional`, and set `Target result.suggested` and `Target result.closest` from `data-model.md` for targets covered by a stand-in
- [X] T042 [US4] Accept several targets in `recipe_find` in `crates/paint-helper/src/mcp.rs`, with errors per target and the shopping list first in text and structured result

**Checkpoint**: a whole miniature can be planned in one request.

---

## Phase 7: User Story 5 - See the options instead of imagining them (Priority: P5)

**Goal**: pictures of target, recipes and suggested paint on the same sphere, in colour and greyscale.

**Independent Test**: ask for a colour. One image shows the target and every offered recipe, labelled as
in the text, in colour and greyscale.

### Tests for User Story 5

- [X] T043 [P] [US5] Write image tests in `crates/core/tests/render.rs`: every item and label present in the SVG, identical light, greyscale from CIELAB lightness, "not owned" and "approximate" marks, long and special-character names, and a PNG of the expected size without system fonts
- [X] T044 [US5] Add image tests to `crates/paint-helper/tests/mcp.rs`: one PNG for one target, overview plus one PNG per target for several, no image for a target without a colour value, and text that is complete without images

### Implementation for User Story 5

- [X] T045 [P] [US5] Add one openly licensed sans-serif font and its licence text to `data/fonts/`
- [X] T046 [US5] Implement the comparison image for one target in `crates/core/src/render.rs`: SVG with spheres and labels, rendered to PNG with only the built-in font
- [X] T047 [US5] Add the overview image for several targets to `crates/core/src/render.rs`, one row per target with recipe and suggested paint, and a greyscale copy
- [X] T048 [US5] Return the images from `recipe_find` in `crates/paint-helper/src/mcp.rs`, overview first
- [X] T049 [US5] Open one comparison and one overview image, fix unreadable labels, cut-off text or colours that are hard to compare in `crates/core/src/render.rs`, then show both images to the user

**Checkpoint**: all five stories work.

---

## Phase 8: Polish & Cross-Cutting Concerns

- [X] T050 Write the speed test in `crates/core/tests/performance.rs` (`#[ignore]`, release build): 100 mixable paints including images, 1 target within 2 s (SC-002) and 5 within 5 s (SC-010); add `rayon` in `crates/core/src/solver.rs` only if it misses
- [X] T051 [P] Write `README.md`: what the tool does, setup on each system, one shared shelf for Windows and WSL, and where the data is
- [X] T052 Run formatting, lints and all tests from `specs/001-find-paint-recipe/quickstart.md` section 1 on macOS
- [X] T053 Build the final executables for all three systems, update the installed program with `cargo install --path crates/paint-helper`, and update the section "Check on Windows and WSL" in `specs/001-find-paint-recipe/quickstart.md` with the full test run
- [X] T054 Walk through every row of `specs/001-find-paint-recipe/quickstart.md` section 2 with an agent on a separate `--data-dir`, compare it with the UX in spec.md and fix differences
- [ ] T055 (owner) Pass on the Windows agent's report; fix each failure in the file it concerns under `crates/` and add a test for it where possible

---

## Dependencies & Execution Order

```text
Setup → Foundational → US1 ─┬─ US2
                            ├─ US3 → US4 ─┐
                            └─────────────┴─ US5 → Polish
```

- **US1** needs only the foundation. The shelf can be a hand-written file.
- **US2** can be built without US1, except for the check in T025 that the next recipe uses an added paint.
- **US3** needs US1. **US4** needs US3.
- **US5** needs US1 for T046. The suggested paint needs US3, and the overview (T047) needs US4.
- The Windows and WSL check is done by a separate agent and blocks only T055. File locking (T027) is the
  part most likely to differ by system, so it is worth checking after Phase 4.
- T032 needs the plugin from T030 and T031, and photos from the user.
- Tasks that edit `mcp.rs`, `tests/mcp.rs`, `shelf.rs` or `advice.rs` run one after another.

### Parallel Examples

- **Foundational**: T007, T011 and T013 (tests in separate files)
- **US1**: T015, T016 and T017 together; T019 while T018 is written
- **US2**: T023 and T024 together; T026 while T025 is written
- **US3**: T033 and T034 together; T036 while T035 is written
- **US4**: T039 while T040 is written
- **US5**: T043 and T045 together

---

## Implementation Strategy

1. **MVP**: Setup, Foundational and US1. Stop and try real colours with a hand-written shelf. This tests
   the riskiest part, the mixing, first.
2. **US2** next, so the real collection is in place before advice depends on it.
3. **US3**, then **US4**, then **US5**. Each adds to `recipe_find` without changing earlier answers.
4. Answers are text only until US5. The feature is not finished before US5 is done, because the constitution
   requires visual choices.
5. The limits and the margin stay provisional. Swatch photos are used in a later feature.
