# Tasks: Save Paint Plans as Projects

**Input**: Design documents from `specs/004-save-paint-projects/`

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

- [X] T001 Add empty modules `project.rs`, `projects.rs` and `replan.rs` to `crates/core/src/lib.rs`, and `projects` submodules to `crates/paint-helper/src/mcp.rs` and `crates/paint-helper/src/text.rs`

---

## Phase 2: Foundational

**Purpose**: changes to shared code. All existing tools must behave exactly as before, with their existing tests passing
unchanged except where a type they build got a new field.

- [X] T002 [P] Let files in subfolders use the lock of the data folder in `crates/core/src/file.rs`, following research.md section 2; shelf and swatches keep their lock
- [X] T003 Make the input of an area savable and hold pictures as a list with a label and the outlined areas of each in `crates/core/src/plan.rs`, following `data-model.md`, `PaintPlan.pictures` and `PaintPlan.areas[].picture`, still with one picture per request; draw one area picture per entry in `crates/core/src/render.rs`
- [X] T004 Give the core a way to find a recipe's predicted colour from given paints and drops in `crates/core/src/advice.rs`, using the `PigmentMixer`; test in `crates/core/tests/advice.rs` that it equals the prediction of a recommended recipe

**Checkpoint**: nothing has changed for the user.

---

## Phase 3: User Story 1 - Save a plan and open it again (Priority: P1) 🎯 MVP

**Goal**: a plan survives its conversation, with the same recipes and pictures.

**Independent Test**: save a plan, start a new conversation, and open it. Every area, step and recipe is the same.

### Tests for User Story 1

- [X] T005 [P] [US1] Write tests in `crates/core/tests/project.rs`: a plan saved and read back gives the same areas, steps, recipes, alternatives, verdicts, errors and suggestions, also after the shelf changed (SC-001), and the same text and plan picture while the shelf is unchanged; a recipe right at a verdict limit keeping its verdict; a chosen recipe making the suggested paint optional; a metallic paint used as it is; a recipe that equals an alternative swaps with the recommended one; each rule of data-model.md that a file can break, with an error naming the place; an unknown field; a paint that is no longer known shown with its saved name as not owned; and take-from-shelf and shopping list worked out from today's shelf
- [X] T006 [P] [US1] Write tests in `crates/core/tests/projects.rs`: folder names from other alphabets, only symbols, reserved Windows names and a name already taken; a picture copy equal to the original and usable after the original is deleted; names equal except for case refused; replacing only with the right revision; finding by exact name, by a unique part, and listing several matches; list order; a damaged project listed with its problem and left unchanged while others work; a revision that is old, or old because of an edit by hand; saving interrupted after each step of research.md section 2 leaving the old or new state (SC-006); a folder without `project.json` ignored; a folder that cannot be written; rename; delete with foreign files left in place; replacing a project with done steps refused without `lose_done`; another save during planning not waiting for it, and the revision checked again before saving; and one file under two labels kept once
- [X] T007 [US1] Write tests in `crates/paint-helper/tests/projects.rs` for `project_save`, `project_list`, `project_open`, `project_delete` and `rename` in `project_update`: results, text order and images in contracts/mcp-tools.md except `next` and `shelf_changes` (T026), the short text after saving, chosen recipes, an area that cannot be planned saving nothing, no projects yet, a missing picture copy, each error that applies, and shelf, readings and original picture unchanged on disk

### Implementation for User Story 1

- [X] T008 [US1] Implement the saved form with its checks in `crates/core/src/project.rs`, following `data-model.md`: `Project.version`, `Project.name`, `Project.created`, `Project.changed`, `Project.finished`, `Project.note`, `Project.pictures`, `Project.areas`; `ProjectPicture.label`, `ProjectPicture.kind`, `ProjectPicture.file`, `ProjectPicture.id`, `ProjectPicture.added`; `ProjectArea.input`, `ProjectArea.share`, `ProjectArea.share_estimated`, `ProjectArea.size`, `ProjectArea.several_colours`, `ProjectArea.note`, `ProjectArea.steps`; `ProjectStep.step`, `ProjectStep.source`, `ProjectStep.optional`, `ProjectStep.done`, `ProjectStep.original_colour`, `ProjectStep.aim`, `ProjectStep.recipe`, `ProjectStep.recipe.from`, `ProjectStep.recipe.ingredients`, `ProjectStep.recipe.predicted`, `ProjectStep.recipe.delta_e`, `ProjectStep.alternatives`, `ProjectStep.verdict`, `ProjectStep.advice`, `ProjectStep.suggested` and `ProjectStep.paint`
- [X] T009 [US1] Turn a `PaintPlan` into a project and a project back into a `PaintPlan` with today's shelf in `crates/core/src/project.rs`, following research.md section 4
- [X] T010 [US1] Implement recipes the user chose in `crates/core/src/project.rs`, following `data-model.md`, `OwnRecipe.area`, `OwnRecipe.step` and `OwnRecipe.ingredients`, and research.md section 6
- [X] T011 [US1] Implement folders, picture copies, revision, save, replace with `lose_done`, list, find, rename and delete in `crates/core/src/projects.rs`, following research.md sections 1 to 3; planning and copying use the same bytes of a picture
- [X] T012 [US1] Add `project_save`, `project_list`, `project_open`, `project_delete` and `project_update` with `rename` to `crates/paint-helper/src/mcp/projects.rs`, and their texts to `crates/paint-helper/src/text/projects.rs`, sharing the area texts of `reference_plan`
- [X] T013 [P] [US1] Write the skill `plugin/skills/paint-project/SKILL.md`: save only when asked or agreed, compare the saved recipes with the shown ones, find a project by what the user calls it, show pictures, ask before deleting or replacing, and WSL paths. In `plugin/skills/plan-miniature/SKILL.md`, offer saving once at the end. Check with `claude plugin validate plugin`

**Checkpoint**: the user can save a plan and open it in a new conversation.

---

## Phase 4: User Story 2 - Plan from several pictures and keep them together (Priority: P2)

**Goal**: each area is measured in the picture that shows it best, and a project keeps all pictures.

**Independent Test**: plan one area from a front view and one from a back view in the same plan and save it. Delete the
originals, open the project in a new conversation, and look at both pictures.

### Tests for User Story 2

- [X] T014 [P] [US2] Add tests to `crates/core/tests/plan.rs`: areas from three pictures get the same colours as in plans from each picture alone (SC-009), overlaps counted only within one picture, shares by research.md section 7 including a tie, an area without or with an unknown label not planned while others are, `picture` together with `pictures`, neither of them, labels used twice, and one entry in `pictures` giving the same plan as `picture`
- [X] T015 [P] [US2] Write tests in `crates/core/tests/replan.rs`: changing the picture of one area leaves the others' steps, recipes and sizes unchanged, merging fields, `null`, `paint` against `colours`, an added area, a new picture with the change, a removed area, removing all areas refused, a new order, nothing to change, an area moved to another picture keeping its share and size, a new area naming a second label of a known file, and a damaged picture stopping only changes that measure in it
- [X] T016 [P] [US2] Add tests to `crates/core/tests/projects.rs`: added pictures kept byte for byte (SC-008), the same file added twice kept once, a picture that areas are measured in not removed, a copy deleted when no longer used, label and kind changed with areas following a new label, and an added picture leaving areas and steps unchanged
- [X] T017 [US2] Add tests to `crates/paint-helper/tests/mcp.rs` for `pictures` in `reference_plan`, and to `crates/paint-helper/tests/projects.rs` for `project_replan`, `project_picture` and the picture fields of `project_update`: results, one area picture per picture, reduced and upright picture, and each error that applies

### Implementation for User Story 2

- [X] T018 [US2] Implement several pictures in `crates/core/src/plan.rs`, following research.md section 7 and `data-model.md`, `PlanRequest.picture`, `PlanRequest.pictures`, `PictureInput.file`, `PictureInput.label`, `PictureInput.kind` and `PlanArea.picture`
- [X] T019 [US2] Merge changes into the saved input and combine unchanged and newly planned areas in `crates/core/src/replan.rs`, following research.md section 5 and `data-model.md`, `AreaChange.name` and the other fields of `AreaChange`
- [X] T020 [US2] Add, relabel and remove pictures in `crates/core/src/projects.rs`, and draw an added picture for viewing in `crates/core/src/render.rs`, following research.md section 10
- [X] T021 [US2] Extend `reference_plan` in `crates/paint-helper/src/mcp.rs` and `crates/paint-helper/src/text.rs`, and add `project_replan`, `project_picture` and the picture fields of `project_update` to `crates/paint-helper/src/mcp/projects.rs` and `crates/paint-helper/src/text/projects.rs`
- [X] T022 [US2] Extend `plugin/skills/plan-miniature/SKILL.md`: choose the clearest picture per area and say which, measure in references unless the user names another picture, give shares when there are several pictures, and judge texture from a photo of the user's own model. Extend `plugin/skills/paint-project/SKILL.md`: kinds of pictures, taking an area from another picture, and asking before removing one. Check with `claude plugin validate plugin`

**Checkpoint**: a plan can cover all sides of a miniature.

---

## Phase 5: User Story 3 - Continue painting where I stopped (Priority: P3)

**Goal**: at the desk, the user gets the next step and changes the plan without losing what is painted.

**Independent Test**: mark two steps as done and open the project in a new conversation. They are marked, and the next
step is the first one that is not done.

### Tests for User Story 3

- [X] T023 [P] [US3] Add tests to `crates/core/tests/project.rs`: marking a step, an area and taking it back; the next step skipping optional ones and naming them, only optional steps open, nothing open; each kind of shelf change just below and at its limit and none for done steps; a bought paint used unmixed and written into a step when it is marked, but not over a chosen recipe; a step marked although its paint is not owned; own recipes within and outside each rule, reduced to lowest terms, on open and done steps; and notes set, replaced and removed
- [X] T024 [P] [US3] Add tests to `crates/core/tests/replan.rs`: done steps kept exactly in a changed area even if the new plan would not have them (SC-003), a removed area with done steps refused without `lose_done`, updating to the shelf changing only open steps, an area with all steps done left alone, a chosen recipe kept when its colour stays and dropped and named when it moves, and a preview that saves nothing
- [X] T025 [P] [US3] Add tests to `crates/core/tests/render.rs`: done steps marked in the plan picture, and both pictures for one area alone
- [X] T026 [US3] Add tests to `crates/paint-helper/tests/projects.rs`: `next` in `project_open`, `shelf_changes`, `done`, `not_done`, `recipes`, `notes` and `finished` in `project_update`, `use_shelf`, `preview` and `lose_done` in `project_replan`, all changes of a call saved or none, and each error that applies

### Implementation for User Story 3

- [X] T027 [US3] Implement marks, progress, next step, notes, finishing and shelf changes in `crates/core/src/project.rs`, following `data-model.md`, `StepRef.area` and `StepRef.step`, and research.md sections 4 and 8, with a named limit for moved colours
- [X] T028 [US3] Keep done steps and chosen recipes, update to the shelf and preview in `crates/core/src/replan.rs`, following research.md section 5
- [X] T029 [P] [US3] Draw done marks, and plan and area pictures of one area, in `crates/core/src/render.rs`
- [X] T030 [US3] Add the remaining fields to `crates/paint-helper/src/mcp/projects.rs` and `crates/paint-helper/src/text/projects.rs`
- [X] T031 [US3] Extend `plugin/skills/paint-project/SKILL.md`: what is next, marking, own recipes, notes, telling about shelf changes, preview before updating, and offering to finish. Check with `claude plugin validate plugin`

**Checkpoint**: the project guides the user through several painting sessions.

---

## Phase 6: User Story 4 - One shopping list for everything planned (Priority: P4)

**Goal**: one list before ordering.

**Independent Test**: save two projects that need the same missing paint. It is listed once and names both.

### Tests for User Story 4

- [X] T032 [P] [US4] Add tests to `crates/core/tests/projects.rs`: research.md section 9 with a paint needed in one project and optional in another listed once as needed (SC-005), done steps, finished projects, a paint since bought, a paint no longer owned, named projects including a finished one, and a damaged project named as not read
- [X] T033 [US4] Add tests for `project_shopping` to `crates/paint-helper/tests/projects.rs`: result and text, nothing to buy, no projects, and an unknown name

### Implementation for User Story 4

- [X] T034 [US4] Implement the combined list in `crates/core/src/projects.rs`, following research.md section 9 and `data-model.md`, "Shopping list for projects", fields `needed`, `optional` and `for`
- [X] T035 [US4] Add `project_shopping` to `crates/paint-helper/src/mcp/projects.rs` and `crates/paint-helper/src/text/projects.rs`, and the question to `plugin/skills/paint-project/SKILL.md`

**Checkpoint**: all four stories work.

---

## Phase 7: Polish & Cross-Cutting Concerns

- [X] T036 Add speed tests with 50 projects and with a project from 3 pictures of 12 megapixels to `crates/core/tests/performance.rs` (SC-004)
- [X] T037 [P] Describe projects, several pictures and the `projects` folder in `README.md`, including backing it up
- [X] T038 Run all checks in `specs/004-save-paint-projects/quickstart.md` section 1, build for all three systems in `rust-toolchain.toml`, and add saving and opening a project from both Windows and WSL to section 3 of `specs/001-find-paint-recipe/quickstart.md`
- [X] T039 Walk through every row of `specs/004-save-paint-projects/quickstart.md` section 2 with an agent on a separate data folder, look at all pictures, compare with the UX in spec.md and fix differences
- [ ] T040 (owner) Paint the first miniature from a saved project over at least two sessions (SC-007), and say what was wrong or awkward

---

## Dependencies & Execution Order

```text
Setup → Foundational → US1 → US2 → US3 → US4 → Polish
```

- T002 is independent of T003 and T004.
- **US1** needs the foundation and is useful alone.
- **US2** and **US3** need US1. US3 also needs T019, because it extends `replan.rs`.
- **US4** needs US1, and T027 for done and finished.
- Tasks that edit the same source, test or skill file run one after another.
- T012 needs T008 to T011. T021 needs T018 to T020. T030 needs T027 to T029. T040 needs T039 and the user.

### Parallel Examples

- **US1**: T005 with T006; T013 with T008
- **US2**: T014, T015 and T016
- **US3**: T023, T024 and T025; T029 with T027
- **Polish**: T037 with T036

---

## Implementation Strategy

1. **MVP**: Setup, Foundational and US1. Commit after each story.
2. **US2** next, because one picture rarely shows a whole miniature. Then **US3** and **US4**.
3. Limits in research.md are starting values. They change when real projects show the need.
