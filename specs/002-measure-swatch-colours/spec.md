# Feature Specification: Measure Paint Colours from Swatch Photos

**Feature Branch**: `002-measure-swatch-colours`

**Created**: 2026-12-29

**Status**: Draft

**Input**: User description: "measure paint colours from swatch photos. Precise colours are not needed now,
the software is; the user will add more and more photos over time, so measured colours improve gradually."

## Clarifications

### Session 2026-12-29

- Q: When several swatch photos are sent together, are they confirmed all at once or one at a time? → A: Not
  fixed by the tool; the user and the agent decide.
- Q: What happens when a photo has nothing of known neutral colour in it? → A: Nothing special. The user and
  the agent decide, and mistakes are expected, so everything saved can be corrected later.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Get measured colours from one photo (Priority: P1)

The user photographs a card with painted, labelled tiles and sends it to an agent. The agent reads the
article codes, the tool measures the tiles and corrects the light with a reference of known colour in
the photo. The user checks one picture, confirms, and recipes use the measured colours from then on.

**Why this priority**: recipes currently rely only on chart colours. One photo can replace up to 20 of them.

**Independent Test**: send one photo of a card with known codes and a reference of known colour. After one
confirmation, each confirmed paint has a measured colour and the next recipe uses it.

**Acceptance Scenarios**:

1. **Given** a photo of a card with readable codes and a reference, **When** the user asks to
   measure it, **Then** they see every tile with its code, name, measured colour and chart colour, and
   nothing is saved yet.
2. **Given** that result, **When** the user confirms, **Then** the colours are saved and the next recipe
   uses them.
3. **Given** a smudged code, **When** the photo is measured, **Then** that tile is listed as unsure with
   possible paints, and is saved only after the user settles it.
4. **Given** the same card photographed darker or brighter without overexposure, **When** both photos are
   measured, **Then** the correction brings the colours closer together than they are in the photos.
5. **Given** a paint with a chart colour, **When** its measured colour is saved, **Then** the chart colour
   is unchanged.

---

### User Story 2 - Improve colours by adding photos (Priority: P2)

The user adds photos whenever it suits them. Each one adds a reading for the paints it shows, and a paint's
measured colour is worked out from all its readings.

**Why this priority**: single phone photos vary. Collecting readings improves colours without asking for
careful photography.

**Independent Test**: save readings of the same paint from three photos, one of them clearly off. The measured
colour stays near the two that agree.

**Acceptance Scenarios**:

1. **Given** a paint with one reading, **When** a second photo of it is saved, **Then** both readings are
   kept and the measured colour uses both.
2. **Given** two agreeing readings and one that is far off, **When** the colour is worked out, **Then** it
   stays near the agreeing ones and the odd reading is pointed out.
3. **Given** a photo that was already saved, **When** it is sent again, **Then** the user is told and its
   readings are not counted twice.

---

### User Story 3 - See and undo what was measured (Priority: P3)

The user asks how well a paint is known, sees its readings, and removes a bad reading or a whole bad photo.

**Why this priority**: a wrong reading silently spoils recipes, so it has to be easy to find and remove.

**Independent Test**: save two photos, remove one, and check that every affected paint goes back to the colour
it had from the other photo alone.

**Acceptance Scenarios**:

1. **Given** a paint with readings, **When** the user asks about it, **Then** they see its chart colour,
   measured colour, each reading with its photo and date, and how far the readings are apart.
2. **Given** a bad photo, **When** the user removes it, **Then** all its readings go and the measured
   colours are worked out again.
3. **Given** a paint whose last reading is removed, **When** a recipe is requested, **Then** it uses the
   chart colour again.

---

### User Story 4 - Correct mistakes later (Priority: P4)

The colour of a reference may only be known roughly at first, for example from a chart. When the user learns a
better value, they set it once and all saved readings that used it are corrected, without new photos.

A misread code or wrong tile is corrected by saving the photo again.

**Why this priority**: it lets the user start now with an uncertain reference and lose nothing.

**Independent Test**: save readings, change the colour of the paint used as reference, and check that the paints
measured against it change without a photo being sent again.

**Acceptance Scenarios**:

1. **Given** saved readings that used a primer as reference, **When** the user sets a lighter colour for it,
   **Then** the measured colours based on it become lighter.
2. **Given** a saved photo in which one code was misread, **When** it is saved again with the right code,
   **Then** the wrong paint loses that reading and the right paint gets it.

### Edge Cases

- **Nothing of known neutral colour in the photo**: the user and the agent decide. They can pick something that
  looks neutral, such as the bare card or paper, and estimate its colour, or skip the photo.
- **Something wrong was saved**, such as a misread code, position or reference: saving the photo again with the
  correction replaces everything saved from it, so nothing stays with the wrong paint.
- **It is unclear what the reference is**: the agent asks once, together with its other questions.
- **Reference area or paint tile is overexposed or almost black in the photo**: that tile is not measured, and
  the reason is given.
- **Light is uneven across the card**: with several reference areas, the change between them is taken into
  account. With one, or when they differ too much, the user is warned.
- **Streaky or thin coat, glare or shadow on a tile**: the tile is measured but marked as uneven.
- **Metallic, wash, ink, varnish and other special paints**: measured like any other, with a note on what one
  colour cannot show: shine changes with the angle, and see-through paints depend on what is under them.
  They still do not enter recipes.
- **The same paint on two tiles of one photo**: both count as one reading for that photo.
- **Code in neither the catalogue nor the shelf**: listed as unsure, with how to add the paint.
- **Known paint that is not owned or is used up**: its colour is saved, and it stays not owned.
- **Tile position is wrong**: the check picture shows it, and the user or agent corrects it before saving.
- **Measured colour given by hand**: it wins over photo readings until the user removes it.
- **File missing, unreadable or in an unsupported format**: the error names the file and the accepted formats.
- **Saving fails or the data changed elsewhere**: earlier data stays intact and the user is told.

## UX Design

**Situation and goal**: the user has painted cards on the desk and a phone. They want better recipes
without learning colour measurement or arranging a photo studio.

**Shortest path**: one photo and "measure these", then one confirmation. The reference used
for the previous photo is proposed again, so it is named only for the first photo or when it changes.

**What the user sees, in order**:

1. The check picture: the photo with every tile outlined and labelled with its code. A second
   picture, the colour sheet, shows for each tile the measured colour next to the chart colour on the same
   shaded sphere.
2. A short list: paints ready to save, unsure ones with possible matches, and tiles that could not be
   measured, with reasons. It names the reference used.
3. Warnings about the photo, at most one line each, with what would help next time.
4. One question: save these?
5. After saving: how many paints were updated, and which colours moved most from their previous value.

The user recognises a wrong tile or code in the picture. They never enter coordinates or colour values.

**States**:

| State | What is shown |
| :---- | :---- |
| Empty | No readings yet, and how to take a first photo |
| Loading | None needed: the result arrives within the time in SC-003 |
| Success | The five items above |
| Partial | Measured tiles as usual; the others with the reason and a fix |
| Error | What is wrong, where, and an example of a correct request |

**Agent interface**: names are proposals for the plan.

| User action | Agent access | Input | Result |
| :---- | :---- | :---- | :---- |
| Measure a card | Tool `swatch_measure`: "Measure paint tiles in a photo. Saves nothing" | Photo file; for each tile its position and paint; positions of the reference areas and what they are | Colour per tile, warnings, check picture |
| Save the measured colours | Tool `swatch_save`: "Save confirmed readings from a photo" | The same input, limited to confirmed tiles | Per paint, the colour before and after |
| See how well a paint is known | Tool `swatch_list`: "List readings by paint or photo" | Optional paint or photo | Readings, spread, measured and chart colour |
| Remove a reading or a photo | Tool `swatch_remove`: "Remove saved readings" | Photo, optionally one paint | Per paint, the colour before and after |
| Correct a reference paint | Existing tool `shelf_update` | The paint and its colour | The paint before and after, and how many others changed |
| Do all this from a photo | Skill `measure-swatches` in the Claude plugin | One or more photos, then confirmation | The steps above |

The agent finds the tiles and reads the handwriting. The tool measures the colours, because an agent's
own estimate of a colour is not reliable. There is no desktop interface in this feature.

## Requirements *(mandatory)*

### Functional Requirements

**Measuring**

- **FR-001**: The user MUST be able to measure several paints from one photo file through an agent. Each
  photo is measured and saved on its own, so several photos can be confirmed together or one by one, as the
  user and the agent prefer.
- **FR-002**: The tool MUST take each colour from the photo itself, at the tile positions given. It MUST NOT
  use a colour estimated by the agent.
- **FR-003**: Each tile's colour MUST be one representative value that small flaws, such as scratches or
  dust, change by less than delta E00 1 when they cover at most 5% of the tile.
- **FR-004**: Colours MUST be corrected for brightness and colour cast using at least one neutral
  area in the same photo, whose colour is known or estimated. The tool MUST NOT choose one by itself. A call
  without one is an error that says what can serve as reference.
- **FR-005**: The reference MUST be chosen per photo: any known paint, or anything else neutral given
  with its colour value, which may be marked as an estimate. No paint, vendor or card layout MUST be built in as the reference. For a paint, its
  measured colour is used if set, otherwise its chart colour. The reference of the last saved photo MUST be
  available, so that the agent can propose it. A clearly coloured reference MUST be refused with the reason.
- **FR-006**: With several reference areas, the correction MUST account for light changing across the card.
- **FR-007**: Overexposed or too dark tiles MUST be left out with a reason. Uneven tiles, uneven light and
  a reference whose colour is estimated or comes only from a chart MUST each give a warning.
- **FR-008**: Paints of every product type MUST be measurable. For types whose look one colour cannot
  describe, such as metallics and washes, the result MUST say so. Which types recipes may use does not change.
- **FR-009**: A problem with one tile MUST NOT prevent results for the others.
- **FR-010**: The result MUST include the check picture and the colour sheet described in UX Design.

**Confirming and saving**

- **FR-011**: Measuring MUST NOT change any saved data. Only confirmed tiles MUST be saved.
- **FR-012**: Every code read from a photo MUST be checked against known paints. Unreadable, unknown or
  ambiguous codes MUST be shown as unsure and MUST NOT be saved until settled.
- **FR-013**: Saving MUST NOT change chart colours or whether a paint is owned.
- **FR-014**: Each saved reading MUST keep the uncorrected tile colour, the uncorrected reference colours,
  the reference and its colour if it is not a paint, the photo's file name and the date, so that it can be corrected again later.
- **FR-015**: Readings MUST be stored in local, readable files. The photo MUST NOT be copied, changed or
  sent anywhere by the tool.
- **FR-016**: A photo with the same file content MUST be recognised when sent again, and MUST NOT be counted twice.
  A copy that was compressed again has other content and counts as a new photo.
  Saving it again MUST replace everything saved from it before, and the result MUST name readings that are
  gone.
- **FR-017**: Edits MUST NOT lose changes made elsewhere, and a failed save MUST leave earlier data intact.

**Combining readings**

- **FR-018**: A paint's measured colour MUST be worked out from all its readings, so that with three or more
  readings a single wrong one has little effect.
- **FR-019**: A reading far from the others MUST be pointed out. The limit is a named value set in the plan.
- **FR-020**: A measured colour given by hand MUST win over readings until it is removed.
- **FR-021**: When the reference paint's colour changes, all colours based on it MUST follow.
- **FR-022**: The same readings MUST always give the same colour, in whatever order they were added.

**Using and managing**

- **FR-023**: Recipes MUST use the new measured colours from the next request on.
- **FR-024**: Recipe answers MUST tell colours from photos apart from those given by hand. While a purchase
  advice relies on photo colours, it MUST keep the reminder to compare the pot or a swatch.
- **FR-025**: The user MUST be able to list readings by paint or photo, with the spread between them, and to
  remove one reading or all readings of a photo.
- **FR-026**: The Claude plugin MUST guide the agent through this feature from the photo to the confirmation.
- **FR-027**: Errors MUST state the cause and how to correct the request or data.

### Key Entities

- **Swatch photo**: a picture of one or more cards, recognised by its content, with file name and date.
- **Tile**: a painted area in the photo, with its position and paint.
- **Reference**: a neutral area in the photo whose colour is known or estimated: a paint, or anything else with
  a colour value.
- **Reading**: what one photo says about one paint, before correction, with the reference it depends on.
- **Measured colour**: the colour of a paint given by hand, or worked out from its readings. Kept apart from
  the chart colour.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: The user gets measured colours for all readable, usable tiles of a card with one photo and one
  confirmation.
- **SC-002**: For computer-made test photos with known colours, known light and no camera effects, every
  measured colour is within delta E00 1 of the true one, including with light that changes evenly across the
  card and four reference areas.
- **SC-003**: A photo with 20 tiles is measured, including the check picture, within 5 seconds.
- **SC-004**: With three readings where one is off by delta E00 20 and the others are within 2 of the true
  colour, the measured colour is within 3 of the true one.
- **SC-005**: On the user's example card, all 18 painted tiles are matched to the right paint after one
  confirmation.
- **SC-006**: Removing a photo gives every affected paint exactly the colour it would have if that photo had
  never been added.
- **SC-007**: Nothing is saved without confirmation, and no chart colour or ownership changes, in all tests.

## Assumptions

- Measured colours do not have to be precise now. No accuracy is promised for real photos, and the result
  says so. More photos improve chance errors, but not an error shared by all photos, such as a wrong
  reference colour or the same lamp every time.
- Cards are white plastic with raised tiles, one paint per tile, dry, with the code handwritten beside it.
  Other layouts work too, because the agent gives the tile positions.
- The user's current cards have unpainted tiles primed with 74.601 Grey, which can serve as reference. This
  is an example, not a rule of the tool.
- Photos come from a phone in any light, including a table light. Indirect daylight is recommended but not
  required.
- One reference corrects brightness and colour cast. It cannot correct a lamp that distorts some colours
  more than others.
- The agent can see the photo and give the tool a file it can open.
- This feature builds on the shelf, the catalogue and the plugin of feature 001.

**Out of scope**: swatches of mixed paints and correcting how strongly black or other paints affect a mix,
finding tiles without an agent, colour charts with many fields, colour meters beyond typing in their
value, showing metallic shine or transparency, using more product types in recipes, and a desktop interface.
