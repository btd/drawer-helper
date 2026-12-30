# Feature Specification: Plan and Change Projects in the App

**Feature Branch**: `006-projects-in-the-app`

**Created**: 2026-12-29

**Status**: Draft

**Input**: User description: "Why i cannot make/start a project myself. in UI i should be able to do the same things possible by agent"

## Clarifications

### Session 2026-12-29

- Q: Must the app do everything the agent can? → A: Yes, and the other way round. This is now in the constitution (principle VII).
- Q: Are recipes shown at once after an area is outlined? → A: Yes, without asking about surface or number of colours first.
- Q: How is a colour mixed by hand? → A: Drops are added and taken away one by one, with the resulting colour next to the wanted one.
- Q: Does the app now say what to paint next? → A: No. As in feature 005, it shows what is done and what is not.

> **Changed by feature 008**: the app shows the colours on the miniature and no longer shows or marks what is done. Where this
> document says otherwise, [feature 008](../008-paint-in-the-app/spec.md) applies.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Start a project from a picture (Priority: P1)

The user has a picture of a miniature. They start a project, paint roughly over the cloak in the picture, and see how to mix its shadow, base and highlight.

**Why this priority**: without it, a project can only be started by an agent. Every other story needs a project.

**Independent Test**: without an agent, start a project from a picture, add three areas, and paint from their recipes. Then open the project
with an agent.

**Acceptance Scenarios**:

1. **Given** the list of projects, **When** the user presses "New project", gives a name and picks a picture, **Then** the project exists and the app waits for
   the first area.
2. **Given** a picture, **When** the user brushes over a part of it, **Then** the app proposes an outline around the whole part.
3. **Given** a proposed outline, **When** the user brushes over what is missing, or over what is too much with "Take away", **Then** the outline follows.
4. **Given** a part that the app does not outline well, **When** the user chooses "Draw" and clicks its corners, **Then** exactly that shape is used.
5. **Given** an outline and a name, **When** the user presses "Show recipes", **Then** the area is saved and its recipes are shown from dark to light.
6. **Given** a project with one area, **When** the user presses "Add area", **Then** the next one can be outlined in the same picture or in another one.
7. **Given** a project started in the app, **When** an agent opens it, **Then** it sees the same areas, recipes and pictures, and can continue. The same
   works in the other direction.
8. **Given** a picture without the wanted colours, such as a photo of an unpainted miniature, **When** an area is outlined, **Then** the user can
   point at its colour in another picture, add one that they found, or choose a paint for it.

---

### User Story 2 - Correct the plan and mark what is done (Priority: P2)

The outline was too large, the armour is textured after all, and the belt needs only one colour. While painting, the user marks finished steps.

**Why this priority**: the first plan is rarely right, and progress is lost if it cannot be marked at the desk.

**Independent Test**: change the outline, name and number of colours of an area, remove another, take that back, and mark two steps as done. Compare with
what the agent reads.

**Acceptance Scenarios**:

1. **Given** an area, **When** the user changes its outline, surface or number of colours, **Then** its recipes follow, and other areas stay as they are.
2. **Given** an area with a done step, **When** the area is changed, **Then** the done step keeps its recipe, and the app says so.
3. **Given** an area, **When** the user removes it, **Then** it is gone, and "Undo" brings it back with its recipes, notes and progress.
4. **Given** a step, **When** the user presses "Mark as done", **Then** it says "Done", and another press takes that back.
5. **Given** an area or project, **When** the user writes a note, **Then** it is kept and shown there.
6. **Given** two areas that overlap in a picture, **When** the user moves one before the other in the list, **Then** the later one lies on top.

---

### User Story 3 - Choose another recipe or mix it yourself (Priority: P3)

The user does not like the proposed base, or has mixed something else on the palette. They choose another ready recipe, another colour, or add drops until it looks
right.

**Why this priority**: the tool proposes, but the eye of the user decides.

**Independent Test**: for one step each: choose an alternative, point at another colour, and build a mix of three paints drop by drop. Compare the
colours with those the agent gets for the same mixes.

**Acceptance Scenarios**:

1. **Given** a step, **When** it is opened, **Then** the ready recipes from owned paints are shown as large colour samples, with the one in use marked.
2. **Given** ready recipes, **When** the user presses one, **Then** it becomes the recipe of the step, and the former one stays available.
3. **Given** a step, **When** the user points at another colour in a picture, or chooses a paint, **Then** new recipes for that colour are shown.
4. **Given** the mixing screen, **When** it opens from a step, **Then** it starts with the recipe of that step and shows its colour next to the wanted one.
5. **Given** a mix, **When** the user presses plus or minus at a paint, **Then** one drop is added or taken away, and the colour and the
   difference in words follow at once.
6. **Given** a mix, **When** it has fewer than 6 drops, **Then** the colour that one more drop of each of its paints would give is shown.
7. **Given** a mix with 6 drops or 3 paints, **When** the user adds another, **Then** nothing changes and the app says which limit is reached.
8. **Given** a mix, **When** the user presses "Use this mix", **Then** it is the recipe of the step. For a done step it records what was used.

---

### User Story 4 - Keep plan and shelf together (Priority: P4)

The user bought two paints. They see which steps would get better, and decide. Before the next order they see everything that is missing.

**Why this priority**: it saves money and mixing work, but painting is possible without it.

**Independent Test**: add a paint that improves a step, update the plan in the app, and compare the shopping list with the agent's.

**Acceptance Scenarios**:

1. **Given** open steps that today's shelf would change, **When** the project is opened, **Then** each is shown with its recipe before and after.
2. **Given** these changes, **When** the user presses "Update these steps", **Then** only they change. Done steps stay.
3. **Given** these changes, **When** the user presses "Keep as they are", **Then** nothing changes, and the message does not return until the shelf changes again.
4. **Given** unfinished projects, **When** the user opens the shopping list, **Then** it shows what is needed, apart from what only comes closer, and for which
   project and area.
5. **Given** the list, **When** the user presses "Copy list", **Then** it can be pasted elsewhere as text with manufacturer, code and name.

---

### User Story 5 - Look after projects and pictures (Priority: P5)

The user adds a photo of the back and one of their progress, renames the project, and marks it as finished.

**Why this priority**: useful over months, not needed in the first session.

**Independent Test**: add, rename and remove a picture, rename the project, finish it, reopen it and delete it. Compare with the agent's list after each.

**Acceptance Scenarios**:

1. **Given** a project, **When** the user adds a picture, **Then** the project keeps its own copy, and areas can be outlined in it.
2. **Given** a picture, **When** the user changes its name or says that it is a reference, their own miniature or progress, **Then** that is kept.
3. **Given** a picture in which areas are outlined, **When** the user removes it, **Then** the app names these areas and does not remove it.
4. **Given** a project, **When** the user marks it as finished, **Then** it is listed last and its paints leave the shopping list. It can be reopened.
5. **Given** a project, **When** the user presses "Delete project", **Then** the app names what will be lost and asks once.

---

### User Story 6 - Mix any colour and correct a paint (Priority: P6)

Without any project, the user wants to know how to mix a colour they saw, or corrects a paint with a wrong name or type.

**Why this priority**: it completes the rule that the app can do what the agent can.

**Independent Test**: without projects, find a mix for a colour in a picture, for a paint and for a code. Correct a paint. Compare with the agent.

**Acceptance Scenarios**:

1. **Given** the shelf, **When** the user presses "Mix a colour" and points at a colour in a picture, chooses a paint or types a code, **Then** ready recipes are shown.
2. **Given** a ready recipe, **When** the user presses "Mix it yourself", **Then** the mixing screen opens with it.
3. **Given** a paint, **When** the user corrects its name, range, type or colour, **Then** recipes use it from then on, and it can be taken back.

### Edge Cases

**Outlining**

- **Neighbouring parts have almost the same colour**, such as grey armour on grey rock: the proposal spills over. "Take away" and "Draw" correct it, and the app
  never insists on its proposal.
- **The part is hidden in pieces**, such as a cloak on both sides of the body: each piece is added with its own stroke. One area can have several outlines.
- **The part is very small**, such as an eye: the picture can be enlarged, and strokes are finer then.
- **The brush slips**: "Undo" takes back the last stroke only.
- **The outline contains several colours**: the app says so and shows the recipes. The user can take a part away.
- **The new area overlaps an older one**: both are kept. The later one in the list lies on top.
- **Nothing is outlined, or the name is missing or used**: the app says what is missing at the place where it is missing.
- **The user leaves before "Show recipes"**: the unfinished area is still there when they return to the project, until the app is closed.

**Projects**

- **A project without areas**: it is saved, listed with "no areas yet", and leads to outlining. The agent can open it and add areas.
- **The last area is removed**: the project stays without areas.
- **The name is already used**: the app says so. It never replaces another project.
- **The picture is too large, damaged or of an unknown kind**: the app names the kinds that work, and the project is not created with it.
- **The same picture is added twice**: it is kept once, and the app says under which name.
- **The agent changes the project while the user is outlining**: the outline is kept and is added to the new state.
- **Both change the same area**: nothing is overwritten. The app shows the new state and keeps what the user entered, to save it again.
- **Saving fails**: the project stays as it was, and the entered area is not lost.

**Colours and mixing**

- **No recipe comes close**: the wanted colour is shown next to the best mix, with the paint that would help, labelled "not owned", as in feature 005.
- **The shelf is empty**: areas can be outlined and are saved. In place of recipes the app leads to the shelf.
- **An area is metallic**: the user chooses a paint for it, which is used as it is, without shadow and highlight.
- **A paint in the mix is no longer owned**: it is labelled, and the mix can be used only after it is replaced.
- **The last drop is taken away**: a mix keeps at least one drop.
- **All steps are done, and the shelf changed**: nothing is offered.

## UX Design

**Situation and goal**: before painting, the user sits at the computer with both hands free, looks at a picture and wants recipes for its parts. At the desk, with one
hand free, they mark steps as done or mix by eye.

**Shortest paths**

| Goal | Path |
| :---- | :---- |
| Recipes for a new miniature | "New project", name, picture, "Create project", brush over a part, name it, "Show recipes" |
| The next area | "Add area", brush, name, "Show recipes" |
| Correct an outline | "Edit area", brush, "Save" |
| Mark a step | Area, "Mark as done" |
| Another recipe | Press the colour of the step, press a recipe |
| Own mix | Press the colour of the step, "I mixed my own", plus and minus, "Use this mix" |
| What to buy | "Shopping list" |

**Sketch**: [ux-sketch.html](ux-sketch.html) shows the screens agreed with the owner, with invented projects and colours. Its mixing screen can be tried. It fixes the
places and what is most prominent, not exact sizes. Where it differs from this text, this text applies. The look and all rules
for clarity are those of feature 005.

**Places**

| Place | Shows | Leads to |
| :---- | :---- | :---- |
| New project | Name, pictures | Outlining the first area |
| New area, edit area | The picture with the outline. On the right "Add", "Take away", "Draw", the name. For an existing area also surface, colours and "Remove area" | The area with its recipes |
| Area, as in feature 005 | New: "Add area", "Edit area", "Mark as done" at each step | A step |
| Step | Ready recipes, "Another colour", "I mixed my own" | Mixing; back to the area |
| Mixing | The paints with their drops, "Add a paint from your shelf", the mix next to the wanted colour, "One more drop would give" | Back to where it was opened |
| Shopping list | Needed paints, optional ones, for which project and area | Back |
| Edit project | Name, note, pictures, order of areas, "Finished", "Delete project" | Back |
| Mix a colour, from the shelf | Three ways to give a colour, ready recipes | Mixing; the shelf |

**What the user sees while outlining**

1. The picture, as large as the window allows, with a line around the area that is visible on every colour. Under it the other pictures, enlarging, and "Black and
   white".
2. One sentence that says what to do: "Brush over the part you want to paint."
3. The proposal after each stroke. The strokes themselves disappear.

**Defaults**

| Choice | Default |
| :---- | :---- |
| Picture for a new area | The one shown last |
| Surface | Not chosen |
| Colours | Shadow, base and highlight. One colour for an area below 5 % of the outlined miniature, as in feature 003. The user can change both |
| Kind of an added picture | Reference |
| Start of a mix | The recipe of the step, otherwise the best ready recipe |

The app does not lead to a next step and shows no delta E.

**States**

| State | What is shown |
| :---- | :---- |
| Empty | "New project" as the main action in an empty list. In a project without areas, the picture is ready for the first stroke |
| Loading | The stroke is visible at once. Recipes appear in their place when they are ready; the outline stays |
| Success | The new recipes themselves. After removing or replacing, a line with "Undo" |
| Partial | The area with those steps that could be planned, and why another is missing |
| Error | What failed, that nothing was changed, and what to do. What the user entered stays |

**Agent interface**: every outcome is available on both sides.

| User action in the app | Agent access |
| :---- | :---- |
| Create a project with pictures, without areas | Tool `project_save`. New: areas are optional |
| Outline an area; correct its outline, name, surface or colours; give its colour from another picture or a paint | Tool `project_replan`. New: a colour may be given as a picture and a point |
| Remove areas, also the last one; change their order | Tool `project_replan`. New: a project may have no areas |
| See today's shelf applied to open steps, before saving and after | Tool `project_replan` with `use_shelf` and `preview` |
| Keep the recipes as they are after the shelf changed | Nothing to do. New: the note that the user keeps them is saved and shown to both |
| Mark steps; choose a recipe; use an own mix; notes; rename; finish; reopen | Tool `project_update` |
| Add or remove pictures, change their name or kind | Tool `project_update` |
| Take back the last change of a project | New tool |
| Delete a project | Tool `project_delete` |
| Shopping list for all projects or one | Tool `project_shopping` |
| Recipes for a colour in a picture, a paint or a code | Tool `recipe_find`. New: a colour may be given as a picture and a point |
| See the colour of a mix, its difference from the wanted colour, and what one more drop gives | New tool. It saves nothing |
| Correct a paint or give its colour by hand | Tool `shelf_update` |
| Picture in black and white | In the images of `reference_plan` and `project_open` |

| Outcome of an agent tool that feature 005 did not have in the app | Way in the app |
| :---- | :---- |
| `reference_plan`: plan without saving | A project that can be deleted. Nothing is lost by saving |
| `reference_plan`, `project_open`: areas that look alike in brightness | "Black and white" at the picture, for the picture and for the planned colours |
| `project_open`: next step | What is not done is visible. The owner does not want the app to lead |
| `project_open`: paints to take from the shelf | "Only for" on the shelf, from feature 005 |
| `project_save`, `project_replan`, `project_update`, `project_delete`, `project_shopping` | Stories 1 to 5 |
| `recipe_find` for any colour | Story 6 |
| `shelf_update`: details, and a colour by hand | Story 6 |
| Share of an area in the whole miniature | The app works it out from the outlines. The user chooses the number of colours directly |
| Delta E | Words, as the constitution allows |

**Missing on one side after this feature**: nothing that has a result. Reading paint names from a photo of pots stays a skill of the agent; its
result, paints on the shelf, is reached in the app by typing codes.

## Requirements *(mandatory)*

### Functional Requirements

**Starting a project**

- **FR-001**: The user MUST be able to create a project in the app from a name and at least one picture, without an agent.
- **FR-002**: A project MUST be saved as soon as it is created, and after every completed change. There MUST be no separate step for saving a project.
- **FR-003**: A project without areas MUST be valid for app and agent.
- **FR-004**: Projects made or changed by the app and by the agent MUST be the same kind of project. Each MUST be able to continue the work of the other.

**Outlining**

- **FR-005**: After each stroke or click, the app MUST propose an outline that contains the marked place and similar places next to it.
- **FR-006**: The user MUST be able to add to an outline and to take away from it as often as needed. A place that the user has marked MUST NOT be changed by a
  later proposal, unless they mark it again.
- **FR-007**: Everything a stroke can do MUST also be possible with several single clicks, so that nothing needs dragging, and with the keyboard.
- **FR-008**: The user MUST be able to draw an outline by its corners, without a proposal.
- **FR-009**: One area MUST be able to have several separate outlines, all in one picture.
- **FR-010**: The user MUST be able to enlarge the picture and move it while outlining.
- **FR-011**: "Undo" MUST take back strokes and corners one by one.
- **FR-012**: The user MUST NOT need to follow an edge exactly to get a usable outline.

**Areas**

- **FR-013**: An area MUST need only an outline and a name. Everything else MUST have a default, and its recipes MUST be shown at once.
- **FR-014**: The user MUST be able to give the colour of an area by pointing at it in any picture of the project or by choosing a paint, independent of the
  picture in which the area is outlined. They MUST be able to add a picture at that place, for example one found on the internet, without losing the outline. The agent MUST
  be able to give the same colour by picture and point.
- **FR-015**: The user MUST be able to change outline, picture, name, surface and number of colours of an area, to remove it, and to change the order of areas.
- **FR-016**: A change of one area MUST NOT change the recipes of others. Done steps MUST keep their recipes, unless the user confirms that they are lost.
- **FR-017**: The user MUST be able to mark a step or a whole area as done and to take that back.
- **FR-018**: The user MUST be able to write, change and remove a note on a project and on an area.

**Recipes and mixing**

- **FR-019**: The app MUST show the ready recipes of a step next to each other as finished colours, and MUST let the user choose one with one press.
- **FR-020**: The user MUST be able to give a step another colour by pointing at it in a picture or by choosing a paint.
- **FR-021**: The user MUST be able to build a mix from owned, mixable paints by adding and taking away single drops, with at most 6 drops and 3 paints.
- **FR-022**: While mixing, the app MUST show the colour of the mix next to the wanted colour, both at least 120 points high, and the difference in words. It MUST
  also show the colour that one more drop of each paint in the mix would give.
- **FR-023**: Mixing MUST NOT change the project before "Use this mix". "Start again" MUST return to the mix at the start.
- **FR-024**: An own mix MUST be saved in lowest terms, and the former recipe MUST stay available.
- **FR-025**: The app MUST NOT offer sliders or a colour wheel.
- **FR-026**: The agent MUST be able to get the colour of a given mix, its difference from a wanted colour, and the results of one more drop, without saving anything. App
  and agent MUST get the same colours.
- **FR-027**: The user MUST be able to get ready recipes, and to mix, without a project, for a colour in a picture, a paint or a colour code.

**Shelf and shopping**

- **FR-028**: When today's shelf would change open steps, the app MUST show each with its recipe before and after, and MUST change them only when the user asks.
- **FR-029**: If the user keeps the recipes, the app MUST NOT ask again until the shelf changes the plan in another way.
- **FR-030**: The app MUST show the shopping list for all unfinished projects or for one, needed paints apart from optional ones, with project and area, and
  MUST be able to copy it as text.
- **FR-031**: The user MUST be able to correct name, range, type and colour of a paint. A colour given by hand MUST be marked as such, and removing it MUST bring back
  the measured or chart colour.

**Projects and pictures**

- **FR-032**: The user MUST be able to rename, finish, reopen and delete a project.
- **FR-033**: The user MUST be able to add pictures to a project, and to change their name and kind. Removing one MUST be refused, with the areas named, while areas are
  outlined in it.
- **FR-034**: The picture and the planned colours MUST each be available in black and white, to compare brightness.

**Safety**

- **FR-035**: Every change of a project except deleting it MUST be undoable with one press, with recipes, notes and progress as before. If somebody else has changed the
  project since, undoing MUST change nothing and say so. The agent MUST be able to take back the last change too.
- **FR-036**: Deleting a project MUST ask once and name the project, its done steps and its pictures.
- **FR-037**: Neither side MUST overwrite a change of the other. What the user entered MUST NOT be lost when a change is refused or saving fails.
- **FR-038**: The clarity, keyboard, language and safety rules of feature 005 MUST apply to everything new. The new texts MUST be complete in English and Russian.

This feature replaces FR-015 of feature 005 ("The app MUST NOT change projects") and the first assumption there.

### Key Entities

- **Project, area, step, recipe, picture, note**: as in feature 004. New: a project may have no areas, and remembers which shelf changes the user declined.
- **Outline**: one or more closed shapes in one picture. Strokes and clicks are only the way to it and are not kept.
- **Mix**: 1 to 3 owned paints with whole drops, and its predicted colour. Not saved until it is used for a step.
- **Last change**: what is needed to put a project back as it was before.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: The user has the recipes of the first area within 1 minute of pressing "New project".
- **SC-002**: The user outlines and names eight areas of one picture in 6 minutes.
- **SC-003**: On the three test renders, whose true edges are known, a user who corrects the largest mistake with each stroke gets, with at most 5 strokes per part, recipes
  that are near those of the exact outline for at least 85 % of the steps, and no step is missing. Near means what it means for recipes: a delta E00 of at most 5.
- **SC-004**: A proposed outline follows a stroke within 0.1 seconds, and recipes appear within 1 second.
- **SC-005**: The colour of a mix follows each added drop within 0.1 seconds.
- **SC-006**: For the same outlines, colours and mixes, app and agent give the same recipes, colours and shopping lists in all tests.
- **SC-007**: A project started in the app is continued by an agent and finished in the app, without any step lost or done twice.
- **SC-008**: Every row of both tables in "Agent interface" has been carried out in the app and by an agent, with the same result.
- **SC-009**: After undoing each kind of change, the project is the same as before in all tests.
- **SC-010**: The user plans and paints one miniature without an agent.
- **SC-011**: Every new action has been done with the keyboard alone and without dragging.

## Assumptions

- The outlines are proposed on the user's computer, without a network connection.
- The outlines were tested on the owner's photo and on renders made for the test. A single click mostly caught only a part of an area, a few strokes most of it. Parts of
  grey on grey are the hardest.
- A model often comes with grey renders from all sides, a render with a false colour for each printed part, and painted renders from few sides or none. Areas are then outlined where
  they are seen best, and their colours come from another picture, often one found on the internet, or a paint (FR-014).
- The owner paints from the renders supplied with a model, guesses some colours, and paints over what does not fit. So a recipe can be changed at any time, also for a
  done step, and no picture has to be exact.
- Pictures are what the user has: renders, box art and photos. Showing a 3D model file (STL) in the app and using it as a picture is a separate feature after this one. STL
  files contain a shape without colours, so FR-014 already prepares for it. Until then, a screenshot of the model can be added as a picture.
- Trying planned colours on a photo of the user's own miniature is a later feature.
- One area is outlined in one picture, as in feature 004.
- The agent keeps giving outlines as shapes and needs no strokes.
