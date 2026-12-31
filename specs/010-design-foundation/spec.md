# Feature Specification: Design Foundation

**Created**: 2026-12-31

**Status**: Draft

**Input**: "I can clearly see how other apps look so modern, and our UI…" "Can we approach this also from spec point of view, remember Cloudscape: we need to
define first foundation - sizes, fonts, color map and next level app on elements etc. Now it is chaotic."

## Why it looks chaotic today

Counted in the app on 2026-12-31:

| What | Today | Effect |
|---|---|---|
| Frames | 005 FR-042 asks for a clearly visible frame around every control and every colour. A colour has three: grey, white and black | Everything is equally loud |
| Surfaces | Background and panels differ by 1.1:1, so lines have to separate them | Flat, full of lines |
| Corners | 7 different radii: 2, 4, 5, 6, 8, 10 and 12 points | Nothing lines up |
| Distances | Steps from 4 to 24 points, without a rule for which one belongs where | Groups cannot be seen |
| Text | 3 sizes, but only one weight for all headings, and codes as loud as names | No order for reading |
| Widths | Side panels of 380, 400 and 420 points; the layout changes at 1000 or at 1100 points | Each screen has its own shape |
| Selected | A blue bar, a lighter fill and sometimes a frame, all at once | Three signs for one thing |

There was never one place that says which value is used for what. This feature adds it, in three levels, each built only from the one before:

1. **Foundation**: colours, text, distances, sizes, corners and layers, each with a role.
2. **Elements**: buttons, choices, fields, colours, cards and so on.
3. **Screens**: arrangements of elements.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - See the foundation and all elements on one sheet (Priority: P1)

The user finds it hard to imagine a look from words. They get one sheet, drawn by the app itself, with every colour, text style, distance and element in all its
states. They say what feels wrong before any screen is changed.

**Why this priority**: Everything else is built from it. A change here costs minutes, a change after all screens are done costs days.

**Independent Test**: Open the sheet and find every role and every element of this spec on it, with its name and its states.

**Acceptance Scenarios**:

1. **Given** the foundation, **When** the sheet is made, **Then** it shows each colour, text style, distance, size and corner with its name and what it is for.
2. **Given** the elements, **When** the sheet is made, **Then** it shows each one at rest, under the pointer, pressed, focused and selected, as far as it has these states.
3. **Given** a value of the foundation is changed, **When** the sheet is made again, **Then** every element that uses the value has changed.

---

### User Story 2 - Every screen is calm and follows the same rules (Priority: P1)

The user opens a project, the shelf, the shopping list and the settings. Each looks like part of the same app: pictures and paint colours come forward, and buttons
step back. What they could do before, they still can. Only three things move: the views lie on the picture, the tools of the brush too while painting, and the name
of the picture stands in the top bar.

**Why this priority**: This is what the user asked for. Without it, the foundation is only a document.

**Independent Test**: Put screenshots of all screens side by side and check them against the rules for elements and screens.

**Acceptance Scenarios**:

1. **Given** any screen, **When** the user looks at it, **Then** the largest and strongest things are pictures and paint colours.
2. **Given** any screen, **When** something is selected, **Then** one sign shows it, and it is the same sign for the same kind of element everywhere.
3. **Given** a black, white or background-grey paint, **When** it is shown, **Then** its shape is still visible.
4. **Given** the choices of a setting next to a button, **When** the user looks at both, **Then** they can tell which one changes a value and which one does something.
5. **Given** the app before this feature, **When** the user does the same steps afterwards, **Then** every step is still there.

---

### User Story 3 - Choose pictures by looking at them (Priority: P2)

A project has eleven pictures. Today they are three rows of file names such as "Turntable_04". The user sees small previews instead and presses the one they want.
The page with all projects shows large pictures instead of a mostly empty window.

**Why this priority**: It is the largest visible difference to other apps, but it needs the elements first.

**Independent Test**: With a project of eleven pictures, find the back of the miniature without reading a name.

**Acceptance Scenarios**:

1. **Given** a project with several pictures, **When** it is open, **Then** one row of previews lies below the picture, with "Overview" first and "Add picture" last.
2. **Given** more previews than fit, **When** the user scrolls the row or moves through it with the keyboard, **Then** all can be reached, and the row stays one row.
3. **Given** the list of projects, **When** it is shown, **Then** each project is a card with a large picture and its name below.

---

### User Story 4 - See the difference between mix and wanted colour (Priority: P2)

"This mix" and "Wanted" lie apart today, each in its own frames. The user sees them as two halves of one field, so a small difference shows at the shared edge.

**Why this priority**: It helps with the one decision the app is for, whether a mix is close enough.

**Independent Test**: Show a mix that differs slightly from the wanted colour and ask which one is lighter.

**Acceptance Scenarios**:

1. **Given** a step whose mix differs from the wanted colour, **When** it is shown, **Then** both colours touch, each with its name.
2. **Given** a mix that matches, **When** it is shown, **Then** there is one field with one colour.

### Edge Cases

- **A paint has the colour of the panel, or black on black**: its field gets a thin edge.
- **A picture is as dark as the background**: the previews and the picture lie on a panel, so their borders stay visible.
- **A picture has no name, or a very long one**: the preview is enough to choose it. The name of the current picture
  stands in the top bar after the name of the project and is cut in the middle. Every preview tells its name under the pointer.
- **A picture is missing or damaged**: its preview says so with an icon and stays selectable.
- **The window is narrow**: panels move below each other as today. No value of the foundation changes with the width.
- **Texts are longer in Russian**: buttons grow, and rows wrap. No text gets smaller to fit.
- **A screen needs a value that the foundation does not have**: the foundation is extended with a role, or the screen uses the nearest value. It never gets its own.

## Foundation

All sizes are in points. All greys are neutral, so that they do not tint the paints.

### Colours

| Role | Value | Used for |
|---|---|---|
| Ground | `#101010` | The window behind all panels |
| Panel | `#1c1c1c` | Areas with content, and cards |
| Control | `#303030` | Normal buttons, and marks such as "Not owned" |
| Control, pointer on it | `#3a3a3a` | Everything that can be pressed, under the pointer |
| Selected | `#454545` | The chosen row or value |
| Field | `#0a0a0a` | Where text is typed, and the track that holds choices |
| Over all | `#2a2a2a` | Menus and messages above the content |
| Text | `#f0f0f0` | What is read first. Also the fill of the main button |
| Quiet text | `#b4b4b4` | Everything that explains or repeats |
| Accent | `#6cb0ff` | Keyboard focus, and the ring around the current picture or card |
| Edge | `#929292` | The thin edge of a colour that would disappear, and the handle of a scroll bar |
| Line | `#303030` | Between groups inside one panel, only where distance is not enough |

Text and quiet text have at least 4.5:1 on every surface on which they are used.

### Text

One typeface, that of the system. Two weights.

| Style | Size / line | Weight | Used for |
|---|---|---|---|
| Large | 20 / 26 | semibold | Name of the place or area, and the number of drops |
| Heading | 16 / 22 | semibold | Names of groups, and names of paints in a recipe |
| Normal | 14 / 20 | regular, semibold for names | Everything else |
| Small | 12 / 16 | regular | Only secondary lines, such as manufacturer, range and type |

### Distances

| Step | Used for |
|---|---|
| 4 | Lines of text that belong together, and an icon to its text in small elements |
| 8 | Elements of one group, panels to each other, and an icon to its text |
| 12 | Inside cards and buttons |
| 16 | Inside panels |
| 24 | Between groups |

Things that belong together are always closer to each other than to the rest.

### Sizes

| Role | Value |
|---|---|
| Anything that can be pressed | At least 36 × 36, including the ring of the focus. The visible part is 30 high. Distances count from the visible part |
| Row in a list | 56 high |
| Icon | 16 |
| Colour: large, medium, small, dot | 120, 80, 44 and 20 high |
| Picture: card, preview | 200 and 64 high |
| Side panel: narrow, wide | 220 and 400 wide |
| Widest column of text or fields | 640 |
| Card in a list, and its least width | 280 |
| Name before other things move to the next line | 180 |
| Number of drops, so that all names start in one line | 56 |
| Field for several lines | 120 high |
| Width at which the layout changes | 1100 and 700. The smallest window is 480 wide |

### Corners

| Step | Used for |
|---|---|
| 4 | Dots of colour, and marks |
| 8 | Buttons, fields, colours, previews and pictures |
| 12 | Panels, cards, menus and messages |

### Layers

Ground, panel, control, over all. A higher layer is lighter. Panels are separated by the ground between them, not by lines. There are no shadows and no gradients.

## Elements

| Element | Look | Rule |
|---|---|---|
| Main button | Filled with the text colour, dark text, icon | At most one per place |
| Normal button | Filled with "control", icon and text | For everything that changes something |
| Quiet button | No fill at rest, icon and text | Only in the top bar, in the heading of a panel, in the bar on the picture and in a message. A normal button would hardly be seen on "over all" |
| Choices | One dark track with the values in it; the chosen one is filled | Always with the name of the setting before it, unless the values explain themselves, such as EN and RU, or lie in the bar on the picture. Screen readers always hear the name |
| On or off | A box that is ticked or empty, and text | Never filled like a button |
| Text field | Darker than its surroundings | An icon before it says what it is for |
| Row | A small colour (44) and text, 56 high; the chosen one is filled | For lists such as the areas |
| Bar on the picture | A strip in the colour "over all", at the bottom of the picture's panel, in the middle. It holds one track of choices and, beside it, quiet buttons with icons | On the project the choices are the views. While something is painted, they are the tools of the brush, with "Undo" and the zoom beside them, and the views move to the side panel. Saving stays in the side panel, next to the name and the colour. At most one per picture |
| Colour | The colour up to the edge, with corners of 8 | A thin edge only when it has less than 1.5:1 to what surrounds it |
| Pair of colours | Two colours that touch, each with its name | For mix and wanted, and for chart and own colour |
| Paint | Name, code, then manufacturer, range and type in small text | The same everywhere. Drops before it in a recipe |
| Paint card | A field of colour over the full width, paint below | On the shelf |
| Preview | A small picture; the chosen one has the accent ring | In one row |
| Project card | A large picture, name below | On the page with all projects |
| Mark | Small text on "control" | For "Not owned" and "Rough" |
| Message | Icon, one sentence, and what can be done, as quiet buttons | Stays until solved or closed |
| Panel | Heading with its quiet buttons, then content | All side panels have the same |

**Selected** has two signs, by kind of element: rows and values are filled, and pictures and cards have the accent ring. The blue bar is no longer used. What is not
chosen in a list or a setting has quiet text. **Focused** is always the accent ring outside the element.

## Screens

- The top bar lies on the ground: back and the name of the place on the left, quiet buttons on the right.
- Below it lie panels. The panel with the picture or the paints takes all the room that the side panels leave.
- What changes how a picture is shown, and the tools to paint on it, lie in the bar on the picture. The previews lie below the panel with the picture.
- The picture reaches the edges of its panel. Shown whole, it ends above the bar. The bar covers a part of it only when the user has made the picture larger, and
  that part can be scrolled out from under it.
- When the bar is wider than the picture's panel, its values wrap to a second line. None is hidden.
- Each screen has at most one main button. It stands at the top of what it adds to.
- Explanations that are needed only once are shown where something is empty, not all the time next to a full list.

## User Experience *(constitution VIII)*

**Situation**: the user sits at the painting desk or in front of a Windows PC and looks at the app next to other modern apps.

**Shortest path**: nothing new has to be done. The app looks different when it is opened.

| State | What is shown |
|---|---|
| Empty | One icon, one sentence and the main button, in the middle of the panel |
| Loading | A preview or colour keeps its place as a plain field until it is there. Nothing jumps |
| Error | The message element, at the place of what failed |

**Through the agent**: how things look in a window has no counterpart. Every outcome of the app and of the agent stays as it is, so the lists of earlier specs
stay valid and no tool changes (constitution VII, presentational actions).

## Requirements *(mandatory)*

### Functional Requirements

**Foundation**

- **FR-001**: Every colour, text style, distance, size and corner on screen MUST be one of those in "Foundation". Exempt are colours of paints and pictures,
  marks drawn on a picture, which must be visible on any colour, the window buttons of Windows, and sizes that follow from the content or the window.
- **FR-002**: Each value MUST be defined in exactly one place, under the name of its role.
- **FR-003**: Text MUST have a contrast of at least 4.5:1 to its background in every state.
- **FR-004**: The focus and the ring around the chosen picture or card MUST have at least 3:1 to what is around them.

**Elements**

- **FR-005**: Screens MUST be made only from the elements in "Elements" and MUST NOT change how an element looks.
- **FR-006**: No control, card or colour MUST have a frame at rest, except the thin edge of a colour that would disappear.
- **FR-007**: A colour with less than 1.5:1 to its surroundings MUST have an edge with at least 3:1 to them.
- **FR-008**: Selected MUST be shown by exactly one sign, the same for the same kind of element, and MUST also be told to screen readers.
- **FR-009**: A button, a choice and something that is on or off MUST differ in shape, not only in colour.
- **FR-010**: An icon without text MUST be used only for turning a model, closing a panel, editing what the heading names, and the previews "Overview" and "Add picture". Each MUST have a name
  for screen readers and one that appears under the pointer.
- **FR-011**: A colour MUST NOT be tinted, dimmed or made transparent to show a state.

**Screens**

- **FR-012**: Every screen MUST follow "Screens", in both languages and at all widths.
- **FR-013**: Pictures of a project MUST be chosen by previews in one row.
- **FR-014**: The page with all projects MUST show each as a card with a large picture.
- **FR-015**: Mix and wanted colour, and chart and own colour, MUST touch each other.
- **FR-016**: Everything that could be done before MUST still be possible, with the keyboard too, and with no more steps.
- **FR-019**: The views of a project, and the tools while painting, MUST be in one bar on the picture. A picture that is shown whole MUST NOT be covered by it.
- **FR-020**: Each area in the list MUST show its colour at 44 × 44.

**Sheet and checks**

- **FR-017**: There MUST be a sheet with the whole foundation and all elements in all their states, drawn with the same elements as the app.
- **FR-018**: An automated check MUST fail when a screen uses a value or an element of its own, and when FR-003, FR-004 or FR-007 is not met.

### Rules that this replaces

| Earlier rule | Now |
|---|---|
| 005 "Look": thin lines between regions, other buttons have a frame, choices in a frame | "Layers" and "Elements" |
| 005 FR-042: frames of controls, state marks and borders of samples have 3:1 | FR-003, FR-004, FR-006 and FR-007. A control is recognised by its icon, text and fill |
| 005 FR-044: every colour lies on the same middle grey | Every colour lies directly on its panel. FR-011 keeps the rest |
| 005 FR-046: no text below 14, steps of a recipe 18 | "Text": 12 only for secondary lines; names of paints 16, drops 20 |
| 005: only the arrows of a model are icons alone | FR-010 |
| 009: colours, sizes and buttons inside the window stay as they are | This spec |

All other rules stay, among them neutral greys with one accent (005 FR-041), states without colour (FR-043), sizes of colours (FR-045), the keyboard (FR-047) and
36 points for controls (FR-048).

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: The user looks at the sheet and at screenshots of all screens and says that they look like one modern app.
- **SC-002**: All screens together use no more than 12 greys and accents, 4 text styles, 5 distances and 3 corners.
- **SC-003**: No screen has a frame around a control, a card or a colour, apart from thin edges of colours that would disappear.
- **SC-004**: In a project with eleven pictures and a window of 1440 × 900, an upright picture gets at least 20 % more area than before.
- **SC-005**: In a project with eleven pictures, the user finds a wanted side of the miniature without reading a name.
- **SC-006**: Changing one value of the foundation changes it on all screens, with no other edit.
- **SC-007**: In black-and-white screenshots of every screen, it can be told what is selected, and what is a button and what is a choice.
- **SC-008**: All checks of contrast, size and fit pass on every screen, in both languages and in the artificial test language.

## Assumptions

- The app stays dark only, as decided in 005. The roles would allow a light look later, but it is not part of this feature.
- Without the middle grey around it, a colour looks slightly lighter than on the old tile, because dark surroundings have that effect. Mix and wanted colour are
  affected alike, so comparing them stays right. The dry swatch still decides.
- The typeface of the system is kept, so the app looks at home on Windows and Mac.
- Texts, places of functions and the order of steps stay, apart from the three moves that user story 2 names.
- Movement stays as it is: at most 0.2 seconds, and off when the system asks for it.

## Out of Scope

- A light look, other themes, and settings for size or density.
- New functions, and changes to what the agent can do.
- The app icon and the installer.
