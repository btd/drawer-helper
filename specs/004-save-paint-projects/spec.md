# Feature Specification: Save Paint Plans as Projects

**Feature Branch**: `004-save-paint-projects`

**Created**: 2026-12-29

**Status**: Draft

**Input**: User description: "save paint plans as projects"

## Clarifications

### Session 2026-12-29

- Q: Can a project hold other pictures, such as more references or the user's own photos? → A: Yes: more references, photos
  of the user's own model, and progress photos.
- Q: Is the whole plan measured from one main picture? → A: No. One picture does not show all sides, and some details and
  colours are clearer from another angle. Each area is measured in the picture that shows it best.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Save a plan and open it again (Priority: P1)

The user has planned a miniature with an agent and is happy with it. They say "save this as Knight". Days later, in a
new conversation, they say "open the knight" and get the same plan: areas, recipes in painting order and pictures.

**Why this priority**: a plan exists only in its conversation today. Painting takes several sessions, and a mix that
cannot be found again cannot be repeated.

**Independent Test**: save a plan, start a new conversation, and open it. Every area, step and recipe is the same.

**Acceptance Scenarios**:

1. **Given** a finished plan, **When** the user asks to save it under a name, **Then** it is saved with the
   recipes that were shown, unless the shelf changed in between. Then the agent says what differs.
2. **Given** a saved project, **When** the user asks for it in a new conversation, **Then** its areas, recipes, notes,
   area pictures and plan picture are shown, without the original conversation or picture file.
3. **Given** several projects, **When** the user asks which ones there are, **Then** each is listed with its name, its
   progress and when it was last changed.
4. **Given** a plan in which the user prefers an offered alternative for a step, **When** it is saved, **Then** that
   recipe is the recipe of the step.
5. **Given** a name that is already used, **When** the user saves another plan under it, **Then** nothing is replaced
   until the user chooses to replace it or gives another name.

---

### User Story 2 - Plan from several pictures and keep them together (Priority: P2)

The user adds more pictures to a project: another angle of the reference, a photo of their own primed model, or a photo
of how far they got. In a later conversation the agent can look at them again.

The plan uses all pictures: the cloak is measured from the back view, the face from a close-up.

**Why this priority**: one picture rarely shows every side, so a plan from one picture is often incomplete. A project
already works for the areas that one picture shows.

**Independent Test**: plan one area from a front view and one from a back view in the same plan and save it. Delete the
originals, open the project in a new conversation, and look at both pictures.

**Acceptance Scenarios**:

1. **Given** a project, **When** the user adds a picture and says what it shows, **Then** a copy is kept with its kind, a
   short label and the date it was added.
2. **Given** a project with added pictures, **When** it is opened, **Then** they are listed by kind and label. Only those
   that areas are measured in are shown.
3. **Given** an added picture, **When** the user or the agent wants to see it, **Then** it is shown.
4. **Given** a photo of the user's own model, **When** the plan is made or changed, **Then** the agent judges from it which areas
   are textured or flat, and says so.
5. **Given** a front and a back view, **When** the user plans the miniature, **Then** there is one plan with one shopping list,
   and each area says which picture it was measured in.
6. **Given** a project, **When** the user adds a picture and says "take the cloak from this one", **Then** the cloak is measured
   there, and the other areas stay as they are.
7. **Given** an area visible in several pictures, **When** the plan is made, **Then** the agent picks the picture that shows its
   colour most clearly, says which, and the user can choose another.
8. **Given** an added picture, **When** the user removes it, **Then** only the project's copy is deleted, after confirmation.

---

### User Story 3 - Continue painting where I stopped (Priority: P3)

At the painting desk the user says "the cloak shadow is done". Later they ask "what's next on the knight?" and get the
next step with its recipe. They can change the plan while they paint, without losing what is already on the model.

**Why this priority**: it makes the saved plan useful during painting, but a saved plan already helps without it.

**Independent Test**: mark two steps as done and open the project in a new conversation. They are marked, and the next
step is the first one that is not done.

**Acceptance Scenarios**:

1. **Given** a project, **When** the user says that a step or a whole area is done, **Then** it is marked and stays so
   until the user takes it back.
2. **Given** a project with steps left, **When** the user asks what is next, **Then** the first step in painting order
   that is neither done nor optional is shown with its recipe. Open optional steps before it are named.
3. **Given** a project with done steps, **When** the user changes one area, **Then** the other areas and all done steps
   keep their recipes and marks.
4. **Given** paints bought, removed or measured since saving, **When** the project is opened, **Then** its recipes are
   unchanged, and the user is told which steps are affected.
5. **Given** such a project, **When** the user asks to update it, **Then** the changes are shown first, and saving them
   changes only steps that are not done.
6. **Given** something worth remembering, such as "added a drop of water", **When** the user says it, **Then** it is
   saved as a note on the project or on an area.

---

### User Story 4 - One shopping list for everything planned (Priority: P4)

Before ordering, the user asks "what do I need for all my projects?" and gets one list.

**Why this priority**: the user orders in bulk to get free delivery. One project's list is already part of its plan.

**Independent Test**: save two projects that need the same missing paint. It is listed once and names both.

**Acceptance Scenarios**:

1. **Given** several unfinished projects, **When** the user asks what to buy, **Then** each paint that is not owned is
   listed once, with the projects, areas and steps it is for. Needed and optional paints are apart.
2. **Given** a listed paint that the user has since put on the shelf, **When** they ask again, **Then** it is gone from
   the list, and its steps can be painted with it.
3. **Given** done steps or finished projects, **When** the list is made, **Then** they add nothing to it.

### Edge Cases

- **The same picture file is added twice**: it is kept once, areas use it under its first label, and the user is told.
- **A picture in an unsupported format, such as HEIC**: it is not added, and the error names the accepted formats.
- **A copied picture is missing or damaged**: it is named; the project and its other pictures still work.
- **An area is measured in another picture than before**: this changes the plan. The rules for changing a plan apply.
- **The same area looks different in two pictures**: it is measured in one of them. Colours from several pictures are never
  mixed, because their light differs.
- **Areas from pictures with different scale or light**: their sizes in the pictures cannot be compared, so the agent gives their
  approximate share of the miniature. The user is told that contrast between areas from different pictures is less certain.
- **A picture that areas are measured in is removed**: it stays, and the user is told which areas. They can be taken
  from another picture or get a colour first.
- **The original picture was moved or deleted**: the project still opens with all its pictures.
- **A paint of a recipe is no longer owned**: the step keeps its recipe, is marked, and the paint is on the shopping list.
- **A paint's measured colour changed**: the recipe stays, and the user is told how far its predicted colour moved
  if the difference is visible.
- **An area with done steps is removed, or the whole project is replaced**: the user is told which done steps would be lost, and
  confirms first. Any other change keeps them.
- **The user changes the recipe of a done step**: allowed when they name that step, because it records what was used.
- **A recipe of the user's own that breaks the drop rules**: it is saved as a note.
- **A name that matches several projects, or none**: the possible projects are listed.
- **All steps that are not optional are done**: the agent offers to mark the project as finished. A finished project can be opened
  and continued.
- **Several miniatures painted the same way**: one project. A done step means that it is done on all of them; the number
  can be a note.
- **Two conversations change the same project**: the second is told that the project changed and must be read again.
- **A project file is damaged or was edited by hand with a mistake**: it is named with the problem and left as it is; the
  other projects still work.
- **Disk full or folder not writable**: the user is told that nothing was saved, and the previous state stays.
- **No projects yet**: the user is told how to plan and save one.

## UX Design

**Situation and goal**: the user sits at the painting desk with a brush in hand, days after planning. They want to know
what to mix next, without searching old conversations.

**Shortest path**: "save this as Knight" after planning, then "what's next on the knight?" at the desk. The agent offers
to save a plan once, when the user seems happy with it, and never saves without being asked or agreed to.

**What the user sees**

- **After saving**: the name, the number of areas and steps, and any paint still to buy. One line each.
- **When opening a project**, in this order:
  1. The plan picture, with done steps marked, and one area picture per picture that areas are
     measured in. Each has its black-and-white copy.
  2. What changed on the shelf since saving, only if it affects the project.
  3. Progress and the next step with its recipe.
  4. All areas with their steps in painting order: done, open or optional, with recipe and notes.
  5. What is still to buy, and which paints to take from the shelf for the open steps.
  6. Added pictures as one line per kind, such as "2 progress photos".
- **When asking what is next**: only that step, its recipe, its colour next to the area in its picture, and what follows.
- **When marking a step**: one line with what was marked and what is next.
- **List of projects**: unfinished ones first, last changed first, with progress such as "5 of 14 steps". No pictures.

**States**

| State | What is shown |
| :---- | :---- |
| Empty | No projects yet, and how to plan and save one |
| Loading | None needed: results arrive within the time in SC-004 |
| Success | As above |
| Partial | Readable projects as usual; damaged ones with file and problem |
| Error | What is wrong, that nothing was changed, and how to correct the request |

**Agent interface**: names are proposals for the plan.

| User action | Agent access | Input | Result |
| :---- | :---- | :---- | :---- |
| Plan from several pictures | Tool `reference_plan` of feature 003, extended | As before, and for each area which picture it is measured in | One plan, with one area picture per picture |
| Save a plan | Tool `project_save` | Name; the plan request; optionally chosen recipes; whether to replace | The saved project |
| Change the plan of a project | Tool `project_replan` | Name; only what changes; whether to only show the changes | What would change or was changed |
| List projects | Tool `project_list` | None | Names, progress, dates, damaged files |
| Open a project, ask what is next | Tool `project_open` | Name | The project, its next step, shelf changes, area pictures and plan picture |
| Mark steps, choose or record a recipe, add notes, rename, finish or reopen | Tool `project_update` | Name and the changes | What changed and the next step |
| Update to today's shelf | Tool `project_replan` | Name; whether to only show the changes | What would change or was changed |
| See what to buy for all projects | Tool `project_shopping` | Optionally some project names | One list, needed and optional |
| Add, relabel or remove a picture | Tool `project_update` | Name; picture file, kind and label, or which picture to change or remove | What changed |
| Look at an added picture | Tool `project_picture` | Name and which picture | The picture |
| Delete a project | Tool `project_delete` | Name | What was deleted |

The Claude plugin guides the agent through saving, continuing and updating. There is no desktop interface in this feature.

## Requirements *(mandatory)*

### Functional Requirements

**Saving and opening**

- **FR-001**: The user MUST be able to save a plan under a name through an agent. A plan MUST be saved only when the user
  asks for it or agrees to it.
- **FR-002**: The saved recipes MUST be worked out by the tool from the plan request, never copied from the agent's text.
  The saved recipes MUST be part of the result, so that the agent can tell the user about differences.
- **FR-003**: A project MUST keep everything needed to show it again and to change it: areas with their picture and position, given colours
  and surfaces, steps, colours, recipes with their predicted colour and error, offered alternatives, paints to buy, notes
  and progress.
- **FR-004**: A project MUST keep its own copy of every picture that areas are measured in. The originals MUST NOT be changed.
- **FR-005**: The user MUST be able to choose an offered alternative as the recipe of a step.
- **FR-006**: Names MUST be unique, ignoring upper and lower case. Replacing a project MUST need an explicit choice.
- **FR-007**: The user MUST be able to list, open, rename and delete projects. Deleting removes the project and its copies
  of all pictures, and the agent MUST ask for confirmation first.
- **FR-008**: Opening a project MUST show the saved recipes, not newly calculated ones.

**Painting**

- **FR-009**: The user MUST be able to mark one step, several steps or a whole area as done, and take it back.
- **FR-010**: The next step MUST be the first step that is neither done nor optional: areas in the order of the plan, and
  within an area shadow, base, highlight. Open optional steps of the same area that come before it MUST be named. If only
  optional steps are open, the result MUST say so and name them.
- **FR-011**: The user MUST be able to replace the recipe of a step with their own from owned paints, within the rules for
  drops and number of paints. The tool MUST give its predicted colour and error. It MUST be shown as the user's own.
- **FR-012**: Notes MUST be possible on a project and on an area.
- **FR-013**: The user MUST be able to mark a project as finished and to reopen it.

**Several pictures**

- **FR-027**: The user MUST be able to add pictures to a project, each with a kind and a short label. Kinds are reference, own
  model and progress.
- **FR-028**: The project MUST keep an unchanged full-size copy of each added picture. The original MUST NOT be changed.
- **FR-029**: Opening a project MUST list the added pictures and show only those that areas are measured in. Each MUST be shown on request, upright and,
  if needed, reduced for display.
- **FR-030**: The user MUST be able to change the kind and label of an added picture and to remove it, unless areas are
  measured in it. The agent MUST ask for confirmation before removing.
- **FR-031**: Adding a picture alone MUST NOT change colours, recipes or progress. They change only when an area is measured in it.
- **FR-032**: Each measured area MUST be measured in exactly one picture, and different areas of a plan MAY use different ones. This
  MUST work with and without a project. A request with one picture MUST give the same plan as before.
- **FR-033**: The plan MUST name the picture of each area, and MUST include an area picture for each picture used.
- **FR-034**: Sizes of areas in different pictures MUST NOT be compared to work out their share of the miniature. An area whose share
  is unknown for this reason MUST be marked as estimated, unless the agent gives it.
- **FR-035**: Any added picture MAY be used to measure an area. The agent MUST use references unless the user names another picture.

**Changes to plan and shelf**

- **FR-014**: Changing the plan of a project MUST leave done steps and unaffected areas as they are. If a change would
  remove a done step, nothing MUST be saved until the user confirms it. Recording another recipe for a done step that the user names
  counts as confirmed.
- **FR-015**: On opening, the tool MUST compare the project with the current shelf and name the open steps for which a
  paint is no longer owned, a paint to buy is now owned, or the predicted colour moved visibly. "Visibly" is a named value
  set in the plan.
- **FR-016**: Recipes MUST change only when the user asks for it. The user MUST be able to see the changes before they are saved.
- **FR-017**: A step that was waiting for a paint to buy MUST be shown as paintable with it as soon as it is owned, unless the user
  chose another recipe for it. A chosen recipe MUST make the suggested paint optional.

**Shopping list**

- **FR-018**: One list MUST combine the paints that are not owned for all open steps of unfinished projects, or of the
  projects the user names. Each paint MUST appear once and name its projects, areas and steps.
- **FR-019**: A paint MUST be needed if any open step needs it; otherwise it is optional. Existing shopping rules apply.

**Safety and guidance**

- **FR-020**: Projects MUST be stored as local, readable files next to the shelf. They MUST NOT be sent anywhere by the tool.
- **FR-021**: A failed or interrupted save MUST leave the previous state intact.
- **FR-022**: A change made elsewhere since the project was read MUST NOT be overwritten silently.
- **FR-023**: A damaged project MUST be reported with its file and problem, MUST NOT be changed, and MUST NOT block the others.
- **FR-024**: Working with projects MUST NOT change the shelf or the saved swatch readings.
- **FR-025**: The Claude plugin MUST guide the agent to offer saving, find a project by what the user calls it, and confirm
  deletions and lost progress.
- **FR-026**: Errors MUST state the cause and how to correct the request.

### Key Entities

- **Project**: a saved paint plan with a name, copies of its pictures, notes, progress, dates and whether it is finished.
- **Area, step and paint plan**: as in feature 003. A saved step also has its chosen recipe, whether that is the user's own,
  and whether it is done.
- **Added picture**: a copy of a further reference, a photo of the user's own model or a progress photo, with its label and date.
- **Shelf change**: a difference between a saved recipe and the current shelf that affects an open step.
- **Combined shopping list**: paints to buy for open steps of several projects.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A project opened in a new conversation has the same areas, steps, recipes and marks as when it was saved, in
  all tests, also after the shelf changed and the original picture was deleted.
- **SC-002**: From a new conversation, the user gets the next step with its recipe from one message.
- **SC-003**: Updating or changing a project never changes a done step without confirmation, in all tests.
- **SC-004**: With 50 projects on a shelf of 100 mixable paints, the list and the combined shopping list each arrive within
  2 seconds, and opening a project with areas from up to 3 pictures within 5 seconds.
- **SC-005**: Each paint to buy appears exactly once in the combined list, in all tests.
- **SC-006**: After a save is interrupted at any point, every project is complete in its old or new state, in all tests.
- **SC-008**: An added picture can be seen in a new conversation after its original was deleted, and its copy is identical to the
  original file, in all tests.
- **SC-009**: A plan with areas from three pictures measures every area with the same colours as a plan from that picture alone, in
  all tests.
- **SC-007**: The user paints the first real project over at least two sessions without searching an old conversation for
  a recipe.

## Assumptions

- A project is one paint scheme, usually for one miniature. Groups of projects, such as an army, can come later.
- Saved recipes stay fixed, because paint already on the model has to be matched later. This matters more than using the
  best recipe of today.
- Copies of pictures are worth their disk space, because downloaded pictures are often moved or deleted. Phone photos of a few
  megabytes, five per project, make about 1 GB for 50 projects.
- Full-size photos of the user's own model are kept, because trying colours on them may come later.
- Areas are painted in the order of the plan. The user can do them in any order by marking what is done.
- The tool does not know how much paint is left in a pot, so amounts are not part of the shopping list.
- One user works with the projects, possibly in several conversations and from Windows and WSL.
- This feature builds on and extends the plan of feature 003, the recipes and shelf of feature 001 and the measured colours of feature 002.

**Out of scope**: groups of projects, comparing progress photos with the plan, correcting
different light between pictures, painting time, paint amounts, a printed card for the desk, ready
colour schemes, sharing projects with others, going back to older versions of a project, and a desktop interface.
