# Feature Specification: Paint Series, and Moving from One to Another

**Created**: 2027-01-01

**Status**: Draft

**Input**: "As of now I use purely Vallejo Game Color, and do not mix different types or series of paints, I do not even add Model Color of the same. Two things worry me. Not all paints are
always available in shops, so even with a bulk order I sometimes need several. And Vallejo is the worse vendor compared to Warpaints: Army Painter provides tons of supporting materials that make it
convenient, at a similar price." "It is possible that I will eventually replace all the paints and move to Army Painter, for example, but the process will be gradual." "Never should paints of
different vendors be mixed."

This replaces the first draft of the same day, which was about looking up similar paints of any maker.

## What changes

A **series** is a set of paints made to be mixed with each other, such as Vallejo Game Color or Warpaints Fanatic.

| Situation | Today | From now on |
|---|---|---|
| Recipes | May mix all matte paints that are owned | Drops of one recipe always come from one series |
| Advice to buy | Any Vallejo paint, also Model Color | Only the series the user buys |
| A paint is sold out | No help | What to do without it: own mix, another paint of the series, or one of another series used pure |
| Moving to Warpaints Fanatic | Not possible | Say "I buy Warpaints Fanatic now". Old pots are used up, new ones come from there |

**How Fanatic differs**: its 162 matte paints are 27 groups of six tones, from dark to light. Shadow, base and highlight of an area can be three paints of one group, each used pure. This is how the
owner paints, from dark to light, without mixing.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Never mix two series (Priority: P1)

The shelf has Game Color and the first pots of Fanatic. Every recipe uses one or the other. The user never has to check.

**Why this priority**: The owner's rule without exception. Without it, a second series on the shelf would do harm.

**Independent Test**: Put paints of three series on the shelf, plan areas of all colours, mix by hand in the app and through the agent, and look for a recipe with two series.

**Acceptance Scenarios**:

1. **Given** two series on the shelf, **When** recipes are searched, **Then** each has paints of one series only, and the recipe says which one.
2. **Given** a mix by hand with one drop of Game Color, **When** the user adds another paint, **Then** only paints of Game Color are offered.
3. **Given** the agent tries a mix with two series, **When** it asks for the colour, **Then** it gets an error that names both, and nothing is saved.
4. **Given** an area, **When** its recipes are worked out, **Then** shadow, base and highlights come from the same series.
5. **Given** a shelf with Game Color only, **When** something is worth buying, **Then** it is a Game Color paint and never one of Model Color.

---

### User Story 2 - "Can't get it" (Priority: P1)

The user orders in bulk. One paint is sold out. They press "Can't get it" at that paint and see what to do without it, so that no second order is needed.

**Why this priority**: The first worry of the owner. It helps on the day it is built, also without any change of the maker.

**Independent Test**: Take a plan that needs a paint, press "Can't get it", and follow each of the offered ways.

**Acceptance Scenarios**:

1. **Given** a paint to buy, **When** the user presses "Can't get it", **Then** they see, in this order: a mix of owned paints, another paint of the same series, and one of the other series that is used pure. Each stands beside the wanted colour and says in words how it differs.
2. **Given** one of them, **When** the user chooses it, **Then** the steps that needed the paint use it, and the shopping list follows.
3. **Given** a paint is marked so, **When** other projects or plans are worked out, **Then** it is not advised there either, until the user says that it is available again.
4. **Given** nothing comes close, **When** the user looks, **Then** it says so, and the paint stays on the list.

---

### User Story 3 - Buy another series from now on (Priority: P1)

The user decides to move. On the shelf they change "I buy" from Game Color to Warpaints Fanatic. Nothing else changes that day: all pots stay, all projects keep their recipes. From then on, whatever is
missing is advised from Fanatic.

**Why this priority**: The second worry, and the way the owner wants to go.

**Independent Test**: Change the series, plan a new miniature with a shelf that lacks some colours, buy what is advised, and plan again.

**Acceptance Scenarios**:

1. **Given** "I buy" is Fanatic, **When** an area can be painted well with owned Game Color, **Then** it is, and nothing is advised.
2. **Given** an area that the shelf cannot reach, **When** paints are advised, **Then** they are all from Fanatic and enough for the whole area, used pure.
3. **Given** a new pot of Fanatic, **When** the user types its name or code on the shelf, **Then** it is added, and the program says which open steps would change, as for every new paint.
4. **Given** a half painted miniature, **When** the series changes, **Then** its recipes stay until the user asks for new ones.
5. **Given** the user changes their mind, **When** they set "I buy" back, **Then** only the advice changes.

---

### User Story 4 - An area from one group (Priority: P2)

The user paints a cloak with Fanatic. The program proposes one group of six tones, and from it the paint for the shadow, the base and the highlight. The other tones are shown, so that they can take a darker or
a lighter one.

**Why this priority**: It is what makes the other series convenient. Stories 1 to 3 work without it, with paints chosen one by one.

**Independent Test**: Plan areas with colours from each group and compare the steps with the order of the group.

**Acceptance Scenarios**:

1. **Given** an area and a series with groups, **When** it is planned, **Then** shadow, base and highlight are paints of one group in the order dark to light, if that group is close enough to the wanted colours.
2. **Given** such an area, **When** the user opens a step, **Then** the six tones stand in a row as large colours, and the used and the owned ones are marked.
3. **Given** the user takes a lighter tone for the highlight, **When** they save, **Then** picture and shopping list follow.
4. **Given** no group fits all steps, **When** the area is planned, **Then** single paints or a mix of the series are used.

---

### User Story 5 - Try a series before buying (Priority: P2)

The user wonders how the next miniature would look with Fanatic. They see it beside the plan of today, with the list of what they would have to buy for each.

**Why this priority**: The move costs money. Seeing it on an own miniature is better than a table of colours.

**Independent Test**: Compare a saved project in both series, take one over, and undo it.

**Acceptance Scenarios**:

1. **Given** a project, **When** the user compares series, **Then** two pictures of the miniature stand side by side, each with the number of paints to buy and their names. Nothing is changed.
2. **Given** the comparison, **When** the user takes the other series, **Then** the steps that are not done change to it, and "Undo" takes it back.
3. **Given** paints of the other series are owned already, **When** it is compared, **Then** they are not on the list.

---

### User Story 6 - The same through the agent (Priority: P1)

"They are out of Beasty Brown, what now?" "I buy Warpaints from now on." "How would the knight look in Fanatic?" The agent answers each from the program.

**Why this priority**: The app and the agent have to be able to do the same.

**Independent Test**: Do stories 1 to 5 through the agent only, then open the app.

**Acceptance Scenarios**:

1. **Given** the agent changes the series that is bought, **When** the app is open, **Then** it shows it within 2 seconds.
2. **Given** a question about replacing a paint, **When** the agent answers, **Then** it shows the image with the colours side by side and names the own mix first.

### Edge Cases

- **Shelf with Game Color and only a few pots of Fanatic**: areas stay with Game Color as long as it reaches them. Fanatic has to reach a whole area to be used for it.
- **Black and white**: each series needs its own for mixing. They are advised only when a recipe needs them.
- **An area that no single series on the shelf reaches**: the best one is used, and the page says how it differs, as today. Two series are never combined to get closer.
- **Two areas beside each other in different series**: allowed. Layers over dry paint are not a mix.
- **The user changes one step of an area by hand to a paint of another series**: allowed, because it is used pure on dry paint.
- **Metallics, washes, varnish and primer**: they are used as they are and never mixed, so any maker is fine. Advice names those of the maker that is bought.
- **Effects**: each step of an effect is one recipe and follows the same rule.
- **The same colour name in two series**: both are shown with maker and series.
- **A saved recipe with two series**: it stays as the user made it. A new one is not offered with two.
- **A paint of Model Color on the shelf**: it is its own series. It is used only for recipes of its own.
- **A paint without an article code**, such as a Fanatic wash in the list: known by maker, series and name.
- **A swatch differs from the chart**: as today, the measured colour counts, in every series.

## User Experience *(mandatory)*

**Situation**: the user plans or orders at the desk. They want to know what to take or buy, and not think about series.

**Shelf**: at the top "I buy", a choice between the series with groups of matte paints that are still made: the owned ones and Warpaints Fanatic first. Paints are sorted by series, each with its heading, as soon as there is more than one.

**A missing paint**, in the shopping list, beside a recipe and on its own page, has "Can't get it". It opens up to three tiles of one size: "Mix it", "Another Game Color", "Warpaints Fanatic, pure". Each is
split into the wanted colour and the offered one. A press takes it.

**An area** shows its series once, under its name, and not at each paint, if the shelf has more than one. In a series with groups, a step shows the row of six tones.

**Compare**: from the shopping list of a project. Two pictures, below each the series, "Nothing to buy" or "5 paints to buy" with the list, and the button "Use this".

| State | What is shown |
|---|---|
| One series on the shelf | No heading and no name of the series at areas. Everything looks as today |
| Nothing close without the paint | "Nothing you can get comes close." |
| A paint marked as not available | "Can't get it" is pressed at the paint, and a press takes it back |
| Comparing | Both frames at once, the pictures follow |
| Colour unknown | The paint is not offered as a replacement |

**Both ways to each outcome**:

| Outcome | In the app | Through the agent |
|---|---|---|
| Say which series is bought | "I buy" on the shelf | Set it |
| Put a paint of another series on the shelf | Type its name or code | Add it, as today |
| What to do without a paint | "Can't get it" | Ask for replacements, with an image |
| Take a replacement | Press it | Choose it for the steps |
| Mark a paint as available again | Press "Can't get it" again | Say so |
| Choose the series of an area | On the page of the area | Name it when changing the area |
| Take another tone of a group | Press it in the row | Name the paint for the step |
| Compare two series for a project | "Compare" at the shopping list | Ask for the comparison, with an image |
| Take the other series over | "Use this" | Name the series for the project |

Nothing is missing on either side.

## Requirements *(mandatory)*

### Functional Requirements

**Series**

- **FR-001**: Every paint MUST belong to one series, which is its maker and its range. The program MUST know the paints of The Army Painter besides those of Vallejo.
- **FR-002**: A recipe with more than one paint MUST have paints of one series only. This MUST hold for recipes that are searched, mixed by hand or tried through the agent. There MUST be no way to switch it off.
- **FR-003**: All steps that are worked out for an area MUST come from one series: the one that reaches the area best with owned paints, unless the user chose one.
- **FR-004**: A paint without an article code MUST be identified by maker, range and name. No code MUST be invented.
- **FR-005**: If the shelf has one series of matte paints, no page MUST mention series, except "I buy".

**Buying**

- **FR-006**: The user MUST be able to say which series they buy. At the start it is the one with the most owned paints, and Vallejo Game Color for an empty shelf.
- **FR-007**: Advice to buy matte paints MUST name only that series. If it differs from the series of an area, it MUST cover the whole area and use the new paints pure.
- **FR-008**: The rules on when to advise a purchase MUST stay as they are. Changing the series MUST NOT advise anything by itself.

**Without a paint**

- **FR-009**: For a paint the user cannot get, both clients MUST offer, in this order and only if close enough: a mix of owned paints, the closest other paint of the series, the closest paint of another series, pure. Owned ones come first within each.
- **FR-010**: The difference MUST be told in words, such as "a little darker". The app MUST NOT show a number. What is close enough MUST be one named value, set in the plan.
- **FR-011**: A paint marked as not available MUST NOT be advised anywhere until the mark is taken back. If it is owned, it MUST stay in recipes.
- **FR-012**: Which other series FR-009 looks in MUST be Warpaints Fanatic when Game Color is bought, and the series the user owns most of otherwise.

**Groups**

- **FR-013**: For a series with groups from dark to light, an area MUST be planned from one group if it is close enough, in the order of the group and with each paint pure.
- **FR-014**: The user MUST be able to take any other tone of the group for a step.

**Comparing**

- **FR-015**: Both clients MUST show a project in two series side by side, each with what would have to be bought. A plan with paints that are not owned MUST be marked as such, and MUST NOT be saved unless the user takes it.
- **FR-016**: Taking a series over MUST change only steps that are not done, and MUST be undoable.

**Agent and data**

- **FR-017**: Everything in the table "Both ways to each outcome" MUST work through the agent.
- **FR-018**: The instructions of the agent MUST say that paints of different series are never mixed, and that an own mix comes before a purchase.
- **FR-019**: Paints on the shelf and their measured colours MUST be kept when this feature is installed.

### Rules of earlier features that this one replaces

| Rule | Until now | From now on |
|---|---|---|
| 001, recipes | Any owned matte or satin paints | Those of one series |
| 001, purchase | Any paint of the catalogue | The series that is bought |
| 001 FR-001 | Maker and article code | Maker, range and name if there is no code |
| Constitution II and III | Nothing on series | One sentence each: a recipe has one series, and a comparison may show paints that are not owned. To be confirmed with the plan |

### Key Entities

- **Series**: maker and range. May have groups of tones in a fixed order.
- **Group**: six paints of a series from dark to light.
- **Bought series**: one choice for the whole shelf.
- **Not available**: a mark at a paint, set and removed by the user.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: With a shelf that has every paint of the lists, no recipe out of 1,000 random colours mixes two series, and no way in the app or through the agent makes one.
- **SC-002**: With the owner's shelf of today, all recipes stay the same. Advice to buy differs only where it named a paint outside of Game Color.
- **SC-003**: From a missing paint, the user sees what to do without it after one press and within half a second.
- **SC-004**: For each of the 27 groups, an area with the colours of three of its tones gets these three paints.
- **SC-005**: Changing the bought series takes two presses and changes no saved recipe.
- **SC-006**: A comparison of a project with ten areas shows within 2 seconds on the owner's Mac.
- **SC-007**: The owner compares one own miniature in both series and says that it helps to decide.

## Assumptions

- The list of The Army Painter was downloaded on 2026-12-31: 700 paints, 257 without a code. All 162 matte Fanatic paints with a colour have a code. By lightness, their codes form 27 runs of six from dark to light. The maker sells these as "Flexible Triads" and describes the same use: dark ones for shadows, light ones for edges.
- A replacement one for one is not possible: of the 38 matte Game Color paints the owner has, 8 have a Fanatic paint that is practically equal, 12 a close one, and 18 a clearly different one. So the move goes by area and project, not by pot.
- Chart colours are approximate. A swatch decides.
- Fanatic paints are mixed with each other as Game Color paints are. Nothing was measured yet.
- Dry paint of one maker can be painted over with that of another.
- The owner buys singles or groups. Prices and shops are not known to the program.

**Not included**: Citadel and other makers, prices, which shop has a paint, a list that says which new paint replaces which old one, and showing how far the move has come.
