# Feature Specification: Printable Swatch Sheet

**Created**: 2027-01-01

**Status**: Implemented

**Input**: "I do not really want to spend time on doing a swatch of every paint I have, but it seems it is unavoidable." "Maybe the program can generate me a template for A4 paper that I can print and paint small areas as swatch? It can literally put names of paints in cells and I will add it." On a trial sheet made by hand: "Seems OK, but you repeated colours."

## What changes

| Situation | Today | From now on |
|---|---|---|
| Preparing swatches | The user paints tiles and writes each code in pencil | The program makes an A4 page to print. Each box has the name and code of its paint |
| Which paints | The user decides, with the line "Worth a swatch" on the shelf | The same paints are chosen already. The user adds or removes others |
| Measuring a photo | Click something neutral and then each swatch, and name its paint. The agent reads the codes from the photo | A photo of the sheet is enough. The program finds the boxes and knows their paints |
| Light that is not even | Better with several neutral places, which the user must think of | The sheet has places for the primer in all four corners |

Photos of other swatches are measured as today.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Print a sheet (Priority: P1)

The user wants real colours for a few paints. They open the sheet, see the paints that matter for their projects already chosen, and get a page to print.

**Why this priority**: Without the sheet there is nothing to paint or to measure. It is useful alone, because its photo can be measured as today.

**Independent Test**: Make a sheet with the owner's data, print it, and compare the boxes with the chosen paints.

**Acceptance Scenarios**:

1. **Given** three paints are worth a swatch for the projects, **When** the user starts a sheet, **Then** these three are chosen, and a picture of the page shows them.
2. **Given** the sheet, **When** the user adds or removes an owned paint, **Then** the picture of the page follows at once.
3. **Given** chosen paints, **When** the user saves the sheet, **Then** they get a file with A4 pages that any program can print. Every paint is on it once.
4. **Given** more paints than fit on one page, **When** the sheet is made, **Then** it has several pages, and each can be painted and photographed on its own.
5. **Given** the printed page, **When** the user reads it, **Then** it says at each box what to paint in it, and at the top in one or two sentences what to do.

---

### User Story 2 - Measure the sheet from one photo (Priority: P1)

The sheet is painted and dry. The user takes a photo of it and gives it to the program. All colours are there, each beside the name of its paint, and the user saves them.

**Why this priority**: This is where time is saved. Today each swatch needs a click and a name.

**Independent Test**: Give the program a photo of a painted sheet, taken by hand at an angle, and compare the result with the same photo measured by clicking.

**Acceptance Scenarios**:

1. **Given** a photo of a painted sheet, **When** the user opens it, **Then** the program recognises the sheet, marks the boxes in the photo and shows each measured colour beside the catalogue colour, without a click in the photo.
2. **Given** the result, **When** the user has not confirmed, **Then** nothing is saved.
3. **Given** the result, **When** the user leaves out a box, **Then** only the others are saved. Pressing that box in the photo brings it back with its paint.
4. **Given** the photo is upside down, sideways or at an angle, **When** it is opened, **Then** each box still belongs to its paint.
5. **Given** some boxes are not painted, **When** the photo is measured, **Then** they are left out and named as empty.
6. **Given** the sheet was printed on one computer, **When** its photo is opened on another one, **Then** it is recognised there too.

---

### User Story 3 - The same through the agent (Priority: P1)

The user asks the agent for a sheet, and later sends the photo.

**Why this priority**: The owner measured all colours so far through the agent, and both sides must be able to do the same.

**Independent Test**: Make the same sheet and measure the same photo in the app and through the agent, and compare.

**Acceptance Scenarios**:

1. **Given** the request "make me a swatch sheet", **When** the agent answers, **Then** it names the paints, shows the page and says where the file is.
2. **Given** a photo of a painted sheet, **When** the agent measures it, **Then** it gives no areas and no codes, and gets the same colours as the app.
3. **Given** the result, **When** the user confirms it, **Then** the agent saves it. Not before.

---

### User Story 4 - Know when a photo is not good enough (Priority: P2)

The photo is blurred, a corner is missing or a lamp shines on the sheet. The program says what is wrong, so that the user can take a better one while the sheet is still on the table.

**Independent Test**: Open photos with a missing corner, strong glare, and very uneven light.

**Acceptance Scenarios**:

1. **Given** a corner of the sheet is not in the photo, **When** it is opened, **Then** the program says so. Nothing is guessed.
2. **Given** glare on one box, **When** the photo is measured, **Then** that box is not measured, with the reason, and the others are.
3. **Given** the light differs strongly between the corners, **When** the photo is measured, **Then** the colours are corrected for it, and the user is told if the difference is too large to trust them.
4. **Given** the sheet is not recognised at all, **When** the photo is opened, **Then** the user can measure it by clicking, as today.

### Edge Cases

- **No paint is worth a swatch**: nothing is chosen. The user picks paints themselves.
- **A white or very light paint**: its box can look like an empty one. Then the program does not decide. It asks whether the box is painted, and leaves it out until the user says so.
- **Only one primer place is painted, or none**: with one, the sheet is measured with it and the user is told that light cannot be checked. With none, the user is asked to paint one, or to click something neutral as today.
- **The primer does not belong to the shelf any more, or its colour was corrected**: the colours follow the primer, as for every reference today.
- **The paint left the shelf between printing and the photo**: it is measured and saved, as any known paint today. A paint that the program does not know is shown with its code and not saved.
- **The same sheet is photographed again**, for example after more boxes were painted: it is another photo with its own readings, and the colours are combined as today. The same file is recognised as the same photo.
- **No grey primer on the shelf**: the sheet cannot be made. The program says which kind of paint is needed.
- **The page is small in the photo, or blurred**: its paints may not be readable. If the program still sees that it is a sheet, it asks for a closer photo. If not, the photo is measured by clicking.
- **A box counts as empty, but it is painted**: the user presses it in the photo, and it is measured.
- **The photo was saved before**: what was saved counts, with its corrections, and not the sheet.
- **Two sheets in one photo**: the user is asked to take one photo of each.
- **A page is printed smaller or larger than A4**: it is measured all the same.
- **A wrong paint in a box**: the user changes the paint of the box before saving. After saving, it is corrected as today.
- **Metallics, washes and effects**: the user can put them on a sheet. What the program does with their measured colours does not change here (feature 016).
- **The trial sheet that the owner has already printed**: it has no marks, so it is measured through the agent or by clicking, as today.

## User Experience *(mandatory)*

**Situation**: the user is at the computer and wants to prepare swatches. A day later they come back with the phone in hand.

**To the sheet**: the shelf has a button "Swatch sheet" beside "Refine colours with a photo", and the line "Worth a swatch for your projects" stands below both.

**The page for the sheet** has two parts:

1. Left: the owned paints, each with its colour and name, chosen or not. Two groups: "Worth a swatch" (chosen), and "Other paints", those without a measured colour first. One field shows which primer is used for the light. It is the one of the last measurement.
2. Right: a picture of the page as it will be printed, large, with a small picture for each further page.

One main button: "Save as PDF". Then a message says where the file is, with "Open", to print it, and "Show in folder".

**The printed page**: boxes of one size in a grid. The name stands below each box, and maker and code below the name, and no print is inside it. The four corner boxes are for the primer, with its name. At the top: "Paint each box so that no paper shows through. Let it dry. Take a photo of the whole page in even light." It is in the language of the app, and uses little ink.

**The photo**: the user opens it as any other photo of swatches, or drops it into the window. If it is a sheet, the page for refining shows at once: the photo with the marked boxes, and the list of paints, each with "before" and "now" colours side by side, large. Each can be left out. "Save" saves the rest.

| State | What is shown |
|---|---|
| No paint chosen | The page with the primer boxes only. "Save as PDF" cannot be pressed |
| Sheet recognised | "This is your swatch sheet." and the results |
| A box that may be empty | "Is this painted?" at the box, left out until it is answered |
| A box that cannot be measured | Its name with the reason |
| Corner missing | "One corner of the sheet is not in the photo. Take it again with the whole page." |
| A sheet that cannot be read | "The sheet cannot be read. Take a closer photo in focus." |
| Not a sheet | The page for refining as it is today |
| Saved | What changed. The photo can be removed again, as today |

**Both ways to each outcome**:

| Outcome | In the app | Through the agent |
|---|---|---|
| Get a sheet with the paints worth a swatch | "Swatch sheet", "Save as PDF" | Ask for a sheet |
| Choose other paints or another primer | Press them | Name them |
| See the page before printing | On the right | The agent shows the picture |
| Measure a photo of the sheet | Open or drop it | Send it |
| Leave out or correct a box | In the list | Say it |
| Bring back a box, or measure one that counts as empty | Press it in the photo | Say it |
| Save | "Save" | Confirm |

Nothing is missing on either side.

## Requirements *(mandatory)*

### Functional Requirements

**The sheet**

- **FR-001**: Both clients MUST make a sheet from a list of owned paints. If the user names none, it MUST start with the paints that are worth a swatch, as feature 014 names them, and no others.
- **FR-002**: The sheet MUST be a file with A4 pages that prints without this program. Each page MUST have up to 32 boxes for paints and four for the primer, one in each corner. All boxes MUST have one size, at least 20 by 20 mm.
- **FR-003**: Each paint MUST be on the sheet once, with maker, name and code outside of its box. Nothing MUST be printed inside a box.
- **FR-004**: The primer MUST be an owned paint that is neutral grey, with a known colour. White is not possible here, because its box cannot be told from an empty one, and black is too dark to show the light. The one of the last measurement MUST be proposed. Without one, the user MUST choose it.
- **FR-005**: A page MUST carry everything that is needed to recognise it and its paints, so that a photo of it is understood with another data folder or on another computer.

**The photo**

- **FR-006**: When a photo is given to be measured without areas, the program MUST look for a sheet in it and find all boxes, for any rotation, for a camera that is tilted up to 30 degrees, and for any print size. The photo MUST be in focus, and the page MUST take up at least two thirds of its height or width.
- **FR-007**: The program MUST measure with the painted primer places, and MUST correct for light that differs between them.
- **FR-008**: Only the middle of each box MUST be measured, so that paint that misses the edge or goes over it does not matter.
- **FR-009**: Boxes without paint MUST be recognised and left out. If that is not certain, the user MUST be asked.
- **FR-010**: Nothing MUST be saved before the user confirms. The user MUST be able to leave out a box, to bring it back, and to change its paint before.
- **FR-011**: What is saved MUST be the same as for a photo that was measured by clicking: a reading for each paint with its photo. It MUST be possible to correct and to remove it in the same way.
- **FR-012**: If the sheet or one of its corners is not found, the program MUST say what is missing and how to take a better photo, and MUST NOT guess. Measuring by clicking MUST stay possible.

**Agent**

- **FR-013**: Everything in the table "Both ways to each outcome" MUST work through the agent. It MUST NOT propose a sheet on its own. Its instructions MUST tell it to try a photo of swatches without areas first, if printed boxes are visible.

### Key Entities

- **Swatch sheet**: one or more pages with boxes, made from a list of paints and a primer. The program writes the file and does not read it again, because each page describes itself.
- **Box**: a place on a page that belongs to one paint, or to the primer.
- **Reading**: as today, the colour of one paint in one photo.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: From the shelf to the saved file, the paints worth a swatch need two presses.
- **SC-002**: From the opened photo to saved colours, a sheet where all is well needs one press, for any number of boxes.
- **SC-003**: In 50 generated photos within the limits of FR-006, with different angles, rotations, sizes and light, at least 48 sheets are recognised. No box is assigned to a wrong paint in any of them.
- **SC-004**: In these photos, the measured colours are within 2 (delta E 2000) of the true ones in at least 95 % of the boxes.
- **SC-005**: A photo of 12 megapixels is measured within 5 seconds.
- **SC-006**: App and agent give the same colours for the same photo.
- **SC-007**: The owner prints a sheet, paints it, takes one photo with the phone, and all painted boxes have the right paint.

## Assumptions

- The user has a printer, or someone prints the file for them. Paper in A4 is the only size.
- White paper is no reference for the light. Its white differs between makers, and it often contains brighteners. The primer is a better one, and the owner has it: 74.601 Grey.
- The primer is brushed or sprayed into its boxes. One known primer is enough for all four.
- Printed colours are not used for measuring, because printers differ.
- 32 boxes of this size fit on A4 with names below them: the trial sheet had 36 boxes, and the owner said that it seems fine.
- One photo is still only approximate. That does not change, and the more photos there are, the better the colour is known.
- "Worth a swatch" comes from feature 014, and measuring, saving, correcting and removing from features 002 and 005.

**Not included**: boxes for mixes, which come with feature 017 that learns from them, opening the print dialog from the app, paper sizes other than A4, a check whether the paint covers the paper, other makers' cards, and better colours for metallics and effects (feature 016).
