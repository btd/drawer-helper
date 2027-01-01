# Feature Specification: Similar Paints from Other Makers

**Created**: 2027-01-01

**Status**: Draft

**Input**: "Also I would like to have a feature where I can select similar paints from different vendors, like Army Painter, widely available also." Agreed with the owner: Army Painter and Citadel,
own paints lead, buying is never pushed.

## What changes

Today the program knows 1,414 paints, all from Vallejo. This feature adds the paints of The Army Painter and Citadel, and answers for any paint: **which others look like it?**

| Situation | Today | From now on |
|---|---|---|
| A painting guide says "Mephiston Red" | The paint is unknown | The paints you own that look like it, and how to mix it |
| A Vallejo paint is missing, and the shop has only Army Painter | No help | The closest Army Painter and Citadel paint, with how it differs |
| You own a pot from Citadel | It cannot be put on the shelf | It is on the shelf and used in recipes |

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Find what looks like a paint (Priority: P1)

The user opens a paint, owned or not. Below its colour they see "Similar paints": first their own, then the closest of each other maker. Each has a large colour beside the one they look
for, its maker, range and type, and a few words on the difference.

**Why this priority**: This is the request.

**Independent Test**: Open a Vallejo, an Army Painter and a Citadel paint of each type, and compare what is shown with FR-006 to FR-012.

**Acceptance Scenarios**:

1. **Given** a Vallejo paint, **When** the user opens it, **Then** they see the closest paint of Army Painter and of Citadel, each next to the colour they look for.
2. **Given** a Citadel paint that is not owned, **When** the user opens it, **Then** their own similar paints come first, then how to mix it, then other makers.
3. **Given** a similar paint that is darker, **When** it is shown, **Then** it says "darker", and no number.
4. **Given** a wash, **When** the user opens it, **Then** only washes are shown as similar.
5. **Given** a paint without anything close, **When** the user opens it, **Then** the page says so and shows no weak match.
6. **Given** a similar paint, **When** the user presses it, **Then** its own page opens, and going back returns to the first one.

---

### User Story 2 - Paints of other makers on the shelf (Priority: P1)

The user bought a pot of "Abaddon Black". They type the name on the shelf, see it once as Base and once as Air, choose the Base one and add it. Recipes can use it from then on.

**Why this priority**: Own paints lead. Without this, a similar paint that was bought would be unknown to the program.

**Independent Test**: Add a paint with a code and one without from each maker, find a recipe that uses them, correct one colour, measure one with a swatch, and remove them again.

**Acceptance Scenarios**:

1. **Given** a paint without an article code, **When** the user adds it, **Then** it is on the shelf with maker, range and name, and no code is asked for or invented.
2. **Given** two paints with one name in different ranges, **When** the user types the name, **Then** both are shown with their range, and adding one leaves the other out.
3. **Given** a matte paint of another maker on the shelf, **When** a recipe is searched, **Then** it takes part like every other owned paint.
4. **Given** such a paint, **When** the user corrects its colour or measures a swatch, **Then** that works as for a Vallejo paint.
5. **Given** photos of pots from several makers, **When** the agent adds them, **Then** it finds them by maker, range and name, and asks only where more than one fits.

---

### User Story 3 - A colour named after another maker's paint (Priority: P2)

The user follows a guide that paints a cloak with "Mephiston Red". They choose this paint as the colour of the cloak. The recipes come from their own paints.

**Why this priority**: Most guides name Citadel paints. The step from there to an own recipe is short once the paints are known.

**Independent Test**: Give an area the colour of a Citadel paint that is not owned, in the app and through the agent.

**Acceptance Scenarios**:

1. **Given** an area, **When** the user chooses a paint of another maker as its colour, **Then** the area takes the colour and gets a recipe from owned paints, as with a Vallejo paint that is not owned.
2. **Given** such a paint, **When** an owned paint is almost the same, **Then** the recipe is that paint as it is.

---

### User Story 4 - Another maker when a paint is missing (Priority: P2)

The shopping list names a Vallejo paint. The user's shop does not have it. They press it and see what comes close from other makers.

**Why this priority**: It helps in the shop, but needs story 1.

**Independent Test**: Make a shopping list with a missing paint and go to its similar ones, in the app and through the agent.

**Acceptance Scenarios**:

1. **Given** a missing paint in a shopping list or beside a recipe, **When** the user presses it, **Then** its page with similar paints opens.
2. **Given** a plan, **When** it names a paint that would come closer, **Then** it is chosen as today, and no second paint to buy stands beside it.
3. **Given** the user bought the other paint and put it on the shelf, **When** they open the project, **Then** it tells which steps would change, as for every new paint.

---

### User Story 5 - The same through the agent (Priority: P1)

The user asks "what do I have that looks like Mephiston Red?" or "what is Magic Blue called at Army Painter?". The agent looks it up, shows the colours side by side, and does not answer from memory.

**Why this priority**: The app and the agent have to be able to do the same.

**Independent Test**: Do stories 1 to 4 through the agent only, then open the shelf in the app.

**Acceptance Scenarios**:

1. **Given** the name of a paint without its maker, **When** exactly one paint has it, **Then** the agent gets the answer without a question.
2. **Given** a name that several paints have, **When** the agent asks for it, **Then** the result lists them with maker and range, and the agent can name one of them.
3. **Given** a request for similar paints, **When** the result comes, **Then** it has an image with the colours side by side, and says which are owned.

### Edge Cases

- **A paint without a known colour**: it can be found and owned. Its page says that its colour is unknown, so nothing can be compared until the user measures or corrects it.
- **The corrected or measured colour differs from the chart**: similar paints are worked out from the better known colour, for both paints.
- **Two of the user's own paints are almost the same**: both are shown.
- **Discontinued paints**: they can be found, opened and owned. They are shown as similar only if the user owns them.
- **Metallic paints**: a flat colour says little about them. Only metallics are compared, and the page says that the shine is not compared.
- **Transparent paints, such as Contrast and Speedpaint**: compared among each other. The page says that they look different on another primer.
- **Spray cans, varnishes, media and technical paints**: they can be found and owned. They never enter a mix. No similar ones are shown for media and varnishes.
- **The same paint in two ranges of one maker, such as Base and Air**: two paints. A bottle for the airbrush is not shown as similar to a brush paint.
- **A name is written differently**, without an apostrophe or with other capitals: it is found.
- **Two makers use one name**: both are shown with their maker.
- **A maker that is not in the list**: as today, the user adds the paint by hand with its colour.
- **A list of paints changes later**: a paint on the shelf or in a project that is no longer in the list stays, with what is saved about it.

## User Experience *(mandatory)*

**Situation**: the user reads a guide, stands in a shop or looks at a gap on the shelf. They know one paint and need its counterpart.

**Shortest way**: shelf, type the name, press the paint. The answer is on that page.

**The page of a paint**, from top to bottom: its large colour with maker, range, type and code if it has one; "On your shelf" or "Not owned"; how to mix it, if it is not owned, as today;
"Similar paints". These are tiles of one size. Each is split into two halves, the colour looked for and the colour of this paint, with name, maker, range and the difference in words. Own paints
stand first under "Yours". One paint stands for each other maker. "More" shows up to five for each.

**The shelf**: paints without a code show maker and range where others show the code. Typing finds name, code, maker, range and type, in any order, such as "citadel black". Owned paints come first.

| State | What is shown |
|---|---|
| Nothing close from a maker | "Nothing similar from Citadel." |
| Colour unknown | "Its colour is not known. Measure a swatch or enter a colour to compare it." |
| Colours less certain | One line: "The colours of Citadel paints differ between sources. Check a swatch." |
| Nothing found for the typed name | As today, with the way to add it by hand |
| Name fits several paints (agent) | The list of them, with what to say to name one |

**Both ways to each outcome**:

| Outcome | In the app | Through the agent |
|---|---|---|
| Find a paint of any of the three makers | Type on the shelf | Search for paints |
| See similar paints, own ones first | Page of the paint | Ask for paints similar to one, with an image |
| See more of one maker | "More" | Ask for more, or for one maker |
| Put a paint without a code on the shelf, or take it off | Shelf | Add or change by maker, range and name |
| Correct or measure its colour | "Correct", "Refine colours with a photo" | The same tools as today |
| Use its colour for an area | "One of your paints", also finds paints that are not owned | Name the paint as the colour |
| From a missing paint to similar ones | Press it | Ask for similar ones |

Nothing is missing on either side.

## Requirements *(mandatory)*

### Functional Requirements

**Paints**

- **FR-001**: The program MUST know the paints of The Army Painter and Citadel besides those of Vallejo, each with maker, range, name, type, whether it is still made, its code if there is one, and its colour if it is known.
- **FR-002**: A paint without an article code MUST be identified by maker, range and name. A paint with a code MUST be identified by maker and code, as today. No code MUST be invented or shown where there is none.
- **FR-003**: Everything that works with a Vallejo paint today MUST work with a paint of the other makers: shelf, correction, swatches, recipes, colours of areas, steps, projects, shopping list, undo.
- **FR-004**: Every paint MUST have one of the types that exist today. Only matte and satin ones MUST enter mixes. Spray cans, paints for the airbrush, Contrast, Speedpaint, washes, metallics, technical paints and media MUST NOT.
- **FR-005**: Wherever a paint is shown, its maker and range MUST be shown too.

**Similar paints**

- **FR-006**: For every paint with a known colour, except varnishes and media, both clients MUST show similar paints: all owned ones that are close enough, then for each other maker, and for the same maker if the paint is not owned or not made any more, the closest one that is still made.
- **FR-007**: Paints MUST be compared only with paints of the same type, where matte and satin count as one.
- **FR-008**: The comparison MUST use the best known colour of each paint: measured before corrected before chart, as recipes do today.
- **FR-009**: The difference MUST be told in words: "almost the same", or in which direction it differs, such as "darker, less vivid". The app MUST NOT show a number. The agent gets the number too.
- **FR-010**: Up to which difference a paint is "almost the same", and from which it is not shown at all, MUST each be one named value, set in the plan.
- **FR-011**: The two colours MUST be shown side by side without a gap between them.
- **FR-012**: If the chart colours of a maker are less certain than those of others, the page MUST say so once. It MUST NOT call a paint the same.

**Buying**

- **FR-013**: Similar paints that are not owned MUST be marked as not owned. Their page MUST NOT ask the user to buy them.
- **FR-014**: Advice to buy in plans, recipes and shopping lists MUST follow the rules of today and name one Vallejo paint. Similar paints of other makers MUST be one press away from it, and not beside it.
- **FR-015**: If the user owns a paint that is almost the same as one they look for, this MUST be the first thing said.

**Agent**

- **FR-016**: Everything in the table "Both ways to each outcome" MUST work through the agent. Where a name fits several paints, the result MUST list them and change nothing.
- **FR-017**: The instructions of the agent MUST say that it looks up similar paints instead of answering from memory, that own paints come first, and that it does not suggest a purchase unless asked.

### Rules of earlier features that this one replaces

| Rule | Until now | From now on |
|---|---|---|
| 001 | A paint is known by maker and article code | By maker, range and name if it has no code |
| 001 | The list has Vallejo paints only | Three makers |

### Key Entities

- **Paint**: maker, range, name, type, still made or not, and optionally a code and a colour.
- **Similar paint**: a second paint of the same type, with the difference in words and whether it is owned. It is worked out each time and not saved.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: From the shelf, the user sees the counterpart of a paint after typing its name and one press.
- **SC-002**: Similar paints show within half a second after the press, on the owner's Mac.
- **SC-003**: All 1,235 paints of the two lists can be found by their name, and each can be put on the shelf and taken off without touching another one.
- **SC-004**: For every matte or satin paint on the owner's shelf, the page shows a paint of each other maker or says that there is none close enough.
- **SC-005**: No recipe contains a paint that is not matte or satin, checked with a shelf that has every paint of the three makers.
- **SC-006**: With the owner's shelf of today, every recipe and every advice to buy is the same as before this feature.
- **SC-007**: The owner looks at the counterparts of ten of their paints and says that the words fit the colours.

## Assumptions

- The lists were downloaded on 2026-12-31: 700 paints of The Army Painter, 257 of them without a code, and 535 of Citadel, 385 without. Within one maker and range no name occurs twice. 13 paints have no colour.
- Colours come from charts and are approximate. Where the two sources name the same Citadel paint in the same range, half of the 372 pairs differ by 7.5 or more (delta E), for The Army Painter half by 1.6 or less. 2 is about what one can just see. This is why "the same" is never promised.
- A trial with these colours: for the 38 matte and satin paints on the owner's shelf, the closest counterpart differs by 2.8 (The Army Painter) and 3.9 (Citadel) in the middle, and by 8.8 at most. So most have one that is close, and few have one that is equal.
- The lists do not say how glossy a paint dries. Ordinary brush paints of both makers count as matte.
- Acrylic paints of the three makers can be mixed with each other. The mix is an estimate, as with Vallejo paints.
- Advice to buy stays with Vallejo, because the owner buys there in bulk.
- Nothing saved has to be kept in its old form, except the paints on the owner's shelf, which are real.

**Not included**: other makers, prices and shops, replacing all paints of a project by those of another maker at once, and a list of all counterparts to print.
