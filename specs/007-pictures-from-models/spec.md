# Feature Specification: Pictures from 3D Models

**Feature Branch**: `007-pictures-from-models`

**Created**: 2026-12-29

**Status**: Draft

**Input**: User description: "load an STL file of a miniature, render it inside the app, turn it, and use the views as pictures of a project (the agent can do the same)"

## Clarifications

### Session 2026-12-30

- Q: Does pressing a part of the model outline the whole part? → A: No. One part, such as a body, has many details with different colours.
- Q: How is an area outlined in a picture of a model? → A: With the same brush as in other pictures, but it follows the grooves and edges of the shape instead of
  colours. Parts are only for showing and hiding.

> **Changed by feature 008**: the app shows the colours on the miniature and no longer shows or marks what is done. Where this
> document says otherwise, [feature 008](../008-paint-in-the-app/spec.md) applies.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Turn a model and take a picture of it (Priority: P1)

The user has the files they print a miniature from. They open them, see the assembled miniature, turn it until the cloak is visible, and take a picture. The picture
belongs to the project like any other.

**Why this priority**: this is the wish itself. The renders supplied with a model often miss a side, and the model has all of them.

**Independent Test**: start a project from the folder of a real model with many parts, take a picture of the front and one of the back, outline an area in each, and
open the project after the model folder was moved away.

**Acceptance Scenarios**:

1. **Given** a new or existing project, **When** the user chooses "From a 3D model" and picks one file, several files or a folder, **Then** all parts are shown together as
   one miniature.
2. **Given** a model on screen, **When** the user drags, presses an arrow or presses "Back", **Then** the model turns, and stays complete in view.
3. **Given** a model that lies on its side, **When** the user presses "Stand upright" until it stands, **Then** all named sides follow.
4. **Given** a view, **When** the user presses "Take picture", **Then** it is a picture of the project, named after the side, and the user can go on turning and take more.
5. **Given** a detail, **When** the user enlarges the model before taking the picture, **Then** the picture shows that detail.
6. **Given** pictures from a model, **When** the files of the model are gone, **Then** pictures, areas and recipes still work.

---

### User Story 2 - Outline details by their shape (Priority: P2)

The body is one file, but the belt, the gloves and the buttons get different colours. The user presses the lens of a helmet and gets the lens. They brush along the belt
and get the belt.

**Why this priority**: every recipe needs an outline. The brush of feature 006 follows colours, and a model has none, so it would follow light and shadow.

**Independent Test**: in pictures of three parts of the test model, outline ten named details, such as lens, goggles, glove, belt and boot, and compare them with outlines drawn by hand.

**Acceptance Scenarios**:

1. **Given** a picture of a model, **When** the user presses a detail that is bounded by grooves or edges, **Then** the proposed outline follows them.
2. **Given** a detail that falls into several pieces, such as a belt with its buckle, **When** the user brushes across them, **Then** they form one outline.
3. **Given** an outline that runs into a neighbour, **When** the user brushes there with "Take away", **Then** that piece leaves the outline.
4. **Given** a place without a groove, such as an eye that is only painted, **When** the user chooses "Draw", **Then** exactly the drawn shape is used.
5. **Given** a detail that continues into another file, such as a sleeve, **When** the user brushes across both, **Then** both are in the outline.
6. **Given** a model that is a single file, **When** the user outlines a detail, **Then** it works in the same way.

---

### User Story 3 - Show only some parts (Priority: P3)

The cape hides the legs, and one of the files is only an advertisement. The user hides both and takes the picture.

**Why this priority**: miniatures are printed, and often painted, in parts. Without this, some places cannot be shown from any side.

**Independent Test**: hide one part of a model with many parts, take a picture of what was behind it, then show everything again.

**Acceptance Scenarios**:

1. **Given** a model of several files, **When** it is shown, **Then** its parts are listed by file name.
2. **Given** the list, **When** the user hides a part, **Then** it disappears from the model and stays in the list.
3. **Given** a part, **When** the user presses "Only this", **Then** it is shown alone and fills the view. "Show all" brings the others back.
4. **Given** a model, **When** the user chooses "A colour for each part", **Then** each part has a different colour, and neighbouring parts can be told apart.
5. **Given** a model opened before in this project, **When** the user opens it again, **Then** the hidden parts and the upright position are as they were.

---

### User Story 4 - Paint an area that has no colour yet (Priority: P4)

The user outlines the cloak in a picture of the model. The model is grey, so the app asks which colour the cloak gets, and does not mix grey.

**Why this priority**: the pictures are useful without it, because a colour can already be given in another way. But recipes for the grey of the
model would be wrong without anybody noticing.

**Independent Test**: outline an area in a picture of a model, give its colour once from a painted render and once with a paint, and compare the recipes with those of an area outlined
in the painted render.

**Acceptance Scenarios**:

1. **Given** an outline in a picture of a model, **When** the user has not given a colour, **Then** the app asks for one, and offers another picture or a paint.
2. **Given** the only pictures are those of the model, **When** a colour is asked for, **Then** the user can add a picture there, without losing the outline.
3. **Given** a chosen colour, **When** the user presses "Show recipes", **Then** shadow, base and highlight are planned from that colour.
4. **Given** a picture of a model, **When** the user points at a colour in a picture, **Then** the pictures of models are not offered for it.

### Edge Cases

**Files**

- **A folder has the same part more than once under different names**: it is shown once, and the list names all files.
- **A file is not part of the miniature**, such as an advertisement: it is shown like every part. The user hides it.
- **Files prepared for printing, with supports**: their parts lie on the printing plate and do not form a miniature. They are shown as they are. If most of
  them lie in the same place, the app says that these may be print files and that the folder may have others without supports.
- **A folder without STL files, but with others**, such as `.lys` or `.3mf`: the app says which kinds it found and that it reads only STL.
- **A folder has STL files only in folders below it**: these folders are offered, and one is chosen.
- **One file is damaged**: it is named, and the rest is shown.
- **All files are damaged, empty or no STL**: nothing is opened, and the reason is named.
- **The model is larger than the limit**: the app names size and limit before it starts, and the user can choose fewer files.
- **The file is a text STL**: it is read like a binary one.
- **A part has holes or surfaces that face the wrong way**: it is shown without gaps where a surface exists.

**Turning and pictures**

- **The side called "Front" is not the front**: nothing in the file says where the front is. The user turns the model and presses "This is the front".
- **All parts are hidden**: "Take picture" is not available, and "Show all" is.
- **The same view is taken twice**: it is kept once, and the app says under which name, as for every picture.
- **The model files were moved or are on another computer**: opening the model again asks where they are. Everything else works.
- **The files changed since the last picture**: the present state is shown. Older pictures stay as they are.
- **The user leaves without taking a picture**: nothing is saved. In a new project the app goes back to the start of it.
- **The agent changes the project meanwhile**: the picture is added to the new state.

**Outlining**

- **The detail is very small**, such as a button: the user enlarges the picture. A picture of the enlarged model shows more of it.
- **A soft fold looks like an edge, or an edge is too soft**: the proposal has too much or too little. The next stroke corrects it, as in other pictures.
- **Two details touch in the picture but not on the model**, such as a hand in front of the cape: the outline stops where the nearer one ends.
- **The files of the model are gone**: the brush still follows the shape in the pictures already taken.

**Colours**

- **The agent plans an area in a picture of a model without a colour**: nothing is saved, and the answer says how to give one.
- **An older picture, such as a screenshot of a model, was added by hand**: it stays an ordinary picture. The app cannot know that its grey means nothing.

## UX Design

**Situation and goal**: before painting, at the computer, with the files of the model at hand. The user wants to see a place that no supplied render shows, and to plan
colours for it.

**Shortest paths**

| Goal | Path |
| :---- | :---- |
| New project from a model | "New project", name, "From a 3D model", folder, "Take picture", "Done" |
| Another side | "Add picture", "From a 3D model", "Back", "Take picture", "Done". The folder is known |
| A place behind another part | The part in the list, "Hide", "Take picture" |
| A recipe for a place on the model | Outline, name, colour from a picture or a paint, "Show recipes" |

**Outlining in a picture of a model**: the screen, the words and the controls are those of feature 006. Only what the brush follows is different, and the user does not have to
choose it.

**The model screen**

1. The model, as large as the window allows. It starts from the front, complete, in light grey on a dark ground, lit from the upper left of the viewer.
2. Under it: "Front", "Back", "Left", "Right", "Top", arrows to turn in steps, enlarging, "Take picture" as the main action.
3. On the right: the parts with "Hide" and "Only this", "Show all", "A colour for each part", "Stand upright", "This is the front".
4. After a picture was taken: a small copy of it with its name. The newest one has "Undo". The model stays where it is. If the picture had just created the project, "Undo" removes the
   project again.

**The pictures of a project**: in the project settings, a picture of a model says so, with the side and the hidden parts, also after it was renamed. The folder can be read there too.

**Defaults**

| Choice | Default |
| :---- | :---- |
| Position | As in the file, with the direction up that makes the miniature stand, as far as the app can tell |
| Parts | All shown |
| Colour | Grey |
| Name of the picture | The side, such as "Front" or "Front left". A number is added if the name is used |
| Kind of the picture | Reference |
| Folder | The one used last in this project |

**States**

| State | What is shown |
| :---- | :---- |
| Empty | No model chosen: which files work, and "Choose folder", "Choose files" |
| Loading | How many of the parts are read, and "Cancel" |
| Success | The model; the small copy of each picture taken |
| Partial | The readable parts, and which files could not be read and why |
| Error | What failed, that the project was not changed, and what to do |

**Agent interface**: every outcome is available on both sides.

| User action in the app | Agent access |
| :---- | :---- |
| Open a model; see its parts, and which files could not be read | New tool. It saves nothing, and returns pictures and the names of the parts |
| Turn, enlarge, stand upright, choose the front | The same tool: a named side or angles, what to show large, which way is up. Without these, it returns the four sides in one picture |
| Hide parts, show only some, a colour for each part | The same tool |
| Take a picture | Tools `project_save` and `project_update`. New: a picture may be a view of a model in place of a file |
| Outline a detail by its shape | Tools `project_save`, `project_replan` and `reference_plan`, with a shape as today. New: the agent may give places on the detail, and gets the outline that the brush would give |
| Be asked for the colour of an area in a picture of a model | Tools `project_save`, `project_replan` and `reference_plan`. New: they refuse such an area without a colour, and say how to give it |
| See which pictures come from a model, from which side, with which parts | Tool `project_open`. New: this information |

**Missing on one side after this feature**: nothing. The agent works with single pictures and does not see the model move; it can ask for as many views as it needs.

## Requirements *(mandatory)*

### Functional Requirements

**Opening a model**

- **FR-001**: The user MUST be able to open one STL file, several, or all STL files of a folder, both in the binary and in the text form.
- **FR-002**: Parts MUST be shown in the positions given in their files, so that parts made for each other form the assembled miniature.
- **FR-003**: Files with the same content MUST be shown as one part.
- **FR-004**: A file that cannot be read MUST be named with the reason, and MUST NOT prevent the others from being shown.
- **FR-005**: The app MUST NOT change the files of a model.
- **FR-006**: A model with up to 10 million triangles and 1 GB MUST open. For a larger one the app MUST name the limit before reading it.

**Looking at it**

- **FR-007**: The user MUST be able to turn the model in every direction, to enlarge it, and to move the enlarged part.
- **FR-008**: The user MUST be able to reach front, back, left, right and top with one press each.
- **FR-009**: Everything that dragging does MUST also be possible with single presses and with the keyboard.
- **FR-010**: The user MUST be able to say which way is up and which side is the front. The project MUST remember both.
- **FR-011**: Folds, edges and hollows MUST be recognisable from every side, also from behind and from below.
- **FR-012**: The user MUST be able to hide single parts, to show one alone, and to show all again.
- **FR-013**: The user MUST be able to give each part a different colour, to tell the parts apart. These colours MUST NOT be used as wanted colours.

**Pictures**

- **FR-014**: The user MUST be able to take any number of pictures of a model, for a new project and for an existing one.
- **FR-015**: A picture MUST show what the screen shows, without its controls and without empty borders, and at least 2000 pixels on its longer side. What an enlarged view shows MUST NOT depend on the size
  of the window.
- **FR-016**: A picture of a model MUST work like every other picture of a project: outlining, renaming, black and white, removing, undoing.
- **FR-017**: A project MUST work completely without the files of the model. Only taking further pictures needs them.
- **FR-018**: The project MUST remember where the model is, and for each picture the side and the parts shown. If the model is not there, the app MUST ask for its place. The user MUST be able to see
  folder, side and hidden parts of each picture.
- **FR-019**: In a picture of a model, the proposed outline MUST follow grooves, edges and the borders of nearer things, and MUST NOT follow light, shadow or the borders of files.
  Everything else about outlining, FR-005 to FR-012 of feature 006, MUST apply unchanged.

**Colours**

- **FR-020**: The app and the agent's tools MUST NOT plan recipes from the grey or the part colours of a picture of a model in a project or a plan. They MUST ask for a colour from another picture or for a paint.
  Not covered: a file given to the tool `recipe_find`, because a file does not say that it shows a model. The instructions for the agent MUST say not to do this.
- **FR-021**: Where the user points at a colour, pictures of models MUST NOT be offered.

**Both sides**

- **FR-022**: For the same files, side and parts, app and agent MUST get the same picture. The agent MUST get it without a display.
- **FR-023**: The agent MUST be able to outline a detail by naming places on it and places beside it, and MUST get the same outline as the brush.
- **FR-024**: The clarity, keyboard, language and safety rules of features 005 and 006 MUST apply to everything new. The new texts MUST be complete in English and Russian.

### Key Entities

- **Model**: one or more STL files that belong together, where they are, which way is up, where the front is, and which parts are hidden. Belongs to a project. The files are not copied.
- **Part**: the shape in one file, with the name of the file.
- **View**: a side of the model, how large it is shown, and the parts shown.
- **Picture**: as in feature 004. New: it may come from a view of a model.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: The user has the first picture of a model in a new project within 1 minute of pressing "New project".
- **SC-002**: The owner's test model, with 21 parts and 3.8 million triangles, is on screen within 3 seconds of choosing its folder.
- **SC-003**: While that model is turned, the picture follows within 0.1 seconds.
- **SC-004**: The parts of the test model form the same miniature as in the renders supplied with it, seen from at least three sides.
- **SC-005**: For the same views, the pictures of app and agent are the same in all tests.
- **SC-006**: In all tests, no recipe comes from the grey or the part colours of a model.
- **SC-007**: After the model folder is moved away, everything in the project works except taking further pictures.
- **SC-008**: Every row of "Agent interface" has been carried out in the app and by an agent, with the same result.
- **SC-009**: Every new action has been done with the keyboard alone and without dragging.
- **SC-010**: In pictures of the test model, ten named details that are bounded by grooves or edges are outlined with at most 3 strokes each, and each outline overlaps the one drawn by hand by at
  least 85 %.
- **SC-011**: A proposed outline follows a stroke within 0.1 seconds, as in feature 006.
- **SC-012**: The user plans one miniature with at least one side that no supplied render shows.

## Assumptions

- The owner has the STL files of what they print. This was checked with one of their models: 21 different parts, each in its place, form the complete diorama when shown together. One more
  shape, found three times under different names, is an advertisement of a website.
- The same model also comes with files prepared for printing. Their parts lie tilted, with supports, and on top of each other. Assembling them is not part of this
  feature.
- STL files hold only shapes: no colours, no size unit, no direction up and no front. In the test model another axis points up than is usual for printing.
- A trial with this model, without any optimisation, read all parts in 0.05 seconds and drew one view of 700 by 700 points in 0.06 seconds, so SC-002 and SC-003 are within reach.
- A second trial looked for details in one view each of three parts, from the shape alone, in at most 0.1 seconds. Lenses, goggles, helmet rim, gloves, straps, buckle and
  boot came out as separate pieces. A belt fell into several pieces, single fingers were split from a glove, and a scarf ran into the chest. So strokes that join and take away stay necessary.
- Model files are large (223 MB in the test model, the advertisement included). So the project remembers where they are and does not copy them. The cost: on another computer their place has to be given once
  before further pictures can be taken.
- One area is outlined in one picture, as in feature 004. A cloak seen from the front and from the back is one area with one recipe, outlined where it is seen best.
- Not part of this feature: other file kinds (3MF, OBJ, files of slicing programs), showing the planned colours on the model, moving parts against each other, and anything
  that changes or prints a model.
- Showing the planned colours on the model would be a natural next feature, because the parts are known.
