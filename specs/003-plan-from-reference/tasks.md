# Tasks: Plan Paints from a Reference Picture

**Input**: Design documents from `specs/003-plan-from-reference/`

**Prerequisites**: [plan.md](./plan.md), [spec.md](./spec.md), [research.md](./research.md),
[data-model.md](./data-model.md), [contracts/mcp-tools.md](./contracts/mcp-tools.md)

**Tests**: included, because the constitution requires tests for every MCP tool outcome. Write a story's tests before
its implementation and see them fail first. Add empty functions or types where needed, so that they fail on a result
and not on a compile error.

**Organization**: grouped by user story, in the priority order of the spec.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an unfinished task)
- **[Story]**: the user story the task belongs to
- **(owner)**: needs something from the user
- Paths are relative to the repository root. Field rules are cited as `data-model.md`, `Entity.field`.

---

## Phase 1: Setup

- [ ] T001 Add empty modules `crates/core/src/reference.rs` and `crates/core/src/plan.rs` to `crates/core/src/lib.rs` with the types from data-model.md, so that tests compile

---

## Phase 2: Foundational

**Purpose**: changes to shared code. `recipe_find` must behave exactly as before.

- [ ] T002 [P] Write tests in `crates/core/tests/shopping.rs` for optional targets: an optional target alone puts its paint under optional, a needed target with the same paint makes it needed once with both names, and a report without optional targets is unchanged
- [ ] T003 Add an optional mark to `Target` in `crates/core/src/advice.rs` and use it in the shopping list; existing tests in `crates/core/tests/advice.rs` and `crates/core/tests/shopping.rs` pass unchanged
- [ ] T004 [P] Write tests in `crates/core/tests/solver.rs` for candidates of a target: same verdict as the closest recipe, just inside and outside the margin of 1.5, best ratio per paint set, no 3-paint set that does not beat the simpler recipe by the margin of the constitution, and drop rules
- [ ] T005 Implement collecting candidates in `crates/core/src/solver.rs`, following research.md section 5

**Checkpoint**: nothing has changed for the user.

---

## Phase 3: User Story 1 - Get a paint plan from one picture (Priority: P1) 🎯 MVP

**Goal**: one picture gives recipes per area in painting order, one shopping list and two pictures.

**Independent Test**: plan a test picture with three areas. Each has up to three steps with recipes from owned paints
or purchase advice, and there is one shopping list.

### Tests for User Story 1

- [ ] T006 [US1] Write a helper in `crates/core/tests/common/mod.rs` that makes test pictures: polygons with three colours in given shares, smooth shading, noise, lines, spill and a second hue
- [ ] T007 [P] [US1] Write tests in `crates/core/tests/reference.rs`: SC-002 for all share combinations in research.md section 1, at most delta E00 2 change from 5% dirt under smooth shading, one step for an even area, two steps with the larger one as base, several colours just below and above the limit, a pixel in two areas counted for the last one, an area just below and at 64 pixels, invalid outlines, and rotation applied
- [ ] T008 [P] [US1] Write tests in `crates/core/tests/plan.rs`: every row of the table of steps with a share just below and at 5%, shares from outlines, a textured even area getting a worked-out highlight and none on white, a flat area with optional steps that keeps the recommendation of its base, painting order, shared paints with the same verdict and the closest recipe kept as alternative, fewest paints compared with trying every combination, SC-004, SC-005, SC-009, paints needed and optional as in research.md section 4, steps that come out alike, an empty shelf, the paints to take from the shelf, a metallic owned and not owned, an unreachable worked-out colour that never makes a paint needed while a less vivid one is within reach, a needed paint chosen for a less vivid version, no suggestion when no known paint comes near, paints of optional steps listed apart, and the same plan twice
- [ ] T009 [P] [US1] Add tests to `crates/core/tests/render.rs`: outlines and names in the area picture, greyscale copies of both pictures with unchanged lightness, copy beside or below the area picture, width limit, true proportions in the bar, spheres in painting order with the picture colour beside them, optional and worked-out steps marked, and names that need escaping
- [ ] T010 [US1] Add tests for `reference_plan` with outlines, surface and `paint` to `crates/paint-helper/tests/mcp.rs`: the result and text order in contracts/mcp-tools.md except `alike` (T028), both images, an area in `not_planned` beside planned ones, each error that applies to outlines, picture, names and an unknown or ambiguous paint, a call in which no area can be planned, and shelf, readings and picture unchanged on disk

### Implementation for User Story 1

- [ ] T011 [P] [US1] Implement polygons, overlap and pixel count in `crates/core/src/reference.rs`, following research.md section 8 and `data-model.md`, `PlanRequest.picture` and `PlanArea.outlines`; reuse `Picture::open` from `crates/core/src/photo.rs`
- [ ] T012 [US1] Implement the steps of an area and the several-colours check in `crates/core/src/reference.rs`, following research.md sections 1 and 2, with named limits
- [ ] T013 [US1] Implement shares, size, choice of steps and worked-out colours in `crates/core/src/plan.rs`, following `data-model.md`, `PlanRequest.areas`, `PlanArea.name`, `PlanArea.surface`, `AreaPlan.share`, `AreaPlan.size`, `AreaPlan.steps`, `AreaPlan.name`, `AreaPlan.surface`, `PlanStep.step`, `PlanStep.source` and `PlanStep.optional`, and research.md section 6
- [ ] T014 [US1] Implement less vivid aims in `crates/core/src/plan.rs`, following research.md section 3 and `data-model.md`, `PlanStep.original_colour`, `PlanStep.aim`, `PlanStep.less_vivid` and `PlanStep.original_delta_e`
- [ ] T015 [US1] Implement sharing paints within an area in `crates/core/src/plan.rs` with the candidates from T005, following research.md section 5
- [ ] T016 [US1] Put the whole plan together in `crates/core/src/plan.rs`, including special paints used as they are: shopping list following research.md section 4, and `data-model.md`, `PlanArea.paint`, `AreaPlan.paints`, `AreaPlan.warnings`, `PaintPlan.areas`, `PaintPlan.not_planned`, `PaintPlan.shopping_list` and `PaintPlan.take_from_shelf`
- [ ] T017 [P] [US1] Implement the area picture and the plan picture, each with its greyscale copy, in `crates/core/src/render.rs`, following research.md section 9; share the crop, outline and JPEG code with the check picture of feature 002
- [ ] T018 [US1] Add `reference_plan` to `crates/paint-helper/src/mcp.rs` and its text to `crates/paint-helper/src/text.rs`, following contracts/mcp-tools.md
- [ ] T019 [US1] Write the skill `plugin/skills/plan-miniature/SKILL.md`: which miniature, areas and outlines, overlapping areas in order, textured or flat with the assumption stated, one question about metal, metallic paints from `shelf_list` and `paint_search` with owned ones first, asking when "base" could mean the stand, path rules for WSL, show both pictures, and present the plan in painting order with the user's paints first and optional paints as optional. State in its description that it is for pictures of a miniature to paint, not for paint pots or swatch cards, and make the descriptions of `plugin/skills/add-paints/SKILL.md` and `plugin/skills/measure-swatches/SKILL.md` as clear. Check it with `claude plugin validate plugin`
- [ ] T020 [US1] Plan a computer-made picture with the finished tool on a separate data folder, look at both pictures, fix unreadable outlines, names or spheres in `crates/core/src/render.rs`, and show both to the user

**Checkpoint**: the user can plan a miniature from a picture.

---

## Phase 4: User Story 2 - Correct the plan (Priority: P2)

**Goal**: the user changes areas, colours, paints, texture and steps in words.

**Independent Test**: change one area and add another. Only those change, together with the shopping list.

### Tests for User Story 2

- [ ] T021 [P] [US2] Add tests to `crates/core/tests/plan.rs`: SC-006, a given base with worked-out shadow and highlight, a given highlight beside measured steps, a mixable paint as base, chosen steps winning over every default, a chosen step that cannot be told apart, given shares that keep a belt planned alone small, areas without outlines, shares that do not add up to 1 in the drawing, and a given colour or paint that puts a paint under needed
- [ ] T022 [US2] Add tests to `crates/paint-helper/tests/mcp.rs`: each input field of contracts/mcp-tools.md, and the errors for missing input, `colours` with `paint`, `steps` with a special paint, and shares above 1 or with nothing left for an outlined area

### Implementation for User Story 2

- [ ] T023 [US2] Implement given colours, mixable paints, steps and shares in `crates/core/src/plan.rs`, following `data-model.md`, `PlanArea.colours`, `PlanArea.steps` and `PlanArea.share`
- [ ] T024 [US2] Read the new fields in `crates/paint-helper/src/mcp.rs` and tell given, measured and worked-out colours apart in `crates/paint-helper/src/text.rs`
- [ ] T025 [US2] Extend `plugin/skills/plan-miniature/SKILL.md`: which input each kind of correction changes, shares when only part of a miniature is planned, and always send the complete request. Check it with `claude plugin validate plugin`

**Checkpoint**: the plan follows what the user wants, not only the picture.

---

## Phase 5: User Story 3 - Check the contrast without imagining it (Priority: P3)

**Goal**: weak contrast is visible and named before painting.

**Independent Test**: plan two areas with different hue and equal lightness. The greyscale copy shows them alike and the
text names them.

### Tests for User Story 3

- [ ] T026 [P] [US3] Add tests to `crates/core/tests/plan.rs`: areas just below and at the lightness limit, three areas in one group, and a metallic paint using its measured colour, then the colour in the picture, then none, but never its chart colour
- [ ] T027 [P] [US3] Add a test to `crates/core/tests/render.rs`: a metallic paint without a usable colour is drawn without one, in colour and in greyscale
- [ ] T028 [US3] Add a test for `alike` in result and text to `crates/paint-helper/tests/mcp.rs`

### Implementation for User Story 3

- [ ] T029 [US3] Implement `data-model.md`, `PaintPlan.alike` in `crates/core/src/plan.rs`, with a named limit
- [ ] T030 [US3] Draw areas without a usable colour in `crates/core/src/render.rs`, and add `alike` to `crates/paint-helper/src/mcp.rs` and `crates/paint-helper/src/text.rs`

**Checkpoint**: all three stories work.

---

## Phase 6: Polish & Cross-Cutting Concerns

- [ ] T031 Add a speed test with 6 areas of 3 vivid colours and 100 mixable paints, including both pictures, to `crates/core/tests/performance.rs` (SC-003)
- [ ] T032 [P] Describe planning from a picture in `README.md`
- [ ] T033 Run all checks in `specs/003-plan-from-reference/quickstart.md` section 1, build for all three systems in `rust-toolchain.toml`, and add the tool to "Check on Windows and WSL" in `specs/001-find-paint-recipe/quickstart.md`
- [ ] T034 Walk through every row of `specs/003-plan-from-reference/quickstart.md` section 2 with an agent on a separate data folder, compare it with the UX in spec.md and fix differences
- [ ] T035 (owner) Plan the first miniature with an agent and the skill in `plugin/skills/plan-miniature/SKILL.md` (SC-007), and say what was wrong or awkward

---

## Dependencies & Execution Order

```text
Setup → Foundational → US1 → US2 → US3 → Polish
```

- T003 needs T002, and T005 needs T004. The two pairs are independent.
- **US1** needs the foundation and is useful alone.
- **US2** and **US3** need US1. They do not need each other, but change the same files, so they run one after another.
- Tasks that edit `reference.rs`, `plan.rs`, `render.rs`, `mcp.rs`, `text.rs`, `SKILL.md` or the same test file run one
  after another.
- T018 needs T016 and T017. T035 needs T034 and the user.

### Parallel Examples

- **Foundational**: T002 with T004
- **US1**: T007, T008 and T009 after T006; T011 with T017
- **US3**: T026 with T027

---

## Implementation Strategy

1. **MVP**: Setup, Foundational and US1.
2. **US2** next, because the user does not always follow the picture. Then **US3**.
3. Limits in research.md are starting values. They change when real plans show the need.
