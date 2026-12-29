# Feature Specification: Plan Paints from a Reference Picture

**Feature Branch**: `003-plan-from-reference`

**Created**: 2026-12-29

**Status**: Draft

**Input**: User description: "plan paints for a miniature from a reference picture"

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Get a paint plan from one picture (Priority: P1)

Before painting, the user sends a picture of the look they want and says "I want to paint this". The agent finds
the areas, such as cloak, armour and skin. The tool measures the shadow, base and highlight colours of each area
in the picture and finds a recipe from the user's shelf for each of them. The user gets one plan and one list of
paints to buy.

**Why this priority**: the user already plans this way with an agent, but the agent guesses the colours by
eye and recalls the user's paints from memory.

**Independent Test**: send a picture with three clearly different areas. The plan has up to three steps per area,
each with a recipe from owned paints or purchase advice, and one shopping list.

**Acceptance Scenarios**:

1. **Given** a picture and a filled shelf, **When** the user asks to plan it, **Then** each area is shown with
   its name, its measured colours from dark to light, and a recipe or advice for each.
2. **Given** an area of one even colour, **When** it is planned, **Then** it gets one step instead of three
   almost equal ones.
3. **Given** a colour that the shelf cannot reach, **When** the plan is made, **Then** the paint to buy
   appears once in the shopping list, with every area and step it is for.
4. **Given** an area that shows real metal, **When** it is planned, **Then** the agent proposes a metallic paint
   for it, an owned one if there is one, and no mixing recipe is made for that area.
5. **Given** any plan, **When** it is shown, **Then** nothing on the shelf has changed.

---

### User Story 2 - Correct the plan (Priority: P2)

The user looks at the picture with the outlined areas and says what is wrong or different: "the belt is missing",
"the cloak and the hood are separate", "make the cloak the colour of 72.024", "leave out the base".

**Why this priority**: the agent can misread a picture, and the user's miniature often differs from it.

**Independent Test**: make a plan, change one area and add another. Only those areas change in the new plan,
together with the shopping list.

**Acceptance Scenarios**:

1. **Given** a plan, **When** the user adds, removes, splits or moves an area, **Then** a new plan is shown and
   the unaffected areas keep their colours and offered recipes.
2. **Given** a plan, **When** the user gives a colour or a known paint for an area, **Then** that is used
   instead of the measured colours, and the plan shows that it was given.

---

### User Story 3 - Check the contrast without imagining it (Priority: P3)

The user sees the reference and the planned colours in black and white, and is told which areas
are hard to tell apart.

**Why this priority**: weak contrast is hard to notice in colour and costly to fix after painting.

**Independent Test**: plan a picture with two areas of different hue and equal lightness. The black-and-white
picture shows them alike and the text names them.

**Acceptance Scenarios**:

1. **Given** a plan, **When** it is shown, **Then** it includes a black-and-white copy of the reference and of
   the planned colours.
2. **Given** two areas whose predicted base colours have nearly the same lightness, **When** the plan is shown,
   **Then** both are named as hard to tell apart.

### Edge Cases

- **Coloured or dramatic light in the picture**: the colours are measured as they appear, because the plan aims
  for the look of the picture. The user is told that light is part of the measured colours.
- **Outline drawings, black lines, small reflections, or an outline that spills over an edge**: small parts that
  differ from the rest of an area have little effect on its colours.
- **An area with a pattern or several colours**: the user is told, and the agent proposes to split it.
- **An area too small to measure**: it is left out with the reason, and the others are still planned.
- **Several miniatures in the picture**: the agent asks which one to plan.
- **Several pictures of one miniature**: each area is measured in one picture. The agent makes one plan per
  picture, or uses the clearest picture.
- **It is unclear whether metal is real or painted with ordinary colours**: the agent asks once, together with its
  other questions.
- **Empty shelf or no mixable paints**: the plan still shows the measured colours and what to buy.
- **File missing, damaged or in an unsupported format**: the error names the file and the accepted formats.

## UX Design

**Situation and goal**: the user is about to start a miniature and has a picture they like. They want to know what
to put on the palette for each area and what to order, without imagining how colours will look.

**Shortest path**: one picture and "I want to paint this". The agent names the areas itself and asks only
when it cannot tell which miniature is meant or whether metal is real.

**What the user sees, in order**:

1. The area picture: the reference with every area outlined and named, next to its black-and-white copy.
2. The plan picture: per area, its steps from shadow to highlight, as measured and as the recipes would look, on
   the same shaded sphere. Areas are shown in their approximate share of the miniature, never as equal squares,
   with a black-and-white copy.
3. The shopping list, or that nothing needs to be bought.
4. Per area, in the order base, shadow, highlight: the recipe in whole drops, or the advice to buy a paint.
5. Notes, at most one line each: areas that are hard to tell apart, areas left out, light in the picture.
6. The reminder to check a dry swatch before painting the model.

The user corrects the plan in words. They never enter coordinates or colour values, although they can give a colour.

**States**:

| State | What is shown |
| :---- | :---- |
| Empty | No owned paints: measured colours, what to buy, and how to add paints |
| Loading | None needed: the result arrives within the time in SC-003 |
| Success | The six items above |
| Partial | Planned areas as usual; the others with the reason and a fix |
| Error | What is wrong, where, and an example of a correct request |

**Agent interface**: names are proposals for the plan.

| User action | Agent access | Input | Result |
| :---- | :---- | :---- | :---- |
| Plan a miniature | Tool `reference_plan`: "Measure areas of a reference picture and find recipes for them. Saves nothing" | Picture file; for each area its name and either its position, a colour or a paint | Steps, recipes, shopping list, notes, both pictures |
| Correct the plan | The same tool | The complete corrected input | The new plan |
| Find a metallic or other special paint | Existing tools `shelf_list` and `paint_search` | Name or code | Matching paints, owned or not |
| Do all this from a picture | Skill `plan-miniature` in the Claude plugin | A picture | The steps above |

The agent recognises what is in the picture. The tool measures the colours, because an agent's own estimate
of a colour is not reliable. There is no desktop interface in this feature.

## Requirements *(mandatory)*

### Functional Requirements

**Measuring the picture**

- **FR-001**: The user MUST be able to plan several named areas from one picture file through an agent.
- **FR-002**: Colours of measured areas MUST come from the picture itself. The tool MUST NOT use a colour estimated
  by the agent.
- **FR-003**: An area's position MUST be one or more simple shapes that need not follow its edges exactly. Parts
  covering at most 5% of an area MUST change each of its colours by less than delta E00 2.
- **FR-004**: Each measured area MUST get up to three steps, shadow, base and highlight, ordered by lightness. Steps
  too close to tell apart MUST be merged. The limit is a named value set in the plan.
- **FR-005**: An area with clearly different hues MUST be reported, so that it can be split.
- **FR-006**: Colours MUST be used as they appear in the picture, without correcting its light, and the result MUST
  say so.
- **FR-007**: A problem with one area MUST NOT prevent results for the others.

**Recipes and buying**

- **FR-008**: Each step MUST get a recipe and advice under the same rules as a single recipe request, including
  owned paints only, whole drops, measured colours of paints, verdict and purchase advice.
- **FR-009**: The plan MUST have one shopping list for all areas under the existing shopping list rules. Each paint
  MUST name the areas and steps it is for.
- **FR-010**: An area MUST accept a colour or a known paint instead of a position. A given colour is one step. A paint
  that cannot be mixed, such as a metallic, MUST be used as it is if owned, or put on the shopping list if not.
- **FR-011**: How the recipes of one area relate to each other: [NEEDS CLARIFICATION: should shadow, base and
  highlight of an area share paints where possible, or should each step get its closest recipe on its own?]
- **FR-012**: The result MUST say how many different owned paints the recommended recipes use, and list them, so
  that the user can take them off the shelf.

**Showing the plan**

- **FR-013**: The result MUST include the area picture and the plan picture described in UX Design.
- **FR-014**: An area's share of the miniature MUST be worked out from its position, unless a share is given.
- **FR-015**: Areas whose predicted base colours have nearly the same lightness MUST be named. The limit is a named
  value set in the plan.
- **FR-016**: Measured colours, given colours and predicted recipe colours MUST be told apart in text and pictures.

**Safety and guidance**

- **FR-017**: Planning MUST NOT change any saved data. The picture MUST NOT be copied, changed or sent anywhere by
  the tool.
- **FR-018**: The same picture, areas and shelf MUST always give the same plan.
- **FR-019**: The Claude plugin MUST guide the agent from the picture to the finished plan, including metal, areas
  to split and corrections.
- **FR-020**: Errors MUST state the cause and how to correct the request.

### Key Entities

- **Reference picture**: the picture whose look the user wants. It need not show the user's own miniature.
- **Area**: a named part of the miniature, with a position in the picture, a given colour or a given paint, and its
  approximate share of the miniature.
- **Step**: one colour of an area: shadow, base or highlight, with its recipe and advice.
- **Paint plan**: all areas with their steps, the shopping list and the notes. It is not saved.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: For a picture with one miniature and no metal, the user gets a full plan from one message, without
  follow-up questions.
- **SC-002**: For computer-made pictures with known shadow, base and highlight colours, every measured step is within
  delta E00 2 of the true one, also when 5% of the area has another colour.
- **SC-003**: A plan with 6 areas of 3 steps on a shelf of 100 mixable paints, including both pictures, arrives
  within 10 seconds.
- **SC-004**: Every recipe in a plan follows the owned-paint and drop rules, in all tests.
- **SC-005**: Every paint to buy appears exactly once in the shopping list, in all tests.
- **SC-006**: Changing one area leaves the measured colours and offered recipes of all others unchanged, in all tests.
- **SC-007**: In a walk-through with a real reference picture, the user recognises every area in the area picture and
  can start painting from the plan without asking what a step means.

## Assumptions

- The picture is a target look, not a measurement. Screens, cameras and light change colours, and artwork can show
  colours that paint cannot reach.
- Three steps per area are enough for a first version. Further steps, such as edge highlights, can come later.
- The plan is not saved, because projects are a separate feature. It stays in the conversation, and the same request
  gives it again.
- The agent can see the picture and give the tool a file it can open.
- Purchase advice does not consider how much paint an area needs.
- This feature builds on the recipes and shelf of feature 001 and the photo handling of feature 002.

**Out of scope**: saving plans and projects, trying colours on a photo of the user's own miniature, alternative
colour schemes and ready-made shadow and highlight sets, choosing washes or glazes, painting techniques, finding areas
without an agent, printing, and a desktop interface.
