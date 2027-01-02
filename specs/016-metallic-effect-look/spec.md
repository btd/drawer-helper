# Feature Specification: Look of Metallics and Effects

**Created**: 2027-01-02

**Status**: Implemented

**Input**: "Can we improve how metallics and effects are shown in the catalogue? Current metallics are very far from what I see in the paint."

## What changes

| Situation | Today | From now on |
|---|---|---|
| Colour of a Game Color metallic | Nearly white, because the maker's chart shows the lightest reflection. Glorious Gold is `#F4E3C5` | The colour of the paint between its reflections, marked as estimated until it is measured |
| A metallic on the screen | A flat square, like any matt paint | A square with a metal sheen |
| An effect on the screen | A flat square | Blood and slime look wet, glow paints glow, rust and moss look rough |
| A metallic or effect without a colour in the catalogue | Shown as a paint without a colour | The same, with its kind visible |

Matt and satin paints, washes, primers and varnishes look as they do today.

### What the catalogue has today

| Paints | Count | Colours |
|---|---|---|
| Game Color Metallic | 9 | All nearly white (lightness 81 to 94 of 100) |
| Liquid Gold, no longer sold | 8 | All nearly white (lightness 85 to 97) |
| Squidmar Color Metallic | 7 | None |
| Metallics of the other ranges with "Metal" in their name | 138 | Believable. Seven are lighter than 80, and their names fit: Light Steel, Sterling Silver, Mithril, Radiant Yellow, Greenish Gold, Bright Gold, and a clear metal varnish |
| Metallics in Model Air | 12 | Believable |
| Metallics in Premium Airbrush and Arte Deco, no longer sold | 18 | Most are nearly white in Premium Airbrush. They stay as they are: nobody can buy them, and the owner uses no airbrush |
| Effects of Vallejo and Army Painter | 25 | 21 have a colour, 4 have none |

Seven of the nine Game Color metallics were also sold as Game Air with the same or nearly the same name. The maker's colours for those are believable:

| Paint | Catalogue now | Game Air |
|---|---|---|
| 72.052 Silver | `#EBEDEC` | `#A7ACB0` |
| 72.053 Chainmail | `#E4E5E9` | `#AEAEAE` |
| 72.054 Dark Gunmetal | `#DADADA` | `#6E6F71` |
| 72.055 Polished Gold | `#F8ECC2` | `#EBAE00` |
| 72.056 Glorious Gold | `#F4E3C5` | `#C4905E` |
| 72.057 Bright Bronze | `#E7D5BF` | `#95664C` |
| 72.058 Brassy Brass | `#E9D7CB` | `#A15323` |
| 72.059 Hammered Copper | `#DCCFC7` | None |
| 72.060 Tinny Tin | `#D5C7C6` | None |

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Metallics have believable colours (Priority: P1)

The user opens the shelf and sees Glorious Gold as gold and Hammered Copper as copper, near to what is in the pot.

**Why this priority**: This is the complaint. The colours also decide which metallic the program proposes for an effect or as a replacement, so wrong ones give wrong proposals.

**Independent Test**: Compare the colours of the nine Game Color metallics on the screen with the pots or with painted swatches.

**Acceptance Scenarios**:

1. **Given** the four metallics on the owner's shelf, **When** they are shown, **Then** silver is grey, gold is yellow-brown, copper is red-brown and tin is a dark brownish metal. None is nearly white.
2. **Given** a colour that is not from the maker's chart of this paint, **When** the paint is opened, **Then** it says "Estimated", and the maker's colour is still there to compare.
3. **Given** a metallic is measured from a swatch, **When** it is shown, **Then** the measured colour is used, as for every other paint.
4. **Given** bare metal is needed for chipped paint, **When** the program proposes an owned metallic, **Then** it is a silver or steel, and not copper, tin or gold.
5. **Given** a metallic is to be replaced, **When** the program lists the nearest ones, **Then** Glorious Gold gets a gold of Vallejo, and of The Army Painter the nearest one, True Copper. It no longer gets a paint that is only as pale as the chart.

---

### User Story 2 - A metallic looks like metal (Priority: P1)

The user sees at once which paints are metallic, without reading the type.

**Why this priority**: A flat brown square does not look like gold, even when the colour is right.

**Independent Test**: Show a gold metallic beside a matt paint of the same colour, and ask which one is metal.

**Acceptance Scenarios**:

1. **Given** a metallic and a matt paint with the same colour, **When** they stand side by side, **Then** the metallic has a dark part, its own colour and a bright reflection, and the matt one is flat.
2. **Given** two metallics, **When** they are compared side by side, **Then** the same part of each square shows its own colour, so that the difference can be seen.
3. **Given** the smallest and the largest square in the app, **When** a metallic is shown, **Then** the sheen is visible in both.

---

### User Story 3 - An effect looks like what it is (Priority: P2)

Blood looks wet, rust rough, and a glow paint shines.

**Why this priority**: It was asked for, but the colours of most effects are usable already, and the owner has no effect paint yet.

**Independent Test**: Show all effects of both makers and sort them into wet, glowing and rough without reading their names.

**Acceptance Scenarios**:

1. **Given** Fresh Blood, Rust and Plasma Coil Glow, **When** they are shown, **Then** the first has a wet highlight, the second a rough surface, and the third is brightest in the middle and fades outwards.
2. **Given** an effect without a colour, **When** it is shown, **Then** it is clear that the colour is unknown, and no colour is invented.

---

### User Story 4 - The same through the agent (Priority: P1)

The user asks the agent for their metallics, or gets a picture with a metallic in it.

**Why this priority**: Both sides must show the same.

**Independent Test**: Ask the agent for each of the nine metallics and compare colour, mark and picture with the app.

**Acceptance Scenarios**:

1. **Given** a metallic, **When** the agent names its colour, **Then** it is the same one as in the app, and the agent knows if it is measured, estimated or from the maker.
2. **Given** a picture from the agent that shows paints as balls, **When** a metallic or effect is in it, **Then** it has the same look as in the app.

---

### Edge Cases

- **A very dark or very light metallic**: the dark part and the reflection stay visible. On a white metal nothing can be brighter, so the dark part shows the sheen. A gunmetal gets a lighter reflection.
- **An airbrush metallic**: it looks like metal too, though its type is "airbrush".
- **A metallic without a colour** (the seven of Squidmar): shown as unknown with a metal sheen in neutral grey and the mark for a missing colour.
- **A metallic in an effect or a saved project**: the project keeps its paints. Only their shown colour changes.
- **A painted area in a picture**: it uses the new colour, without a sheen. The light and shade of the picture stay.
- **Measuring a metallic**: the program still says that one colour does not describe it fully.
- **A catalogue file of the user**: its colours win, as today. It can also say that a colour is estimated.
- **An effect whose kind is not known**: it is flat, as today.

## User Experience *(mandatory)*

**Situation**: the user looks for a paint on the shelf or in the catalogue, or sees a paint in a recipe, an effect or a shopping list. They know their pots and want to recognise them.

**No new screen, button or setting.** The square of a paint looks different wherever a paint is shown: shelf, catalogue search, paint details, effects, replacements, shopping list and measuring.

**The looks**:

| Look | Paints | What is seen |
|---|---|---|
| Metal | All metallics | A soft band of light across the square, with a darker part beside it |
| Wet | Blood, slime, vomit, bile, acid, oil | A small sharp highlight near the top |
| Glow | The glow paints | Brightest in the middle, darker to the edge |
| Rough | Rust, corrosion, verdigris, moss, frost | Small light and dark grains |
| Flat | Everything else | As today |

At least half of each square shows the colour of the paint unchanged. Nothing moves.

**Where a colour comes from** is one short sentence below the colour in the details of a paint, as today. For an estimate it also names the paint it is taken from. With an estimated colour, the maker's colour is shown smaller beside it. Cards already have the mark "Catalogue colour" for a colour that is not measured. With an estimate it says "Estimated colour" in the same place.

| State | What is shown |
|---|---|
| Estimated colour | The look with the estimated colour. "Estimated" in the details |
| Measured colour | The look with the measured colour |
| No colour | The look in neutral grey with the mark for a missing colour |
| Comparing before and now | Both squares have the same look |

**Both ways to each outcome**:

| Outcome | In the app | Through the agent |
|---|---|---|
| See a metallic or effect as it looks | In every square | In the pictures of the agent, which show colours as balls |
| Know if a colour is estimated | Details of the paint | The agent says it when it names the colour |
| See the maker's colour | Details of the paint | Ask for the paint |
| Replace an estimate by the real colour | Measure a swatch | Send a photo of a swatch |

Nothing is missing on either side.

## Requirements *(mandatory)*

### Functional Requirements

**Colours**

- **FR-001**: The nine Game Color metallics MUST get an estimated colour that stands for the paint between its reflections.
- **FR-002**: Where the maker sold a paint with the same or nearly the same name in another range with a believable colour, the estimate MUST be that colour. This covers seven of the nine.
- **FR-003**: For Hammered Copper and Tinny Tin, and for the eight Liquid Gold paints, the estimate MUST come from a comparable metallic of the same maker, or for Tinny Tin, which has none, from the colour that the owner confirmed in the sketch. Each one except Tinny Tin MUST be recorded with what it is based on.
- **FR-004**: The colour of the maker's chart MUST be kept beside the estimate.
- **FR-005**: A measured colour MUST win over an estimate, and an estimate over the maker's chart, everywhere a paint's colour is used or shown.
- **FR-006**: The colours of all other metallics MUST stay as they are. A primer and a varnish that the catalogue lists as metallics MUST get their real type.
- **FR-007**: Paints without a colour MUST stay without one.
- **FR-008**: The choice of bare metal and the order of replacements MUST work with the new colours. Copper, tin, gold, bronze and brass MUST NOT count as bare metal.

**Look**

- **FR-009**: Every paint MUST have one look: metal, wet, glow, rough or flat. It follows from what the catalogue says about the paint, and the app and the agent MUST use the same.
- **FR-010**: At least half of the area of a square MUST show the colour of the paint unchanged, in the same place for all paints with the same look.
- **FR-011**: The look MUST be recognisable in the smallest and the largest square of the app, and for very dark and very light colours.
- **FR-012**: The look MUST be used wherever the app shows a paint as a square, or a picture from the agent shows one as a ball. Mixes, wanted colours and painted areas MUST stay flat.
- **FR-013**: Only the picture of a paint changes. A look MUST NOT change any calculation.

**Honesty**

- **FR-014**: The details of a paint and the agent MUST say if its colour is measured, estimated or from the maker.
- **FR-015**: All new texts MUST be in English and Russian.

### Key Entities

- **Paint**: gets an optional estimated colour with its basis, beside the colour of the maker's chart.
- **Look**: how the surface of a paint is drawn: metal, wet, glow, rough or flat.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: None of the 17 corrected metallics is lighter than 80 of 100.
- **SC-002**: The owner says for each of their four metallics that the square is closer to the pot than before.
- **SC-003**: The owner names every metallic in a mixed list of 20 paints without reading the type.
- **SC-004**: With the owner's shelf, chipped paint proposes Silver 72.052.
- **SC-005**: For each of the nine Game Color metallics, the app and the agent give the same colour and the same origin.
- **SC-006**: Recipes for matt and satin paints are the same as before for all projects and test colours.
- **SC-007**: Scrolling the whole catalogue is as smooth as before.

## Assumptions

- Game Air metallics and Game Color metallics with the same or nearly the same name have about the same colour. Only the names support this so far. A swatch of Silver or Glorious Gold will show if it is true.
- One colour and a sheen are enough to recognise a metallic. How it really reflects depends on the light in the room.
- The colours of effects stay as the makers give them. Fresh Blood (`#F27466`) looks pale for blood, but no better source was found. A swatch corrects it.
- The four metallics of the owner can be painted on a swatch sheet later. Then the estimates no longer matter for them.

## Not included

- Metallics and effects in mixes. They are never mixed, as before.
- A metal sheen or wetness on painted areas in pictures.
- New looks for washes, contrast paints, primers and varnishes.
- Measuring how strongly a paint shines.
- Correcting the mixer from a real mix (planned as the next feature).
