# Feature Specification: Replace a Paint You Can't Get

**Created**: 2027-01-01

**Status**: Draft

**Input**: "I use purely Vallejo Game Color, and do not mix different types or series of paints, I do not even add Model Color of the same. Not all paints are always available in shops, so even with a
bulk order I sometimes need several." "Never should paints of different vendors be mixed." From three sizes of this feature the owner chose the smallest: stay with Vallejo, with Warpaints as a
replacement. They may move to Warpaints later, step by step.

## What changes

A **series** is the maker and range of a paint, such as Vallejo Game Color or Warpaints Fanatic.

| Situation | Today | From now on |
|---|---|---|
| A paint is sold out | No help | "Can't get it" shows what to do without it: own mix, another paint of the series, or a Warpaints Fanatic paint used pure |
| Recipes | May mix all matte paints that are owned | Drops of one recipe always come from one series |
| Advice to buy | Any Vallejo paint, also Model Color | Only the series the user paints with |
| A pot of Warpaints was bought | It cannot be found on the shelf | It is on the shelf like every other paint |

## User Scenarios & Testing *(mandatory)*

### User Story 1 - "Can't get it" (Priority: P1)

The user orders in bulk. One paint is sold out. They press "Can't get it" at that paint and see what to do without it, so that no second order is needed.

**Why this priority**: This is the request.

**Independent Test**: Take a plan that needs a paint, press "Can't get it", and follow each of the offered ways.

**Acceptance Scenarios**:

1. **Given** a paint to buy, **When** the user presses "Can't get it", **Then** they see, in this order: a mix of owned paints, another paint of the same series, and a Warpaints Fanatic paint used pure. Each stands beside the wanted colour and says in words how it differs.
2. **Given** one of them, **When** the user presses it, **Then** the steps that needed the paint use it, and the shopping list follows.
3. **Given** a paint is marked so, **When** other projects or plans are worked out, **Then** it is not advised there either, until the user takes the mark back.
4. **Given** nothing comes close, **When** the user looks, **Then** it says so, and the paint stays on the list.

---

### User Story 2 - Never mix two series (Priority: P1)

The shelf has Game Color and a pot of Warpaints. Every recipe uses one or the other. The user never has to check.

**Why this priority**: The owner's rule without exception. Without it, a replacement on the shelf would do harm.

**Independent Test**: Put paints of three series on the shelf, plan many colours, mix by hand in the app and through the agent, and look for a recipe with two series.

**Acceptance Scenarios**:

1. **Given** two series on the shelf, **When** recipes are searched, **Then** each has paints of one series only.
2. **Given** a mix by hand with one drop of Game Color, **When** the user adds another paint, **Then** only paints of Game Color are offered.
3. **Given** the agent tries a mix with two series, **When** it asks for the colour, **Then** it gets an error that names both, and nothing is saved.
4. **Given** a shelf with Game Color, **When** something is worth buying, **Then** it is a Game Color paint and never one of Model Color.

---

### User Story 3 - Warpaints on the shelf (Priority: P1)

The replacement arrived. The user types its name on the shelf and adds it.

**Why this priority**: Story 1 ends with a pot that the program has to know.

**Independent Test**: Add a paint with a code and one without, use one in a recipe, correct one colour, measure one with a swatch, and remove them.

**Acceptance Scenarios**:

1. **Given** a Warpaints paint, **When** the user types its name or code, **Then** it is found with maker and range, and can be added.
2. **Given** a paint without an article code, **When** it is added, **Then** it shows maker and range and no code, and none is asked for.
3. **Given** it is on the shelf, **When** the user opens a project, **Then** it tells which open steps would change, as for every new paint.

---

### User Story 4 - The same through the agent (Priority: P1)

"They are out of Beasty Brown, what now?" The agent asks the program, shows the colours side by side, and puts the chosen one into the plan.

**Why this priority**: The app and the agent have to be able to do the same.

**Independent Test**: Do stories 1 to 3 through the agent only, then open the app.

**Acceptance Scenarios**:

1. **Given** the question, **When** the agent answers, **Then** it shows the image and names the own mix first.
2. **Given** the agent marked a paint, **When** the app is open, **Then** it shows that within 2 seconds.

### Edge Cases

- **Metallics, washes, varnish and primer**: they are used as they are and never mixed, so any maker is fine. They are replaced only by a paint of the same type, and there is no own mix for them.
- **A step of an area uses Warpaints, the others Game Color**: allowed. Layers over dry paint are not a mix.
- **The sold out paint was one part of a mix**: the whole colour of the step is replaced, not the part.
- **The marked paint is owned**: it stays in recipes. The mark only stops advice to buy more.
- **A replacement is marked as well**: the next one is shown.
- **A saved recipe with two series**: it stays as the user made it. A new one is not offered with two.
- **A paint without a known colour**: it can be found and owned, but is not offered as a replacement.
- **The user owns more Warpaints than Game Color one day**: advice to buy follows, see FR-006. The same feature then replaces Warpaints by Game Color.
- **Two series have a paint of one name**: both are shown with maker and range.

## User Experience *(mandatory)*

**Situation**: the user has the shop open beside the shopping list. A paint is sold out.

**A missing paint**, in the shopping list, beside a recipe and on its own page, has "Can't get it". It opens up to three tiles of one size: "Mix it", "Another Game Color", "Warpaints, pure". Each is split
into the wanted colour and the offered one, with the paints and the difference in words. A press takes it. If several steps need the paint, the tiles show the step where the difference is largest, and the number of steps.

**The shelf** stays as it is. Each paint shows its maker and range already.

| State | What is shown |
|---|---|
| Nothing close without the paint | "Nothing you can get comes close." |
| A paint marked as not available | "Can't get it" is pressed at the paint, and a press takes it back |
| One of the three is missing | Only the others are shown |
| Replacement taken | What changed, with "Undo" |

**Both ways to each outcome**:

| Outcome | In the app | Through the agent |
|---|---|---|
| What to do without a paint | "Can't get it" | Ask for replacements, with an image |
| Take a replacement | Press it | Choose it for the steps |
| Mark a paint as available again | Press "Can't get it" again | Say so |
| Put a Warpaints paint on the shelf | Type its name or code | Add it, as today |
| Correct or measure its colour | "Correct", "Refine colours with a photo" | The same tools as today |

Nothing is missing on either side.

## Requirements *(mandatory)*

### Functional Requirements

**Series**

- **FR-001**: Every paint MUST belong to one series, which is its maker and its range. The program MUST know the paints of The Army Painter besides those of Vallejo, and everything that works with a Vallejo paint MUST work with them.
- **FR-002**: A recipe with more than one paint MUST have paints of one series only. This MUST hold for recipes that are searched, mixed by hand or tried through the agent. There MUST be no way to switch it off.
- **FR-003**: A paint without an article code MUST be identified by maker, range and name. No code MUST be invented.
- **FR-004**: Only matte and satin paints MUST enter mixes, as today.

**Buying**

- **FR-005**: The rules on when to advise a purchase MUST stay as they are.
- **FR-006**: Advice to buy a matte paint MUST name only the series with the most owned matte paints, and Game Color for an empty shelf. It MUST NOT name a paint that is marked as not available.

**Without a paint**

- **FR-007**: For a paint the user cannot get, both clients MUST offer, in this order and only if close enough: the best mix of owned paints, the closest other paint of the series, the closest Warpaints Fanatic paint, pure. If the paint is from Warpaints, the last one is from Game Color.
- **FR-008**: The difference MUST be told in words, such as "a little darker". The app MUST NOT show a number. What is close enough MUST be one named value, set in the plan.
- **FR-009**: The mark MUST hold for the whole shelf, be saved, and be removable.
- **FR-010**: Taking a replacement MUST change only steps that are not done, and MUST be undoable.

**Agent and data**

- **FR-011**: Everything in the table "Both ways to each outcome" MUST work through the agent.
- **FR-012**: The instructions of the agent MUST say that paints of different series are never mixed, and that an own mix comes before a purchase.
- **FR-013**: Paints on the shelf and their measured colours MUST be kept when this feature is installed.

### Rules of earlier features that this one replaces

| Rule | Until now | From now on |
|---|---|---|
| 001, recipes | Any owned matte or satin paints | Those of one series |
| 001, purchase | Any paint of the catalogue | The series the user paints with |
| 001 FR-001 | Maker and article code | Maker, range and name if there is no code |
| Constitution III | Nothing on series | One sentence: a recipe has paints of one series. To be confirmed with the plan |

### Key Entities

- **Series**: maker and range.
- **Not available**: a mark at a paint, set and removed by the user.
- **Replacement**: a mix or a paint that stands in for another, with the difference in words. It is worked out each time and not saved.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: From a missing paint, the user sees what to do without it after one press and within half a second.
- **SC-002**: With a shelf that has every paint of both makers, no recipe out of 1,000 random colours mixes two series, and no way in the app or through the agent makes one.
- **SC-003**: With the owner's shelf of today, all recipes stay the same. Advice to buy differs only where it named a paint outside of Game Color.
- **SC-004**: Each of the 700 paints of The Army Painter can be found by name, put on the shelf and taken off.
- **SC-005**: The owner tries ten Game Color paints they do not own and says that the offered ways make sense.

## Assumptions

- The list of The Army Painter was downloaded on 2026-12-31: 700 paints, 257 without a code. Within one range no name occurs twice. 11 paints have no colour.
- Warpaints does not always have something close: of the 111 matte Game Color paints, 54 have a Fanatic paint within a difference of 5 (delta E). This is why an own mix comes first and the third tile can be missing.
- Chart colours are approximate. A swatch decides.
- Dry paint of one maker can be painted over with that of another.
- Warpaints Fanatic is the series for replacements, because it is the current matte series of that maker.

**Not included, possible later**: saying that new paints come from Warpaints from now on, planning an area from one of its groups of six tones, and comparing a miniature in both series. Nothing here stands
in the way of them. Also not included: other makers, prices, and which shop has a paint.
