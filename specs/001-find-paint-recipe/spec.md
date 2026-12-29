# Feature Specification: Find a Paint Recipe

**Feature Branch**: `001-find-paint-recipe`

**Created**: 2026-12-29

**Status**: Draft

**Input**: User description: "find a recipe for a colour from paints I own"

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Get a recipe from my own paints (Priority: P1)

At the painting desk, the user tells an agent which colour they want. The agent answers with a recipe
that uses only paints on the user's shelf, in whole drops, and says how close it will get.

**Why this priority**: this is the feature. Everything else makes its answer easier to trust.

**Independent Test**: with a shelf of known paints, ask for a colour and check that the recipe uses
only owned paints, follows the drop rules and reports its predicted colour and error.

**Acceptance Scenarios**:

1. **Given** a shelf with several mixable paints, **When** the user asks for a colour, **Then** they
   get a recommended recipe with paint names and codes, whole drops, predicted colour and error.
2. **Given** an owned mixable paint that already has the target colour, **When** the user asks for
   that colour, **Then** that paint alone is recommended.
3. **Given** a paint that is known but not owned and would match better, **When** the user asks for a
   colour, **Then** that paint is not
   used in any recipe.
4. **Given** a shelf that includes metallics, washes, primers and varnishes, **When** the user asks
   for a colour, **Then** none of them appear in a recipe.
5. **Given** a 3-paint mix that is only slightly closer than the best simpler recipe, **When** the
   user asks for that colour, **Then** the 3-paint mix is not offered.

---

### User Story 2 - Keep my shelf up to date (Priority: P2)

The user tells the agent which paints they own, bought or used up, by vendor and name or article code,
for example "I bought Vallejo 72.021". The next recipe takes it into account.

**Why this priority**: recipes are only as good as the shelf behind them, and editing files by hand is
slow and error-prone.

**Independent Test**: starting from an empty shelf, add paints by code and by name, mark one as used
up, and check that listing the shelf shows exactly the expected paints.

**Acceptance Scenarios**:

1. **Given** a paint in the catalogue, **When** the user says they own it, giving its vendor and
   article code or name, **Then** it is on the shelf without the user supplying any other details.
2. **Given** a name that matches several paints, **When** the user adds it, **Then** nothing is
   changed and the matching paints are listed so the user can choose.
3. **Given** a paint that is not in the catalogue, **When** the user adds it, **Then** they are told
   which details are needed, and the paint is saved once these are given.
4. **Given** an owned paint, **When** the user says it is used up, **Then** it is no longer used in
   recipes, but its details are kept for when it is bought again.
5. **Given** a list of paints, **When** the user adds them in one request, **Then** all recognised paints
   are saved, and the unknown or ambiguous ones are listed for the user to resolve.
6. **Given** the shelf was changed elsewhere since it was read, **When** an edit is saved, **Then**
   the other change is not lost.
7. **Given** a paint with a chart colour, **When** the user gives a measured colour for it, **Then**
   recipes use the measured colour, and the chart colour is kept unchanged.
8. **Given** photos of paint pots, **When** the user asks the agent to add them, **Then** the agent lists
   what it read and what it is unsure of, and saves only the paints the user confirms.

---

### User Story 3 - Know when to stop mixing and buy a paint (Priority: P3)

The user asks for a colour their paints cannot produce well, such as a bright clean turquoise. The
answer says so plainly, gives the closest mix, and names the one paint worth buying instead.

**Why this priority**: endless mixing towards a colour the shelf cannot reach wastes paint and time. The
user needs a clear point at which to stop.

**Independent Test**: with a shelf of only dark, dull paints, ask for a bright colour that a catalogue
paint matches. Check that the advice is to buy that paint, and that asking for a colour the shelf can
reach gives no purchase suggestion.

**Acceptance Scenarios**:

1. **Given** a close match from the shelf, **When** the user asks for the colour, **Then** the advice is
   to mix it and no purchase is suggested.
2. **Given** a near match and a clearly closer catalogue paint, **When** the user asks for the colour,
   **Then** the advice is that the mix is usable, and the closer paint is named as an option.
3. **Given** the shelf cannot reach the colour and a catalogue paint can, **When** the user asks for it,
   **Then** the advice is to stop mixing and buy that paint, named with vendor and code.
4. **Given** neither the shelf nor any catalogue paint reaches the colour, **When** the user asks for it,
   **Then** the result says so and does not suggest a purchase.
5. **Given** a near or out-of-reach result, **When** it is shown, **Then** it says in words how the mix
   differs, for example "duller and slightly darker".
6. **Given** the target is a metallic, wash or other paint that cannot be mixed, **When** the user asks
   for it, **Then** they are told to use it if they own it, or to buy it if they do not.

---

### User Story 4 - Plan a whole miniature and get one paint list (Priority: P4)

Before painting, the user and an agent work out the colours for a miniature from pictures. The user asks
about all of them at once and gets one overview, plus one shopping list.

**Why this priority**: this is how the user plans, and paints are bought several at a time.
Separate answers per colour would lead to overlapping purchases.

**Independent Test**: ask for a set of colours where some can be mixed and two similar ones are out of
reach but matched by the same catalogue paint. Check that each colour has its own advice and that the
shopping list contains that paint once.

**Acceptance Scenarios**:

1. **Given** several colours, **When** the user asks about them in one request, **Then** each one gets its
   own recipe and advice, labelled with the name the user gave it, such as "cloak".
2. **Given** two out-of-reach colours that one paint covers well, **When** the shopping list is made,
   **Then** that paint is listed once, with both colours it is for.
3. **Given** colours with usable mixes and clearly closer paints, **When** the shopping list is made,
   **Then** those paints are listed as optional, separate from the needed ones.
4. **Given** every colour can be mixed closely, **When** the user asks, **Then** the result says that
   nothing needs to be bought.
5. **Given** one colour in the request is invalid, **When** the user asks, **Then** the others are still
   answered and the invalid one is named.

---

### User Story 5 - See the options instead of imagining them (Priority: P5)

The user sees the target and each offered recipe as a picture on a shaded volume, with a greyscale
copy, and picks by eye.

**Why this priority**: colour codes and error numbers mean little to someone who cannot picture the
colour. It ranks last only because it needs recipes to exist first.

**Independent Test**: ask for a colour and check that one image shows the target and every offered
recipe, labelled, in colour and in greyscale.

**Acceptance Scenarios**:

1. **Given** one or more recipes, **When** the result is returned, **Then** it includes an image
   showing the target and each recipe on the same shaded shape under the same light.
2. **Given** that image, **When** the user looks at it, **Then** each item is labelled to match the
   recipe text, and a greyscale copy is included.
3. **Given** a client that cannot display images, **When** the result is returned, **Then** the text
   alone is enough to mix the paint.

### Edge Cases

- **The shelf is missing or empty**: the user is told there are no paints yet and how to add them.
- **The shelf has no mixable paints**: the result says which product types were excluded.
- **Only one mixable paint is owned**: that paint is returned, marked out of reach if it is not close.
- **An owned paint has no colour value**: it is left out of the calculation and named in the result.
- **The shelf file is invalid**: no recipe is returned; the error names the file and the problem.
- **The colour cannot be understood**: the error shows accepted forms with an example.
- **The target is a paint without a colour value**: the error says so and asks for a colour instead.
- **The target colour cannot be shown on a screen**: the recipe still uses the exact colour, and the
  image is marked as approximate.
- **The user adds a paint they already own**: nothing changes and the user is told.
- **A label in a photo cannot be read, or fits several paints**: that paint is listed as unsure with its
  possible matches, and is not saved until the user settles it.
- **Two vendors use the same code or name**: the paints are kept apart by vendor.
- **Saving fails**: the previous shelf data stays intact and the user is told.
- **Two recipes are equally close**: the one with fewer paints wins, then the one with fewer drops.
- **The user wants a metallic effect but gives only a colour**: only the colour is matched, and the
  result does not claim to reproduce metallic shine.

## UX Design

**Situations and goals**: there are two.

- **Planning, before painting starts**: the user shares reference pictures and photos with an agent, and
  together they check which colours the shelf covers and whether any new paint is needed. Today the agent
  recalls the user's paints from its memory. The shelf replaces that with a reliable list.
- **Painting, at the desk**: the user has a brush in hand and a model in front of them. They want to know
  what to put on the palette, with as little reading and typing as possible.

**Shortest path**: one request, one answer. "How do I mix #2F6F73?" returns the recipe with no
follow-up questions. "I bought Vallejo 72.021" is equally one request.
The shelf, limits and thresholds are already known and are never asked for.

**What the user sees, in order**:

1. The verdict and advice: mix it, the mix is usable but a named paint is closer, or stop and buy.
2. The recommended recipe, for example "3 drops Magic Blue (72.021) + 2 drops Moon Yellow (72.005)".
3. The image comparing the target with every offered recipe and any paint suggested for purchase.
4. Alternatives, if any: at most one recipe for each number of paints, so never more than three
   options in total.
5. Notes that affect trust: colours taken from the manufacturer's chart rather than measured, paints
   left out, and a reminder to check a dry swatch before painting the model.

**Adding paints from photos**: the user sends one or more photos and says "add these". The agent answers
with one list: recognised paints with vendor, code and name, paints already owned, and unsure ones with
where they are in the photo and their possible matches. The user answers once, for example "yes, and the
third is 72.021". The agent saves the confirmed paints and says what was added. If nothing is readable, it
says so and asks for a closer photo or the codes.

When several colours are requested, the user first sees the shopping list, needed paints before optional
ones, then an overview image of all colours, then the items above for each colour.

**States**:

| State | What is shown |
| :---- | :---- |
| Empty | No paints yet, and how to add them |
| Loading | None needed: the answer arrives within the time in SC-002 |
| Success | The five items above |
| Out of reach | The same items, starting with the paint to buy, if any, and how the closest mix differs |
| Error | What is wrong, where, and an example of a correct request |

**Agent interface**:

| User action | Agent access | Input | Result |
| :---- | :---- | :---- | :---- |
| Find a recipe for a colour | Tool `recipe_find`: "Find how to mix a target colour using only paints the user owns" | One or more targets, each a colour or a known paint whose colour to match; optional name for each | Verdict, advice, recipes, any paint worth buying, notes and comparison image; for several targets also one shopping list and an overview image |
| Look up a known paint | Tool `paint_search`: "Find paints in the catalogue by vendor, name or article code" | Search text | Matching paints and whether each is owned |
| Add paints, or mark them owned | Tool `shelf_add`: "Put one or more paints on the user's shelf" | For each paint, vendor with code or name; other details only if it is not in the catalogue | For each paint, the saved paint or the matches to choose from |
| Add paints from photos | Skill `add-paints` in the Claude plugin, using `paint_search` and `shelf_add` | Photos of paint pots, then one confirmation | What was read, what is unsure, then the outcome for each paint |
| Mark a paint used up, set its measured colour, or correct its details | Tool `shelf_update`: "Change a paint's details, measured colour or whether the user owns it" | The paint and what to change | The paint before and after |
| Check which paints are used | Tool `shelf_list`: "List the paints the user owns and whether each can be mixed" | None | Owned paints with vendor, code, name, product type, chart colour, measured colour if set, and which one recipes use |

There is no desktop interface in this feature. When one is added, it must give the same answers.

## Requirements *(mandatory)*

### Functional Requirements

**Colours and paints**

- **FR-001**: A paint MUST be identified by its vendor and article code. Its name MUST also be usable to
  find it. A paint MUST NOT be identified by its colour.
- **FR-002**: A colour MUST be a value independent of how it is written. Hex, RGB and CIELAB MUST be
  accepted wherever a colour is given, and more forms MAY be added.
- **FR-003**: Stored colours MUST keep the value and form in which they were given. Conversions for
  comparing or displaying MUST NOT change the stored value.
- **FR-004**: The same colour given in different forms MUST lead to the same recipe.

**Asking**

- **FR-005**: The user MUST be able to request a recipe through an agent by giving one or more targets.
  Each target is a colour, or a known paint whose colour is to be matched, owned or not.
- **FR-006**: The request MUST NOT require any input other than the targets. Each target MAY have a name.
- **FR-007**: One request MUST accept one or several targets. An invalid target MUST be reported without
  preventing answers for the others.

**The shelf**

- **FR-008**: The system MUST include a local catalogue of known vendor paints with vendor, article code,
  name, product type and colour. It MUST cover every product type, including metallics, washes, primers
  and varnishes. A colour MAY be missing where the source has none.
- **FR-009**: The user MUST be able to search the catalogue by vendor, name or article code.
- **FR-010**: The user MUST be able to add a paint to the shelf, mark it as no longer owned, and correct
  its details, all through an agent.
- **FR-011**: Adding a catalogue paint MUST need only its vendor and its code or name. Adding any other
  paint MUST require vendor, code, name and product type, and a colour if it can be mixed.
- **FR-012**: When a request matches more than one paint, the system MUST change nothing for that
  request item and return the matches.
- **FR-013**: The user MUST be able to add several paints in one request, with the outcome reported for
  each paint.
- **FR-014**: Edits MUST NOT lose changes made elsewhere, and a failed save MUST leave the previous data
  intact.
- **FR-015**: A paint's chart colour (what the vendor states) and measured colour (what the user's own
  dry swatch shows) MUST be stored separately. Setting, changing or removing the measured colour MUST
  NOT alter the chart colour, and updating the catalogue MUST NOT alter measured colours.
- **FR-016**: The user MUST be able to set or remove a paint's measured colour by giving a colour value.
- **FR-017**: The user MUST be able to list owned paints and see which can be mixed, both the chart and
  the measured colour of each, and which of the two recipes use.
- **FR-018**: Changes to the shelf data MUST be reflected in the next request without a restart.
- **FR-040**: A Claude plugin MUST connect the agent to the tool and guide it through adding paints from
  photos. Every paint read from a photo MUST be checked against the catalogue, and nothing MUST be saved
  before the user confirms.

**Finding recipes**

- **FR-019**: Recipes MUST use only owned paints of the matte or satin product type.
- **FR-020**: Recipes MUST use 1 to 3 different paints and whole drops, with at most 6 drops in total,
  reduced to lowest terms.
- **FR-021**: For each number of paints, the system MUST consider every allowed recipe or otherwise
  guarantee that the closest one is found.
- **FR-022**: A 3-paint recipe MUST be offered only when it is closer than the best simpler recipe by
  at least the named margin required by the constitution.
- **FR-023**: The closest recipe MUST be recommended, except that a recipe with fewer paints MUST be
  recommended when the closer one does not beat it by that same margin and both have the same verdict
  (FR-033).
- **FR-024**: The system MUST use a paint's measured colour when it has one, otherwise its chart
  colour.
- **FR-025**: The same shelf and target MUST always give the same result.

**Advising on a purchase**

- **FR-026**: Each result for a mixable target MUST give exactly one piece of advice:
  - **Mix it**: the recommended recipe is a close match. No purchase is suggested.
  - **Usable mix**: it is a near match. A catalogue paint MUST be named as an option if it is closer by
    at least the margin in FR-022.
  - **Stop and buy**: it is out of reach, and a catalogue paint is at least a near match and closer by at
    least that margin. That paint MUST be named.
  - **Not reachable**: it is out of reach and no catalogue paint qualifies.
- **FR-027**: A suggested paint MUST be the closest unowned matte or satin catalogue paint, shown with
  vendor, code, name and error, and labelled as not owned. Discontinued paints MUST NOT be suggested. When
  the shopping list uses a stand-in (FR-030), the target's own result MUST name the stand-in as the
  suggested paint and mention the closest one.
- **FR-028**: When the target is a known paint that cannot be mixed, the result MUST say so and advise
  using it if owned or buying it if not, instead of offering a recipe. If it is not owned and
  discontinued, the result MUST say that instead of advising to buy it.
- **FR-029**: A request with several targets MUST return one shopping list, with two groups: needed paints
  (advice "stop and buy", or a target paint that cannot be mixed, is not owned and is not
  discontinued) and optional paints
  (named under "usable mix"). Each paint MUST appear once, with all targets it is for.
- **FR-030**: The list MUST use as few needed paints as possible. A paint MAY stand in for a target's
  closest paint only if its error is within the margin in FR-022 of the closest one.
- **FR-031**: An optional paint MUST NOT be listed for a target that a needed paint already covers.

**Answering**

- **FR-032**: Each recipe MUST show paint vendors, names, codes, drops, predicted colour and error (delta E00).
- **FR-033**: Each result for a mixable target MUST carry one verdict based on the recommended recipe: close match (error
  up to 2), near match (above 2 and up to 5) or out of reach (above 5, or no recipe possible).
- **FR-034**: A near or out-of-reach result MUST describe in words how the mix differs from the
  target in lightness, colourfulness or hue.
- **FR-035**: The result MUST include an image comparing the target with every offered recipe and any
  suggested paint on the same shaded shape, labelled, with a greyscale copy. A target without a colour
  value has no image, and the text says why.
- **FR-036**: A request with several targets MUST also return one overview image showing each named target
  next to its recommended recipe and any suggested paint, with a greyscale copy.
- **FR-037**: The result MUST say, for each paint, whether its chart or measured colour was used, and
  MUST name owned mixable paints left out because they have no colour value.
- **FR-038**: The result MUST remind the user to check a dry swatch before painting the model.
- **FR-039**: Errors MUST state the cause and how to correct the request or data.

### Key Entities

- **Paint**: a known vendor product, such as Vallejo 72.021 Magic Blue. Identified by vendor and article
  code; has a name, product type, chart colour and optional measured colour.
- **Colour**: a colour value that can be written as hex, RGB, CIELAB or another form.
- **Catalogue**: all paints known to the tool.
- **Shelf**: the catalogue paints the user owns. Only these can be used in recipes.
- **Target**: the colour the user wants to reach, given directly or through a known paint.
- **Shopping list**: the needed and optional paints for all targets in a request, each with the targets
  it is for.
- **Recipe**: one to three paints with whole drops, a predicted colour and an error from the target.
- **Recipe result**: the verdict, advice, recommended recipe, suggested paint, alternatives, comparison image and notes for one
  target.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: The user gets a usable recipe from a single request, with no follow-up questions, for
  every valid target colour when the shelf has at least one mixable paint.
- **SC-002**: With 100 owned mixable paints, the full answer including the image arrives within
  2 seconds.
- **SC-003**: Across a test set of at least 50 colours, 100% of recipes use only owned, mixable paints
  and follow the drop rules.
- **SC-004**: For every colour in that set, an independent exhaustive check finds no allowed recipe
  closer than the closest one the tool found with the same number of paints.
- **SC-005**: For every owned mixable paint, asking for its exact colour recommends that paint alone, or
  another owned paint with the same colour.
- **SC-006**: Every recommended recipe can be mixed from the text answer alone: it names each paint with
  vendor and code, and its number of drops.
- **SC-007**: The user can add a catalogue paint with a single request, and it is available in the very
  next recipe.
- **SC-008**: Across the test set in SC-003, giving the same colour as hex, RGB and CIELAB produces the
  same recipe every time.
- **SC-009**: Across the test set in SC-003, a purchase is never suggested for a close match, and every
  suggested paint is closer to the target than every offered mix.
- **SC-010**: A request with 5 targets on a shelf of 100 mixable paints is fully answered within
  5 seconds.
- **SC-011**: The user can plan all colours of a miniature and know which paints to buy from a single request.

## Assumptions

- There is one user, working on their own computer with an agent connected to the tool.
- The tool runs on Windows, Linux (including WSL) and macOS from the start. It is mainly used on Windows
  and WSL, where both should be able to share one shelf.
- This feature is available through an agent first; a desktop interface comes later.
- The verdict limits of 2 and 5 are starting values, to be adjusted when real mixes are available.
- The margin for a third paint is set in the feature plan, as the constitution requires.
- All drops are treated as the same size, and paints are mixed undiluted.
- Chart colours are only a starting point. They will be corrected over time with measured colours from
  real swatches, so the first catalogue does not need to be exact.
- A later feature will work out measured colours from swatch photos. The user already has many swatches. This one only stores and uses them.
- The agent may turn a description such as "dark teal" into a hex code before asking. The tool itself
  does not interpret descriptions.
- The first catalogue covers the full Vallejo miniature paint offer, across all product types.
  The user currently paints with Vallejo Game Color, so that range comes first. Other vendors can be
  added later without changing how paints are identified.
- During planning, the agent estimates target colours from the user's pictures. Lighting and camera
  affect these estimates, and this feature does not correct for that.
- Colour data for that catalogue has to be sourced. Where it comes from, and whether it may be
  reused, is settled in the feature plan.
- Purchase advice considers one new paint used on its own. It does not know how large an area
  will be painted.
- The tool only lists paints. Prices, stock, delivery and ordering are handled by the user.

**Out of scope**: mixes that combine a new paint with owned ones, purchase advice based on how often a
colour is used, checking a planned purchase for duplicates, gaps across the whole shelf, working out
measured colours from swatch photos, correcting the mixing prediction from test
mixes, picking colours from a photo within the tool, previews on the user's own model, highlight and
shadow schemes, and projects, which are a large feature of their own.
