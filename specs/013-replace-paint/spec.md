# Feature Specification: Several Ways to a Colour, and Replacing a Paint You Can't Get

**Created**: 2027-01-01

**Status**: Draft

**Input**: "I use purely Vallejo Game Color, and do not mix different types or series of paints, I do not even add Model Color of the same. Not all paints are always available in shops, so even with a
bulk order I sometimes need several." "Never should paints of different vendors be mixed." From three sizes of this feature the owner chose the smallest: stay with Vallejo, with Warpaints as a
replacement. They may move to Warpaints later, step by step.
Later the same day: "Can't I get several suggestions using different paints? I believe the same colour can be achieved with different combinations." And: "I need to disable some categories of paints to avoid them, for example speedpaints or airbrush. They must not be mixed with brush paints, and for speedpaints I have no use at all." On Warpaints Air: "I never tried this paint. We can just turn it off for now and stay with the Fanatic series."

## What changes

A **series** is the maker and range of a paint, such as Vallejo Game Color or Warpaints Fanatic.

| Situation | Today | From now on |
|---|---|---|
| A colour can be mixed in several ways | At most one recipe each with one, two and three paints | Up to four recipes from clearly different paints |
| A paint is sold out | No help | "Can't get it" shows what to do without it: own mix, another paint of the series, or a Warpaints Fanatic paint used pure |
| Recipes | May mix all matte paints that are owned | Drops of one recipe always come from one series |
| Advice to buy | Any Vallejo paint, also Model Color | Only the series the user paints with |
| Kinds of paint the user never uses | Found in every search, and can be suggested | Switched off once, then never offered. Speedpaints and airbrush paints are off from the start |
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

### User Story 2 - Several ways to the same colour (Priority: P1)

The user presses a colour and sees up to four recipes from clearly different paints, for example one from turquoise and one from green. They take the one whose paints are at hand, or try another one when the first looks wrong on the palette.

**Why this priority**: The estimate of a mix is never exact. A second way is the quickest help when the first one is off, and it often makes a missing paint unnecessary.

**Independent Test**: Plan colours with the owner's shelf, open each, and compare the paints of the recipes.

**Acceptance Scenarios**:

1. **Given** a colour that owned paints reach in several ways, **When** the user presses it, **Then** they see up to four recipes as tiles of one size, each beside the wanted colour. The closest comes first, and the one in use is marked.
2. **Given** two of the recipes, **When** the user compares them, **Then** their main paints differ, and at most half of the paints are the same.
3. **Given** the user owns matte paints of two series, **When** both reach the colour, **Then** recipes of both can be among them, each from one series.
4. **Given** only one way comes close, **When** the user looks, **Then** only that one is shown. Poor recipes are not added to fill the row.

---

### User Story 3 - Never mix two series (Priority: P1)

The shelf has Game Color and a pot of Warpaints. Every recipe uses one or the other. The user never has to check.

**Why this priority**: The owner's rule without exception. Without it, a replacement on the shelf would do harm.

**Independent Test**: Put paints of three series on the shelf, plan many colours, mix by hand in the app and through the agent, and look for a recipe with two series.

**Acceptance Scenarios**:

1. **Given** two series on the shelf, **When** recipes are searched, **Then** each has paints of one series only.
2. **Given** a mix by hand with one drop of Game Color, **When** the user adds another paint, **Then** only paints of Game Color are offered.
3. **Given** the agent tries a mix with two series, **When** it asks for the colour, **Then** it gets an error that names both, and nothing is saved.
4. **Given** a shelf with Game Color, **When** something is worth buying, **Then** it is a Game Color paint and never one of Model Color.

---

### User Story 4 - Warpaints on the shelf (Priority: P1)

The replacement arrived. The user types its name on the shelf and adds it.

**Why this priority**: Story 1 ends with a pot that the program has to know.

**Independent Test**: Add a matte paint and a wash, use one in a recipe, correct one colour, measure one with a swatch, and remove them.

**Acceptance Scenarios**:

1. **Given** a Warpaints paint, **When** the user types its name or code, **Then** it is found with maker and range, and can be added.
2. **Given** it is on the shelf, **When** the user opens a project, **Then** it tells which open steps would change, as for every new paint.

---

### User Story 5 - Kinds of paint I don't use (Priority: P1)

The user paints with a brush and has no use for speedpaints. They switch these kinds off once. From then on nothing offers them.

**Why this priority**: The list of Vallejo has 60 speedpaints (Xpress Color) and 451 airbrush paints, many with names and colours like those of the brush paints.

**Independent Test**: Switch a kind off and on, and look for its paints in the search, the advice, the replacements and the recipes.

**Acceptance Scenarios**:

1. **Given** a new shelf, **When** the user opens it, **Then** speedpaints and airbrush paints are off, and all other kinds are on.
2. **Given** a kind is off, **When** the user searches for a paint, **Then** its paints are not among the results, and one line says how many were left out. A press on the line shows them.
3. **Given** a kind is off, **When** advice to buy or a replacement is worked out, **Then** it never names a paint of this kind.
4. **Given** the user switches a kind on, **When** they search again, **Then** its paints are found. Airbrush paints and speedpaints still never enter a mix.

---

### User Story 6 - The same through the agent (Priority: P1)

"They are out of Beasty Brown, what now?" The agent asks the program, shows the colours side by side, and puts the chosen one into the plan.

**Why this priority**: The app and the agent have to be able to do the same.

**Independent Test**: Do stories 1 to 5 through the agent only, then open the app.

**Acceptance Scenarios**:

1. **Given** the question, **When** the agent answers, **Then** it shows the image and names the own mix first.
2. **Given** the agent marked a paint, **When** the app is open, **Then** it shows that within 2 seconds.

### Edge Cases

- **Metallics, washes, varnish and primer**: they are used as they are and never mixed, so any maker is fine. They are replaced only by a paint of the same type, and there is no own mix for them.
- **A step of an area uses Warpaints, the others Game Color**: allowed. Layers over dry paint are not a mix.
- **The sold out paint was one part of a mix**: the whole colour of the step is replaced, not the part.
- **An owned paint is of a kind that is switched off**: it stays on the shelf and is shown as not used. Steps that are done keep it. Nothing new uses it.
- **An airbrush paint is metallic**: it counts as an airbrush paint, so it is off with them.
- **The marked paint is owned**: it stays in recipes. The mark only stops advice to buy more.
- **A replacement is marked as well**: the next one is shown.
- **A saved recipe with two series**: it stays as the user made it. A new one is not offered with two.
- **A paint without a known colour**: it can be found and owned, but is not offered as a replacement.
- **The user owns more Warpaints than Game Color one day**: advice to buy follows, see FR-006. The same feature then replaces Warpaints by Game Color.
- **Two series have a paint of one name**: both are shown with maker and range.

## User Experience *(mandatory)*

**Situation**: the user has the shop open beside the shopping list. A paint is sold out.

**A missing paint**, in the shopping list, beside a recipe and on its own page, has "Can't get it". It opens up to three tiles of one size: "Mix it", "Another Game Color", "Warpaints Fanatic, pure". Each is split
into the wanted colour and the offered one, with the paints and the difference in words. A press takes it. If several steps need the paint, the tiles show the step where the difference is largest, and the number of steps.

**A colour** shows its recipes where "Other recipes and colours" shows them today. There are more of them, and nothing else is added.

**The shelf** shows each paint with its maker and range already. New is one row, "Kinds I use", with the names of the kinds flowing like text: matte, metallic, wash, ink, speedpaint, airbrush and so on. A press switches one on or off.

| State | What is shown |
|---|---|
| Nothing close without the paint | "Nothing you can get comes close." |
| A paint marked as not available | "Can't get it" is pressed at the paint, and a press takes it back |
| One of the three is missing | Only the others are shown |
| Replacement taken | What changed, with "Undo". The paint stays marked |

**Both ways to each outcome**:

| Outcome | In the app | Through the agent |
|---|---|---|
| Several ways to a colour | Press the colour | Ask for a recipe, which returns all of them with an image |
| What to do without a paint | "Can't get it" | Ask for replacements, with an image |
| Take a replacement | Press it | Choose it for the steps |
| Mark a paint as available again | Press "Can't get it" again | Say so |
| Switch a kind of paint off or on | "Kinds I use" on the shelf | Say so |
| Put a Warpaints paint on the shelf | Type its name or code | Add it, as today |
| Correct or measure its colour | "Correct", "Refine colours with a photo" | The same tools as today |

Nothing is missing on either side.

## Requirements *(mandatory)*

### Functional Requirements

**Series**

- **FR-001**: Every paint MUST belong to one series, which is its maker and its range. Besides the paints of Vallejo, the program MUST know those of Warpaints Fanatic, with its metallics, washes and effects, and no other range of The Army Painter. Everything that works with a Vallejo paint MUST work with them.
- **FR-002**: A recipe with more than one paint MUST have paints of one series only. This MUST hold for recipes that are searched, mixed by hand or tried through the agent. There MUST be no way to switch it off.
- **FR-003**: Every paint MUST keep being identified by maker and article code.
- **FR-004**: Only matte and satin paints MUST enter mixes, as today.

**Several ways**

- **FR-014**: For a colour, both clients MUST offer up to four recipes from owned paints. Two of them MUST have different main paints (the one with the most drops) and share at most half of the paints of the smaller one.
- **FR-015**: A further recipe MUST be about as close as the best one. The limit is the one that exists for sharing paints between areas. The limits of a recipe stay: at most 3 paints and 6 drops, and a third paint only if it is clearly closer.
- **FR-016**: The recommended recipe MUST be chosen as today. Further recipes MUST NOT change it.

**Kinds of paint**

- **FR-017**: The user MUST be able to switch each kind of paint off and on, for the whole shelf. The choice MUST be saved. Speedpaints and airbrush paints MUST be off at the start.
- **FR-018**: Paints of a kind that is off MUST NOT be used in new recipes, advice to buy or replacements. A search MUST leave them out and say how many.
- **FR-019**: Speedpaint MUST cover Xpress Color of Vallejo. Airbrush MUST cover every paint of a range made for the airbrush, also where the list calls it metallic.
- **FR-020**: Airbrush paints and speedpaints MUST NOT enter a mix, also when they are on.

**Buying**

- **FR-005**: The rules on when to advise a purchase MUST stay as they are.
- **FR-006**: Advice to buy a matte paint MUST name only the series with the most owned matte paints, and Game Color for an empty shelf. It MUST NOT name a paint that is marked as not available.

**Without a paint**

- **FR-007**: For a paint the user cannot get, both clients MUST offer, in this order and only if close enough: the best mixes of owned paints (FR-014), the closest other paint of the series, the closest Warpaints Fanatic paint, pure. If the paint is from Warpaints, the last one is from Game Color. Where such a paint does not fit every step, the other steps MUST use the own mix, and both clients MUST say so.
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
| Constitution III | Nothing on series | One sentence: a recipe has paints of one series. Confirmed with the plan |

### Key Entities

- **Series**: maker and range.
- **Kind in use**: for each kind of paint, whether the user uses it.
- **Not available**: a mark at a paint, set and removed by the user.
- **Replacement**: a mix or a paint that stands in for another, with the difference in words. It is worked out each time and not saved.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: From a missing paint, the user sees what to do without it after one press and within half a second.
- **SC-002**: With a shelf that has every paint of both makers, no recipe out of 1,000 random colours mixes two series, and no way in the app or through the agent makes one.
- **SC-003**: With the owner's shelf of today, all recommended recipes stay the same. Advice to buy differs only where it named a paint outside of Game Color.
- **SC-004**: Each of the 216 paints of Warpaints Fanatic can be found by name, put on the shelf and taken off.
- **SC-006**: With the owner's shelf of today, at least 40 % of the 235 test colours (the Game Color paints they do not own, and all of Warpaints Fanatic) have two or more clearly different recipes. Measured before the plan: 46 %.
- **SC-007**: With speedpaints and airbrush paints off, none of them is named in advice, replacements or recipes for the 235 test colours.
- **SC-005**: The owner tries ten Game Color paints they do not own and says that the offered ways make sense.

## Assumptions

- The list of The Army Painter was downloaded on 2026-12-31: 700 paints, of which 214 are Warpaints Fanatic. The range has 216: 162 acrylics, 18 metallics, 18 washes (17 colours and a medium) and 18 effects. The two effects that the list lacks are Gloss Varnish and Matt Varnish, which the printed overview of the maker shows. All other names are the same.
- The codes of Warpaints Fanatic run from WP3001 to WP3216 in the order of the printed overview. This is known for the 162 acrylics, and shops and the maker show it for 17 of the other 54, including the first and last metallic and wash and the last effect. The remaining 37 follow from the order. 8 effects and mediums have no colour.
- Warpaints does not always have something close: of the 111 matte Game Color paints, 54 have a Fanatic paint within a difference of 5 (delta E). This is why an own mix comes first and the third tile can be missing.
- Chart colours are approximate. A swatch decides.
- Dry paint of one maker can be painted over with that of another.
- Warpaints Fanatic is the series for replacements, because it is the current matte series of that maker.

- The colour of a mix is an estimate. If one paint is 1.5 times as strong as assumed, the mix is off by 5 (delta E, median of the owner's recipes), which is visible. Other drops of the same paints bring it back to about 2. Correcting the estimate from a real mix is a feature of its own and comes next.

**Not included**: the other ranges of The Army Painter, such as Warpaints Air, Speedpaint and the older Warpaints, correcting the estimate (next feature), a choice of which series to buy, comparing a miniature in two series (the owner finds it not practical), other makers, prices, and which shop has a paint.
