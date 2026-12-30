# Feature Specification: Desktop Painting Desk

**Feature Branch**: `005-desktop-painting-desk`

**Created**: 2026-12-29

**Status**: Draft

**Input**: User description: "desktop painting desk: open projects, see the next step with its picture and recipe, mark steps as done, view the shelf. Keep UI colors and all elements clearly distinguashable, also remember UX"

## Clarifications

### Session 2026-12-29

- Q: When is the app checked on Windows? → A: Later. No Windows machine is available now, so this does not hold up the feature.
- Q: Does the app lead through the steps? → A: No. It shows what is done and what is not, but has no next step and no marking. The agent guides and
  keeps the progress. This replaces "see the next step" and "mark steps as done" of the input.
- Q: How much of a project is shown at once? → A: One area: its picture and its recipes. All areas together were too much information.
- Q: How is an area with a single step shown? → A: As one element, without a separate step name such as "base".
- Q: What can the shelf do? → A: The same as with the agent, with and without a project.
- Q: What is shown of a paint? → A: Its colour, large, with name, code, manufacturer, range and type.
- Q: How are colours refined? → A: With a photo of dry swatches or another picture, by clicking something neutral and then the paints.
- Q: How should it look? → A: Modern, like the Zed editor, and dark only. The behaviour follows proven patterns such as those of the Cloudscape
  design system, without copying it.
- Q: Can the app be translated? → A: Yes. The first version contains English and Russian.
- Q: Should the app show delta E next to every recipe? → A: No. It uses words, and only when the difference matters. The agent always gives the number.
- Q: Are colours measured with a guessed grey used in recipes? → A: Yes, marked as rough, until the same paint is measured with a known grey.

> **Changed by feature 008**: the app shows the colours on the miniature and no longer shows or marks what is done. Where this
> document says otherwise, [feature 008](../008-paint-in-the-app/spec.md) applies.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Paint an area from its recipe (Priority: P1)

The user paints a miniature area by area: the darkest tone all over, then the base, then lighter on the edges. They pick the area and see where it
is on the miniature and how to mix each of its colours.

**Why this priority**: this is the question at the painting desk. Today it needs a conversation, and the pictures arrive as file links.

**Independent Test**: save a project with an agent, open it in the app, and mix the colours of any area without asking the agent.

**Acceptance Scenarios**:

1. **Given** saved projects, **When** the user starts the app for the first time, **Then** all projects are listed with picture, name and progress,
   unfinished ones first.
2. **Given** a project that was open when the app was closed, **When** the app starts again, **Then** that project is shown.
3. **Given** an open project, **When** the user picks an area in the list or on the picture, **Then** only its recipes are shown, from dark to light, and
   the picture in which it was measured appears with the area outlined.
4. **Given** an area with a single step, **When** it is shown, **Then** it has one colour and one recipe, without a step name.
5. **Given** a project with several pictures, **When** the user presses the name of another one, **Then** it is shown, and the recipes stay.
6. **Given** steps that the agent has marked as done, **When** the project is shown, **Then** these steps, and areas with all steps done, say "done".
7. **Given** a step whose paint is no longer owned, **When** it is shown, **Then** the paint is labelled "not owned", and the saved recipe is unchanged.
8. **Given** the agent changes the open project, **When** the change is saved, **Then** the app shows the new state without a restart.

---

### User Story 2 - Keep the shelf (Priority: P2)

The user wants to know whether they own a paint, adds the paints they bought, and removes used-up ones.

**Why this priority**: every recipe depends on the shelf. It works without any project.

**Independent Test**: with no projects, find a paint, add three paints by code, remove one, undo that, and compare with the agent's list.

**Acceptance Scenarios**:

1. **Given** paints on the shelf, **When** the user opens it, **Then** each owned paint shows its colour, name, code, manufacturer, range and type, in groups
   by type.
2. **Given** the shelf, **When** the user types words from name, code, manufacturer, range or type, **Then** matching owned paints are shown first, and
   matching paints that are not owned below them, labelled as such.
3. **Given** a paint that is not owned, **When** the user presses "Add", **Then** it is on the shelf, and the next code can be typed at once.
4. **Given** exactly one matching paint that is not owned, **When** the user presses Enter in the search, **Then** it is added.
5. **Given** a paint that is not in the catalogue, **When** the search finds nothing, **Then** the user can add it with manufacturer, name, code and type,
   and a colour code if it is a matte or satin paint.
6. **Given** an owned paint, **When** the user removes it, **Then** it is no longer on the shelf, and one press takes this back.
7. **Given** an open project, **When** the user presses "Only for" with its name, **Then** only the paints of its recipes are shown. Without an open
   project, this button is absent.

---

### User Story 3 - Mix it or buy it (Priority: P3)

The user looks at a paint they do not own and wants to know whether their own paints can replace it.

**Why this priority**: it saves purchases, and uses what feature 001 already answers.

**Independent Test**: open a paint that is not owned, and compare the answer with the agent's for the same paint.

**Acceptance Scenarios**:

1. **Given** a paint that is not owned, **When** it is opened, **Then** the best mix of owned paints is shown with its drops and predicted colour, and how it
   differs in words.
2. **Given** a good mix, **When** it is shown, **Then** the app says that buying is not needed.
3. **Given** no usable mix, **When** the paint is opened, **Then** the app says that buying it makes more sense, and shows the closest mix as such.
4. **Given** a paint that cannot be compared by colour, such as a metallic or a varnish, **When** it is opened, **Then** no mix is offered.

---

### User Story 4 - Refine colours with a photo (Priority: P4)

The chart of a manufacturer differs from the dry paint. The user photographs their swatches, clicks a grey tile and then the paints, and from then on
recipes use the real colours.

**Why this priority**: recipes work with chart colours, and the agent can already do this. The app makes it faster to see and to correct.

**Independent Test**: measure a swatch card in the app and with the agent, and compare the colours.

**Acceptance Scenarios**:

1. **Given** a photo, **When** the user clicks something neutral and says what it is, **Then** the light is corrected and the whole photo is shown in its
   corrected colours. The answer from last time is already chosen.
2. **Given** a corrected photo, **When** the user clicks a paint, **Then** its colour is shown, and the app asks for its code or name.
3. **Given** a typed code, **When** it fits one paint, **Then** its name, manufacturer and type are shown before the user confirms.
4. **Given** the user came from the page of a paint, **When** they click it in the photo, **Then** no code is asked.
5. **Given** measured paints, **When** they are compared, **Then** each shows chart and own colour side by side and the difference in words.
6. **Given** a wrong tile or code, **When** the user clicks the tile again, **Then** they can change or remove it.
7. **Given** confirmed colours, **When** the user saves, **Then** they are used for recipes from then on, and the chart colours are kept.
8. **Given** a measured paint, **When** its page is opened, **Then** it lists the photos in which it was measured, and each can be removed.
9. **Given** a photo from which paints were already saved, **When** it is chosen again, **Then** its neutral areas and paints are shown as they were saved, and
   saving keeps those that the user does not change.
10. **Given** a picture without a known grey, **When** the user chooses "Something that looks grey", **Then** measuring works, and the result says that it is
    rough.

### Edge Cases

**Projects**

- **No projects yet**: the app says how to plan and save one with the agent, and offers the shelf.
- **A project file is damaged**: it is listed with its file and problem. The others work.
- **A picture is missing or cannot be read**: its place says so. The recipes are still shown.
- **An area has no picture**: the picture stays as it is, without an outline, and the app says that this area has none.
- **The agent changes a recipe that the user is looking at**: the new recipe is shown in the same place, and the app says what changed.
- **The open project is deleted or renamed elsewhere**: a renamed project stays open under its new name. A deleted one leads back to the list
  with a message.
- **There is no recipe, because only buying helps**: the paint to buy is shown as "not owned" in place of the recipe. If it has been bought since,
  it is shown as the recipe, as in feature 004.
- **The paints cannot reach the colour**: the wanted colour is shown next to the mix, with "less vivid than the picture".
- **Finished projects**: they are listed last and can be opened.

**Shelf**

- **Empty shelf**: the search is ready, and the app says how to add the first paint, or many from a photo with the agent.
- **The shelf file is damaged**: the file and the problem are shown, and nothing can be changed until it is repaired. Projects are not shown with wrong
  ownership.
- **Two paints have the same name**: such as a matte and a wash "Black". Manufacturer, range and type tell them apart.
- **A paint has no colour**, such as a varnish: its sample is crossed out and says so.
- **A removed paint is used in a project**: it can be removed. The project then labels it "not owned".
- **The paint is already on the shelf**, or was added by the agent in the meantime: the app shows it as owned and adds nothing twice.
- **Saving fails, for example because the disk is full**: the shelf stays as it was, and the cause is shown.

**Refining**

- **The file is not a picture that can be read**, such as HEIC: the app names the kinds that work.
- **The clicked spot is uneven, too bright or too dark**: the app says so. Too bright or too dark spots cannot be saved.
- **The light is uneven**: further neutral spots can be added, and the correction follows the light across the photo.
- **Most colours moved in the same direction**: the app says so before saving, because the neutral area may have another colour than assumed.
- **One reading is far from the others of the same paint**: it is pointed out on the page of the paint.
- **A colour was given by hand**: the page says so, and that it wins over photos, as in feature 002.
- **Metallics and washes**: they can be measured, and the app says that one colour does not describe them.
- **The user leaves with unsaved measurements**: the app asks once whether to save or discard them.

**General**

- **A paint colour is almost the same as the background or as a control**: every colour sample has a border that is visible on it and on the background.
- **A very small window, or a second screen with other scaling**: the recipes stay visible; other parts move below or scroll.
- **The app is started twice**: both show the same state, and neither loses a change.

## UX Design

**Situation and goal**: the user stands or sits at the painting desk. One hand holds the model, the other a brush or a wet palette. The
screen is about an arm's length away. They look up for a few seconds, need one recipe, and look down again. Before or after painting, with both hands
free, they put bought paints on the shelf or refine colours.

**Shortest paths**

| Goal | Path |
| :---- | :---- |
| Paint an area | Start the app, press the area, read |
| Check whether a paint is owned | "Shelf", type its code or name |
| Add bought paints | "Shelf", type a code, Enter, type the next |
| Refine one colour | Open the paint, "Refine with a photo", choose the photo, click grey, click the paint, save |

**Sketch**: [ux-sketch.html](ux-sketch.html) is clickable. It fixes the places, how to move between them, what is shown and what is most prominent, not
exact sizes. Its shelf is the owner's real shelf; its projects are invented. Where it differs from this text, this text applies.

**Places and ways between them**

| Place | Shows | Leads to |
| :---- | :---- | :---- |
| Projects | All projects with picture and progress | A project; the shelf |
| Project | Areas on the left, one picture in the middle, the recipes of one area on the right | Any area; any picture; projects; the shelf |
| Shelf | Search, and the paints. An opened paint on the right | A paint; refining; back to the open project, or to the projects if none is open |
| Refine colours | The photo, and on the right what to do next | Back to the shelf |

**What the user sees**

- **Project**
  1. The recipes of the chosen area: per step one large sample of the predicted colour, and per paint the drops as a number, name, code,
     manufacturer, range and type. "Done" stands at a done step, "optional" at an optional one.
  2. The picture, as large as the window allows, with the area outlined. Below it, all pictures by label.
  3. The list of areas, with "done" where it applies.
  4. Only when it applies: "not owned", "less vivid than the picture" with the wanted colour, notes, that a saved alternative exists, and that the
     shelf has changed in a way that affects this step. The app does not show delta E or the wanted colour otherwise.
- **Shelf**: one search field for finding and adding. Paints in groups by type, in the order of their codes, each with a large colour sample.
- **A paint**: name, code, manufacturer, range, type, and its colour. If it was measured, chart and own colour side by side with the difference in words,
  and its photos. If it is not owned, "Add to shelf" and the mix from owned paints.
- **Refine colours**: one step at a time: correct the light, click a paint, compare. The last measured paint is on top, and "Save" stands above the list.

**Look**

- Dark, strictly neutral grey surfaces in few brightness steps, thin lines between regions, slightly rounded corners, and one plain typeface.
- The colour sample is the largest element of every paint and every step. It is a square with a dark and a light border on a middle grey tile,
  because dark surroundings make a colour look lighter.
- Paint colours are the only strong colours on screen, apart from one blue for the current place and the keyboard focus.
- Each view has at most one filled button, for its main action. Other buttons have a frame. All have a text, and frequent ones an icon before it.
  Only the arrows that turn a model are icons alone.
- The values of one setting lie in one common, darker frame with the name of the setting, and the chosen one is raised in it. Something that is on or off has a
  box that is ticked or empty. So neither looks like a button.
- A state is never shown by colour alone.
- Things that belong together are closer to each other than to the rest. Animations take at most 0.2 seconds, and are off when the system asks for reduced
  motion.

**States**

| State | What is shown |
| :---- | :---- |
| Empty | What to do first, and a sentence to say to the agent where only the agent can do it |
| No match | "No matches", "Clear search", and adding a paint that is not in the list |
| Loading | The recipe appears first. A picture that needs longer has its place kept free, so that nothing jumps |
| Success | A line at the place of the action says what was saved, with "Undo" after removing |
| Partial | What can be read, and in place of the rest what is missing and why |
| Error | What failed, that nothing was changed, and what to do |

**Agent interface**: the app adds nothing that the agent cannot do.

| User action | Agent access |
| :---- | :---- |
| List projects | Tool `project_list` |
| See a project, its recipes, pictures, progress, notes and shelf changes | Tool `project_open` |
| See an added picture | Tool `project_picture` |
| View and search the shelf and the catalogue | Tool `shelf_list`, `paint_search` |
| Add paints, also ones that are not in the catalogue | Tool `shelf_add` |
| Remove a paint, take that back | Tool `shelf_update` |
| See the mix for a paint, or that buying makes more sense | Tool `recipe_find` |
| Measure colours in a photo, with warnings | Tool `swatch_measure`. New for both: the warning that most colours moved in the same direction |
| See the photo in corrected colours | Tool `swatch_measure`, new image |
| Save measured colours | Tool `swatch_save`. New: refused if the photo was changed in the meantime |
| See the photos of a paint and what was saved from a photo | Tool `swatch_list` |
| Remove a measurement | Tool `swatch_remove` |
| Take that back | Tool `swatch_restore`, new |

Choosing an area or picture to look at, returning to the last project, searching while typing, and choosing the language of the app only
change what is on screen.

## Requirements *(mandatory)*

### Functional Requirements

**Start and places**

- **FR-001**: The app MUST start without an agent and without a network connection, on Windows, macOS and Linux.
- **FR-002**: On start, the app MUST show the last opened project. If there is none, it MUST show the list of projects.
- **FR-003**: The app MUST use the same projects, shelf and measured colours as the agent on that system, and MUST be able to use another data folder.
- **FR-004**: The app and the agent's access MUST be parts of the same program. Agent access MUST work without a screen.
- **FR-005**: The shelf MUST be reachable with one press from the projects and from a project, and MUST be fully usable without any project.
- **FR-006**: Changes made elsewhere to projects, shelf or measured colours MUST appear without a restart. They MUST NOT move the user to another
  place, unless what they look at no longer exists; if a shown recipe changed, the user MUST be told.

**Projects**

- **FR-007**: The app MUST list all projects with a picture, name and progress, unfinished ones first, and open one with one press.
- **FR-008**: A project MUST show all its areas by name, and the recipes of exactly one of them.
- **FR-009**: The user MUST be able to choose an area in the list and, where it is outlined in the shown picture, on the picture.
- **FR-010**: For each step of the chosen area, the app MUST show the predicted colour, the recipe in whole drops, whether it is done or optional, and
  its name unless it is the only step. Steps MUST be ordered from dark to light.
- **FR-011**: Choosing an area MUST show the picture in which it was measured, with the area outlined. An outline MUST be drawn only in that picture.
- **FR-012**: The user MUST be able to switch to any other picture of the project, including added photos, with one press, without changing the recipes.
- **FR-013**: Notes, saved alternatives and shelf changes MUST be shown for the area they concern, only when there are any.
- **FR-014**: When the paints cannot reach the wanted colour, the app MUST say so and MUST show the wanted colour next to the predicted one.
  The app MUST NOT show delta E.
- **FR-015**: The app MUST NOT change projects.

**Paints and shelf**

- **FR-016**: Wherever a paint is listed, the app MUST show its name, code, manufacturer, range and type. A type that the name of the range already
  contains MUST NOT be repeated.
- **FR-017**: Paints that are not owned MUST be labelled as such wherever they appear.
- **FR-018**: The shelf MUST show all owned paints in groups by type, ordered by code, each group with its number.
- **FR-019**: The search MUST find paints whose name, code, manufacturer, range or type contain all typed words. It MUST show owned paints first, then those of
  the catalogue that are not owned. If not all are shown, it MUST say how many there are.
- **FR-020**: The user MUST be able to add a paint of the catalogue with one press or with Enter if it is the only one that is not owned. If
  the only match is owned already, Enter MUST say so. The search MUST then be ready for the next paint.
- **FR-021**: The user MUST be able to add a paint that is not in the catalogue. The app MUST ask for what is missing by the same rules as for the
  agent.
- **FR-022**: The user MUST be able to remove an owned paint and to undo that with one press. Its details and measured colours MUST be kept.
- **FR-023**: With an open project, the user MUST be able to limit the shelf to the paints of its chosen recipes, without those of
  saved alternatives.
- **FR-024**: The page of a paint MUST say whether its colour comes from photos, was given by hand, comes from the chart, or is missing.
- **FR-025**: For a matte or satin paint that is not owned, its page MUST show the best mix from owned paints with the difference in words, and whether mixing
  or buying makes more sense.

**Refining colours**

- **FR-026**: The user MUST be able to choose a photo or another picture on the computer, from the shelf for several paints or from the page of one paint.
- **FR-027**: The app MUST ask for at least one neutral area before it measures, and what it is: a known paint, white paper, or something that only looks
  neutral. It MUST propose the one used last, and MUST NOT choose the place in the photo by itself.
- **FR-028**: With a guessed neutral colour, which includes white paper, the results MUST be marked as rough, before and after saving. Recipes MUST use a rough colour only while the
  paint has no measurement with a known neutral colour. The same rule MUST apply to the agent.
- **FR-029**: After the neutral area is chosen, the photo MUST be shown in corrected colours.
- **FR-030**: The user MUST be able to add further neutral areas. Measured colours MUST follow at once.
- **FR-031**: One click MUST be enough to measure a paint. The measured area MUST be visible in the photo, and small enough to fit on a tile without aiming
  exactly.
- **FR-032**: The user MUST name each measured paint by code, the last digits of the code, or name. The app MUST show the full paint before it is
  confirmed, prefer owned paints, and MUST NOT accept an unknown or ambiguous one.
- **FR-033**: The app MUST show chart and measured colour of each paint side by side, with the difference in words.
- **FR-034**: The app MUST show the warnings of feature 002, and a warning when most of at least five measured colours moved in the same direction. The limit is
  a named value set in the plan. The agent MUST get the same warning.
- **FR-035**: Nothing MUST be saved before the user presses "Save". Saving MUST NOT change chart colours or what is owned.
- **FR-036**: A photo that was measured before MUST be recognised, and its saved areas and paints MUST be shown. Saving MUST NOT remove a saved measurement
  that the user did not remove.
- **FR-037**: The page of a paint MUST list its measurements with colour, photo and date, point out one that is far from the others, and let the user remove
  each. Removing MUST be undoable with one press.
- **FR-038**: The app MUST NOT copy, change or send the photo.

**Same answers**

- **FR-039**: Recipes, progress, measured colours, advice and warnings MUST be the same as those the agent gets for the same data.
- **FR-040**: The app MUST remind the user that colours on screen are estimates and a dry swatch decides. The reminder MUST NOT need to be closed.

**Clarity**

- **FR-041**: Surfaces, text and controls MUST be neutral grey, black or white. Any other colour outside colour samples and pictures MUST be
  limited to one accent colour for keyboard focus and the current place.
- **FR-042**: Text MUST have a contrast of at least 4.5:1 to its background. Frames of controls, state marks and borders of colour samples
  MUST have at least 3:1.
- **FR-043**: Every state MUST be recognisable without colour, by text or shape.
- **FR-044**: Every colour sample MUST lie on the same middle grey, and MUST NOT be tinted, dimmed or made transparent to show a state.
- **FR-045**: Colour samples MUST be at least 120 points high in recipes and on the page of a paint, and at least 80 points in lists and comparisons.
  Only the list of measurements on the page of a paint may use smaller ones.
- **FR-046**: Text MUST be as large as in the Zed editor: 14 points, headings 16. The steps of a recipe with its drops and paints MUST be larger than the rest (18 points).
  No text MUST be smaller than 14 points.
- **FR-047**: Everything MUST be usable with the keyboard alone, including choosing places in a photo, with a visible focus. The focus MUST move only as a
  result of what the user does.
- **FR-048**: Controls MUST be at least 36 by 36 points, including the ring for the focus. Nothing MUST need hovering, double-clicking, dragging or a held key.
- **FR-049**: No message MUST cover a recipe or disappear before it can be read. Errors stay until solved or closed.

**Language**

- **FR-050**: Every text of the app MUST be translatable, including differences between colours, types of paint, states, warnings, errors, plurals, numbers and
  dates. Adding a language MUST need only its texts, no change to the app's behaviour.
- **FR-051**: English and Russian MUST be complete in the first version, with the right Russian plural forms. A text in another language MUST have the same
  meaning and the same numbers as the English one.
- **FR-052**: The app MUST use the language of the system if it has it, otherwise English. The user MUST be able to choose another one, and
  the app MUST remember it. A text that is missing in a language MUST appear in English.
- **FR-053**: Names of paints, manufacturers and ranges, codes, and texts written by the user or agent MUST be shown as they are.
  So MUST the technical detail that a damaged file or the system reports, below a translated text that says what is wrong and what to do. The search MUST find
  types in English and in the language of the app.
- **FR-054**: Every screen MUST stay readable and complete with texts that are 40 % longer than the English ones.
- **FR-055**: The agent's access MUST stay in English. The language of the app MUST NOT change any saved data.

**Safety**

- **FR-056**: A change MUST be shown as saved only after it was saved. If saving fails, everything MUST stay as it was, with the cause shown.
- **FR-057**: The app MUST NOT overwrite a change made elsewhere. The agent MUST NOT overwrite one made in the app.
- **FR-058**: The app MUST ask before unsaved measurements are discarded.
- **FR-059**: Errors MUST state the cause, name the file if one is involved, and say what to do.

### Key Entities

- **Project, area, step, recipe, picture, shelf change**: as in feature 004.
- **Paint**: as in feature 001, with manufacturer, range and type.
- **Measurement, neutral area, photo**: as in feature 002.
- **App memory**: which project was open last, the size and place of the window, and the chosen language. Losing it loses no work.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: With a project opened before, the user sees recipes within 3 seconds of starting the app, without any click. This holds
  with 50 projects and 3 pictures of 12 megapixels; the picture itself may take up to 5 seconds.
- **SC-002**: The user reads the recipe of a named area and step within 5 seconds in a project with 12 areas.
- **SC-003**: The user adds ten paints by their codes in 2 minutes.
- **SC-004**: Search results follow each typed character within 0.1 seconds with the whole catalogue.
- **SC-005**: The user measures and saves a card of 18 swatches in 5 minutes, from choosing the photo.
- **SC-006**: For the same photo and the same areas, app and agent give the same colours. For every tested project and paint, they give the same recipes,
  progress and advice.
- **SC-007**: In black-and-white screenshots of every screen, a person or agent who has not seen the app before names the state of every step, and the
  ownership and type of every paint correctly.
- **SC-008**: All contrast values in FR-042 are met on every screen in automated checks, including for paints that are almost white, black and
  background grey.
- **SC-009**: A change by the agent is visible in the app within 2 seconds, and no change is lost when both work at the same time, in all tests.
- **SC-010**: The user reads the recipe from 1 metre without leaning in, and paints one session with the app alone.
- **SC-011**: Every action in the app has been done with the keyboard alone.
- **SC-012**: With an artificial test language, whose texts are all marked and 40 % longer, no English text remains on any screen except those
  in FR-053, and nothing is cut off.

## Assumptions

- These stay with the agent in this version: planning and changing projects, marking steps, notes, reading labels and handwritten codes in photos, recipes for
  any colour that is not a paint, correcting details of a paint, and giving a colour by hand. The app says so where the user might look for it.
- The user mainly runs the app on Windows. In WSL they start the Windows program, so that both use the same shelf.
- There is one look, dark neutral grey, whatever theme the system uses, because the surroundings change how a paint colour appears.
- Colours are shown for a normal screen (sRGB). The screen is not calibrated by the app.
- Further languages are written from left to right.
- One project is open at a time in one window.
- The app is built for Windows and Linux, but checked on macOS first. A check on Windows follows when a machine is available, together with the
  open check of the existing program.
- This feature builds on features 001 to 004.

**Out of scope**: everything that stays with the agent, a next step, a view of all colours of a project together, shopping lists, trying colours on a photo of the
model, talking to the agent inside the app, taking photos, printing, touch gestures, phones and tablets, a light theme, and an installer.
