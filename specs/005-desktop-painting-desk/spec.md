# Feature Specification: Desktop Painting Desk

**Feature Branch**: `005-desktop-painting-desk`

**Created**: 2026-12-29

**Status**: Draft

**Input**: User description: "desktop painting desk: open projects, see the next step with its picture and recipe, mark steps as done, view the shelf. Keep UI colors and all elements clearly distinguashable, also remember UX"

## Clarifications

### Session 2026-12-29

- Q: When is the app checked on Windows? → A: Later. No Windows machine is available now, so this does not hold up the feature.
- Q: Where is the project itself, and how does the user switch pictures? → A: The project is its own place with two views: recipes and
  pictures. Pictures are switched with one press, next to the recipes and in the large view.
- Q: Does the app lead through the steps? → A: No. It shows the whole project, and the user looks up what they want in any order. It shows what is done and what is not, but has no next
  step and no marking. The agent guides and keeps the progress. This replaces "see the next step" and "mark steps as done" of the input.
- Q: How should it look? → A: Modern, like the Zed editor: side bar, tabs and thin lines. The behaviour
  follows proven patterns such as those of the Cloudscape design system, without copying it.
- Q: Can the app be translated? → A: Yes. All its texts can be translated from the start. The first version contains English and Russian.
- Q: Dark or light? → A: Dark only.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Look up recipes of a project (Priority: P1)

The user sits down to paint and starts the app. It opens the project they last looked at, with every area and the recipe of each of its steps:
paints in drops, the colour they should give, and where the area is on the miniature.

**Why this priority**: this is what the user needs at the painting desk. Today it needs a conversation, and the pictures arrive as file links.

**Independent Test**: save a project with an agent, open it in the app, and mix any recipe of it without asking the agent.

**Acceptance Scenarios**:

1. **Given** saved projects, **When** the user starts the app for the first time, **Then** all projects are listed with name and progress,
   unfinished ones first.
2. **Given** a project that was open when the app was closed, **When** the app starts again, **Then** that project is shown.
3. **Given** an open project, **When** its recipes are shown, **Then** each area has all its steps from dark to light, each with its recipe and the
   predicted colour next to the wanted colour.
4. **Given** an open project, **When** the user picks an area, **Then** its recipes are in view and the area is outlined in the picture beside them.
5. **Given** steps that the agent has marked as done, **When** the project is shown, **Then** they are marked as done, and their recipes stay readable.
6. **Given** a step whose paint is no longer owned, **When** it is shown, **Then** the paint is labelled "not owned", and the saved recipe is
   unchanged.
7. **Given** the agent changes the open project, **When** the change is saved, **Then** the app shows the new state without a restart.
8. **Given** an open project, **When** the user wants another one, **Then** they reach it with two presses: "Projects", then its name.

---

### User Story 2 - Look at the pictures (Priority: P2)

The user wants to see a detail or another side of the miniature while painting.

**Why this priority**: some details are only visible from one side. The recipes already help without it.

**Independent Test**: open a project with three pictures and look at each, small next to the recipes and large.

**Acceptance Scenarios**:

1. **Given** a project with several pictures, **When** the user presses the name of another picture next to the recipes, **Then** it is shown there,
   and the recipes stay. The picture in which the chosen area was measured is marked.
2. **Given** an open project, **When** the user opens "Pictures" or presses "Show large", **Then** one picture is shown large with its outlines, and
   all others, including added photos, can be reached with one press by their label.
3. **Given** a picture with outlines, **When** the user hides them, **Then** the picture is shown without them.

---

### User Story 3 - See colours and paints together (Priority: P3)

The user wants to know how the colours look together and which paints to put on the desk.

**Why this priority**: it helps before painting. Each recipe can be used without it.

**Independent Test**: open a project and put out its paints from the list alone.

**Acceptance Scenarios**:

1. **Given** an open project, **When** the user looks at its recipes, **Then** the base colours are shown in the proportions of the areas, together
   with a black-and-white copy.
2. **Given** open steps, **When** the user looks at the paints, **Then** paints to take from the shelf and paints to buy are listed apart.

---

### User Story 4 - View the shelf (Priority: P4)

The user wants to see which paints they own, for example to check a code or find a brown.

**Why this priority**: the agent can already answer this, and painting works without it.

**Independent Test**: find a paint by its code and by part of its name, and compare the number of paints with the agent's list.

**Acceptance Scenarios**:

1. **Given** paints on the shelf, **When** the user opens the shelf, **Then** each owned paint shows its colour, code, name, range and type, and
   whether its colour comes from the user's swatches or the vendor's chart.
2. **Given** the shelf, **When** the user types part of a code or name, **Then** only matching paints are shown.
3. **Given** a metallic, wash, primer or varnish, **When** it is listed, **Then** its type is written out and it is marked as not for mixing.
4. **Given** an open project, **When** the user looks at the shelf, **Then** the paints that its open steps need are marked.

### Edge Cases

- **No projects yet**: the app says how to plan and save one with the agent, and offers the shelf.
- **Empty shelf**: the app says how to add paints with the agent.
- **A project file is damaged**: it is listed with its file and problem. The others work.
- **The shelf file is damaged**: the file and the problem are shown. Projects are not shown with wrong ownership; the app tries again when the
  file changes.
- **A picture is missing or cannot be read**: its place says so. The recipes are still shown.
- **The agent changes a recipe that the user is looking at**: the new recipe is shown in the same place, and the app says what changed.
- **The open project is deleted or renamed elsewhere**: a renamed project stays open under its new name. A deleted one leads back to the list
  with a message.
- **The recipe is a single paint, or a paint that cannot be mixed**: it is shown as "unmixed".
- **There is no recipe, because only buying helps**: the paint to buy is shown as "not owned" in place of the recipe.
- **The paint to buy has been bought since**: it is shown as the recipe, as in feature 004.
- **The colour is outside what the paints can reach**: the wanted colour of the picture is shown too, with "less vivid than the picture".
- **A paint colour is almost the same as the background or as a control**: every colour sample has a border that is visible on it and on the
  background.
- **A very small window, or a second screen with other scaling**: the recipes stay visible; other parts move below or scroll.
- **The app is started twice**: both show the same state.
- **Finished projects**: they are listed last and can be opened.

## UX Design

**Situation and goal**: the user stands or sits at the painting desk. One hand holds the model, the other a brush or a wet palette. The
screen is about an arm's length away. They look up for a few seconds, need one recipe, and look down again.

**Shortest path**: start the app, find the area, read the recipe, paint. No click is needed before the recipes are visible.

**Sketch**: [ux-sketch.html](ux-sketch.html) is clickable, with two invented projects. It fixes the places, how to move between them and
what is most prominent, not exact sizes.

**Places and ways between them**

| Place | Shows | Leads to |
| :---- | :---- | :---- |
| Projects | All projects with progress | A project |
| Project: Recipes | Colours together, all areas with their recipes, one picture, paints | Any area; any picture; the large picture |
| Project: Pictures | One picture large, labels of all others | Any picture |
| Shelf | Owned paints and search | – |

"Projects", "Shelf" and the open project by its name are always reachable in the side bar.

**What the user sees**

- **Side bar, always**: "Projects" and "Shelf" with their counts, then the open project with its name, progress and areas. The current place is
  clearly marked. In a narrow window the areas are left out here.
- **Project**: two tabs, "Recipes" and "Pictures".
- **Recipes**, most prominent first:
  1. One box per area. In it, one row per step, from dark to light: the step, one line per paint with drops as number and as dots, the
     paint's colour, code and name.
     An area with a single step is one element: the area's name, its state and the recipe, without a separate step name such as "base".
     The side bar then shows "done" or "open" for it instead of a count.
  2. In the same row, the predicted colour next to the wanted one, as spheres, with the difference in words. The delta E is smaller.
  3. Beside the boxes, the picture with the chosen area outlined. Below it, all pictures of the project by label, and "Show large". It stays in
     view while the recipes scroll.
  4. Above the boxes, a flat strip with the colours together and its black-and-white copy.
  5. At the end, paints to take from the shelf and to buy.
  6. Notes, alternatives and what changed on the shelf, at the area they belong to, when there are any.
- **Projects**: name, progress and last change, unfinished ones first.
- **Shelf**: search on top, paints grouped by range, in the order of their codes. The heading counts the paints, and while searching "3 of 57".
  Without a match it says "No matches" and offers "Clear search".

**Look**

- Dark, strictly neutral grey surfaces in three brightness steps, thin lines between regions, slightly rounded corners, and one plain typeface.
- Paint samples lie on a middle grey tile, never directly on the dark surface, because dark surroundings make a colour look lighter.
- Buttons have a frame and no filling. No action is more important than the recipes.
- Distances follow one scale in steps of 4. Things that belong together are closer to each other than to the rest.
- Animations only show what changed, take at most 0.2 seconds, and are off when the system asks for reduced motion.

**Colours and elements**

- Paint colours are the only strong colours on screen. Everything around them is neutral grey, apart from one blue for the current place and the keyboard focus, so that they can be judged and no control is
  mistaken for a paint.
- Colour samples always have the same shape: spheres for results, squares for pots. No control looks like either.
- A state is never shown by colour alone. Done has a tick and the word, open has an empty circle and the word, optional has the word and a
  dashed circle, "not owned" has the words and a crossed-out sample.
- Controls look like controls: they have a frame and a text. Icons alone are not used for actions.

**States**

| State | What is shown |
| :---- | :---- |
| Empty | How to get the first project or paint with the agent, with a sentence to say |
| Loading | The recipe appears first. A picture that needs longer has its place kept free, so that nothing jumps |
| Success | As above |
| Partial | What can be read, and in place of the rest what is missing and why |
| Error | What failed and what to do |

**Agent interface**: every action exists already. The app adds none that the agent cannot do.

| User action | Agent access |
| :---- | :---- |
| List projects | Tool `project_list` |
| See a project, its recipes, colours, pictures, paints, progress and shelf changes | Tool `project_open` |
| See an added picture | Tool `project_picture` |
| View and search the shelf | Tool `shelf_list`, `paint_search` |

Choosing an area or picture to look at, returning to the last project, searching while typing and choosing the language of the app only
change what is on screen.

## Requirements *(mandatory)*

### Functional Requirements

**Start and projects**

- **FR-001**: The app MUST start without an agent and without a network connection, on Windows, macOS and Linux.
- **FR-002**: The app MUST list all projects with name, progress and last change, unfinished ones first, and open one with one action.
- **FR-003**: On start, the app MUST show the last opened project. If there is none, it MUST show the list.
- **FR-004**: The app MUST use the same projects and shelf as the agent on that system, and MUST be able to use another data folder.
- **FR-005**: The app and the agent's access MUST be parts of the same program. Agent access MUST work without a screen.
- **FR-006**: The open project MUST be shown by name, with its progress, in all its views. Projects, the open project and the shelf MUST each be
  reachable with one press from everywhere.

**Recipes**

- **FR-007**: The app MUST show all areas of the project with all their steps, and for each step: its name (left out if it is the area's only step), whether it is done or optional, the
  recipe in whole drops, predicted and wanted colour, and the difference in words and as delta E.
- **FR-008**: Recipes, progress, texts about differences and shelf changes MUST be the same as those the agent gets. In another language they
  MUST have the same meaning and the same numbers.
- **FR-009**: The user MUST be able to bring any area into view with one press.
- **FR-010**: Notes of the project and the areas, saved alternatives and shelf changes MUST be shown when there are any.
- **FR-011**: Paints that are not owned MUST be labelled as such everywhere.
- **FR-012**: The app MUST remind the user that colours on screen are estimates and a dry swatch decides. The reminder MUST NOT need to be
  closed.
- **FR-013**: The app MUST show the base colours in proportion with a black-and-white copy, paints to take from the shelf, and paints to buy,
  needed and optional apart.
- **FR-014**: Changes to projects, shelf or measured colours made elsewhere MUST appear without a restart. They MUST NOT move the user to
  another place, unless the project no longer exists; if a shown recipe changed, the user MUST be told.

**Pictures**

- **FR-015**: Next to the recipes, the app MUST show the picture in which the chosen area is measured, with this area outlined. An outline MUST be
  drawn only in that picture. An area without a picture MUST be shown by its colours alone.
- **FR-016**: The user MUST be able to switch to any other picture of the project with one press. The picture in which the area was measured MUST be
  marked, and MUST be shown again when another area is chosen.
- **FR-017**: Every picture of the project MUST be viewable large, those with measured areas with and without outlines.

**Shelf**

- **FR-018**: The shelf MUST show every owned paint with colour, code, name, range, type, and whether its colour is measured or from the chart.
- **FR-019**: The shelf MUST be searchable by part of code or name, and MUST mark paints needed for open steps of the open project.

**Clarity**

- **FR-020**: Surfaces, text and controls MUST be neutral grey, black or white. Any other colour outside colour samples and pictures MUST be
  limited to one accent colour for keyboard focus and selection, and to problems.
- **FR-021**: Text MUST have a contrast of at least 4.5:1 to its background. Frames of controls, state marks and borders of colour samples
  MUST have at least 3:1.
- **FR-022**: Every state MUST be recognisable without colour, by text or shape.
- **FR-023**: Colour samples MUST be drawn on the same neutral grey, and MUST NOT be tinted, dimmed or made transparent to show a state.
- **FR-024**: Area, step and recipe MUST be readable from 1 metre on a 24 inch screen at normal scaling. No text MUST be smaller than the
  system's normal text size.
- **FR-025**: Everything MUST be usable with the keyboard alone, with a visible focus.
- **FR-026**: Controls MUST be at least 44 by 44 points. Nothing MUST need hovering, double-clicking or dragging.
- **FR-027**: No message MUST cover a recipe or disappear before it can be read. Errors stay until solved or closed.

**Look and language**

- **FR-028**: Every colour sample MUST lie on a middle grey tile that is the same in the whole app.
- **FR-029**: The keyboard focus MUST move only when the user moves it.
- **FR-030**: Every text of the app MUST be translatable, including differences between colours, states, shelf changes, errors, plurals, numbers and
  dates. Adding a language MUST need only its texts, no change to the app's behaviour.
  English and Russian MUST be complete in the first version, with the right Russian plural forms.
- **FR-031**: The app MUST use the language of the system if it has it, otherwise English. The user MUST be able to choose another one, and
  the app MUST remember it. A text that is missing in a language MUST appear in English.
- **FR-032**: Paint names, codes, and texts written by the user or agent, such as names of projects and areas and notes, MUST be shown as they are.
- **FR-033**: Every screen MUST stay readable and complete with texts that are 40 % longer than the English ones.
- **FR-034**: The agent's access MUST stay in English. The language of the app MUST NOT change any saved data.

**Safety**

- **FR-035**: The app MUST NOT change projects, shelf or measured colours. It MUST write only its own memory of the last project, window and
  language.
- **FR-036**: Errors MUST state the cause, name the file if one is involved, and say what to do.

### Key Entities

- **Project, area, step, recipe, shelf change**: as in feature 004.
- **Owned paint**: as in feature 001, with a measured colour from feature 002 if there is one.
- **App memory**: which project was open last, the size and place of the window, and the chosen language. Losing it loses no work.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: With a project opened before, the user sees its recipes within 3 seconds of starting the app, without any click. This holds
  with 50 projects and 3 pictures of 12 megapixels; the picture itself may take up to 5 seconds.
- **SC-002**: The user finds the recipe of a named area and step within 5 seconds in a project with 12 areas.
- **SC-003**: For every tested project, the app and the agent give the same recipes, progress and paints to buy.
- **SC-004**: In black-and-white screenshots of every screen, a person or agent who has not seen the app before names the state of every step and
  the ownership of every paint correctly.
- **SC-005**: All contrast values in FR-021 are met on every screen in automated checks, including for paints that are almost white, black and
  background grey.
- **SC-006**: A change by the agent is visible in the app within 2 seconds, and using the app changes no project or shelf file, in all tests.
- **SC-007**: The user reads the recipe from 1 metre without leaning in.
- **SC-008**: The user paints one session with the recipes and pictures of the app alone.
- **SC-009**: Every action in the app has been done with the keyboard alone.
- **SC-010**: With an artificial test language, whose texts are all marked and 40 % longer, no English text remains on any screen except those
  in FR-032, and nothing is cut off.

## Assumptions

- Guiding through steps, marking steps, finishing projects, planning, changing recipes, adding paints and photos, notes and deleting stay with the agent in this first version. The app says so where the
  user might look for it.
- The user mainly runs the app on Windows. In WSL they start the Windows program, so that both use the same shelf.
- There is one look, dark neutral grey, whatever theme the system uses, because the surroundings change how a paint colour appears.
- Colours are shown for a normal screen (sRGB). The screen is not calibrated by the app.
- The first version contains English and Russian. Further languages are written from left to right.
- One project is open at a time in one window.
- The app is built for Windows and Linux, but checked on macOS first. A check on Windows follows when a machine is available, together with the
  open check of the existing program.
- This feature builds on feature 004 and changes no project data. It reads the shelf of feature 001 and the readings of feature 002.

**Out of scope**: a next step, marking steps as done, finishing or reopening a project, planning or changing a plan, outlining areas, choosing or recording recipes, editing notes, adding or removing paints and pictures,
swatch photos, trying colours on a photo of the model, talking to the agent inside the app, printing, touch gestures, phones and
tablets, a dark and light theme, and an installer.
