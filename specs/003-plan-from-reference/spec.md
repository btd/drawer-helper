# Feature Specification: Plan Paints from a Reference Picture

**Feature Branch**: `003-plan-from-reference`

**Created**: 2026-12-29

**Status**: Draft

**Input**: User description: "plan paints for a miniature from a reference picture"

## Clarifications

### Session 2026-12-29

- Q: Should the steps of one area share paints where possible? → A: Yes, when the colour stays almost as close. An
  area too small for a noticeable difference gets one colour. An area with clear texture on the printed model always
  gets a highlight, whatever its size. For flat areas the user has not decided: highlights there often look awkward.
- Q: In what order does the user paint? → A: The darkest tone over the whole area first, then the base, then the
  lighter tone on edges or by dry brushing.
- Q: How closely should the plan follow the picture? → A: Loosely. It is usually a render, which looks very different
  from paint in natural light, and the user does not always follow it.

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
3. **Given** a render colour too vivid for the user's paints, **When** the plan is made, **Then** it uses a less vivid
   colour of the same hue that the shelf can mix, and any paint that comes closer to the picture is only optional.
4. **Given** an area that shows real metal, **When** it is planned, **Then** the agent proposes a metallic paint
   for it, an owned one if there is one, and no mixing recipe is made for that area.
5. **Given** a step that a paint already used in the same area can mix almost as closely, **When** the plan is made,
   **Then** the recipe with the shared paint is recommended.
6. **Given** a small area without texture, **When** it is planned, **Then** it gets only a base colour.
7. **Given** a small area with clear texture, **When** it is planned, **Then** it gets a base and a highlight.
8. **Given** a large flat area, **When** it is planned, **Then** its base is the plan, and its shadow and highlight are
   marked as optional.
9. **Given** any plan, **When** it is shown, **Then** nothing on the shelf has changed.

---

### User Story 2 - Correct the plan (Priority: P2)

The user looks at the picture with the outlined areas and says what is wrong or different: "the belt is missing",
"the cloak and the hood are separate", "make the cloak the colour of 72.024", "the armour is flat",
"leave out the stand". "Base" always means the base colour in this document, never the stand of the miniature.

**Why this priority**: the agent can misread a picture, and the user does not always want what it shows.

**Independent Test**: make a plan, change one area and add another. Only those areas change in the new plan,
together with the shopping list.

**Acceptance Scenarios**:

1. **Given** a plan, **When** the user adds, removes, splits or moves an area, **Then** a new plan is shown and
   the unaffected areas keep their colours and offered recipes.
2. **Given** a plan, **When** the user gives a colour or a known paint for an area, **Then** that is used
   instead of the measured colours, and the plan shows that it was given.
3. **Given** a plan, **When** the user says that an area is textured or flat, or which steps they want, **Then** the
   steps of that area follow, and the user's choice of steps wins over every default.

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

- **Coloured or dramatic light in the picture**: the colours are measured as they appear, and the user is told that
  light is part of them. If the user wants another colour, they say so.
- **The shelf has nothing near the hue of an area**: the plan says so and names a paint to buy as needed, at least for a
  less vivid version of the colour. If no known paint comes near that either, it says so.
- **Two steps of an area come out almost alike in the user's paints**: the user is told.
- **Outline drawings, black lines, small reflections, or an outline that spills over an edge**: small parts that
  differ from the rest of an area have little effect on its colours.
- **An area with a pattern or several colours**: the user is told, and the agent proposes to split it.
- **A textured area looks even in the picture**: its highlight cannot be measured, so a lighter version of the base is
  used and marked as worked out, not measured.
- **The miniature's texture differs from the picture**: the user says so, and the steps change.
- **"Base" could mean the stand or the base colour**: the agent asks if the context does not settle it.
- **Only part of the miniature is planned**: the agent gives the areas their approximate share of the whole miniature, so
  that a belt planned alone still counts as small.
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
when it cannot tell which miniature is meant or whether metal is real. It judges from the picture
which areas are textured, says what it assumed, and the user corrects it if their model differs.

**What the user sees, in order**:

1. The area picture: the reference with every area outlined and named, next to its black-and-white copy.
2. The plan picture: per area, its steps from shadow to highlight, as the recipes would look, with the
   colour in the picture beside it, on the same shaded sphere. Areas are shown in their approximate share of the miniature, never as equal squares,
   with a black-and-white copy.
3. The shopping list, or that nothing needs to be bought.
4. Per area, in painting order (shadow, base, highlight): the recipe in whole drops, or the advice to buy a paint. Optional
   steps are marked, and each area says whether it was planned as textured, flat or small.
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
| Plan a miniature | Tool `reference_plan`: "Measure areas of a reference picture and find recipes for them. Saves nothing" | Picture file; for each area its name and either its position, a colour or a paint, and optionally its surface, steps and share | Steps, recipes, shopping list, notes, both pictures |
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
  too close to tell apart MUST be merged, except as FR-023 says. The limit is a named value set in the plan.
- **FR-005**: An area with clearly different hues MUST be reported, so that it can be split.
- **FR-006**: The picture MUST be treated as a starting point, not as a target to match exactly. Its light MUST NOT be
  corrected, and the result MUST say that light is part of the measured colours.
- **FR-007**: A problem with one area MUST NOT prevent results for the others.

**Choosing the steps**

- **FR-021**: An area MAY be marked as textured or flat. This describes the user's miniature, not the picture.
- **FR-022**: Unless the user chooses the steps, they MUST follow this table. "Small" is a named share, set in
  the plan: of all planned areas together, or of the whole miniature if the agent gives the share.

  | Surface | Small area | Other area |
  | :---- | :---- | :---- |
  | Textured | Base and highlight | Shadow, base and highlight |
  | Flat | Base | Base; shadow and highlight are optional |
  | Not given | Base | Shadow, base and highlight |

- **FR-023**: A step without a measured or given colour MUST be worked out from the base, darker or lighter by a named
  amount set in the plan, and marked as such, when the area is textured (highlight only), when the user chose the step,
  or when the base was given instead of measured. Otherwise it is left out. It is also left out when it cannot be told
  apart from the base, such as a highlight on white.
- **FR-026**: Steps MUST be listed in the order the user paints them: shadow over the whole area, then base, then
  highlight. Steps that an area does not have are skipped.
- **FR-024**: Paints needed only for optional steps MUST be listed as optional in the shopping list.
- **FR-025**: The agent MUST say which areas it assumed to be textured or flat.

**Recipes and buying**

- **FR-008**: Each step MUST get a recipe and advice under the same rules as a single recipe request, including
  owned paints only, whole drops, measured colours of paints and verdict, except as FR-011, FR-027 and FR-028 say.
- **FR-009**: The plan MUST have one shopping list for all areas under the existing shopping list rules. Each paint
  MUST name the areas and steps it is for.
- **FR-010**: An area MUST accept given colours or a known paint instead of measured colours, with or without a
  position. A given colour or a mixable paint is the base. A paint that cannot be mixed, such as a metallic, is the
  only step of its area: it MUST be used as it is if owned, or put on the shopping list if not.
- **FR-027**: When the shelf has no near match for a measured or worked-out colour, the tool MUST aim for a less vivid colour
  with the same hue and lightness that it can mix. The result MUST show the original colour, the colour aimed
  for and the predicted colour, with the error to both.
- **FR-028**: For measured and worked-out colours, a paint that only brings a step closer to the original colour MUST be
  optional in the shopping list. A paint MUST be needed only when no less vivid colour is within reach either; it is then
  chosen for the most vivid version that a known paint comes near. Given colours and paints follow the existing rules.
- **FR-029**: Neighbouring steps of an area whose predicted colours are too close to tell apart MUST be named.
- **FR-011**: Within one area, a recipe that shares paints with the area's other steps MUST be recommended when its
  error is within a named margin of the closest recipe and its verdict is the same. The margin is set in the plan. The
  closest recipe MUST stay visible as an alternative. A step without a usable mix is not adapted.
- **FR-012**: The result MUST say how many different owned paints the plan uses and list them, so that the user can take
  them off the shelf. This includes special paints used as they are. Paints only for optional steps are listed apart.

**Showing the plan**

- **FR-013**: The result MUST include the area picture and the plan picture described in UX Design.
- **FR-014**: An area's share of the miniature MUST be worked out from its position as a part of all planned
  areas, unless a share is given.
- **FR-015**: Areas whose predicted base colours have nearly the same lightness MUST be named together. The limit is a named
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
- **Area**: a named part of the miniature, with a position in the picture, a given colour or a given paint, its
  approximate share of the miniature, and whether it is textured or flat.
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
- **SC-006**: Changing one area, without changing which others count as small, leaves the measured colours and offered recipes of all others unchanged, in all tests.
- **SC-007**: On the first miniature the user plans with an agent, the user recognises every area in the area picture and
  can start painting from the plan without asking what a step means.
- **SC-008**: Every textured area that can be lighter has a highlight, and every small area without texture has only a base, in all tests
  where the user did not choose the steps.
- **SC-009**: For test colours too vivid for the shelf, the planned colours differ from the picture in CIELAB hue angle by at
  most 15 degrees whenever a less vivid colour is within reach.

## Assumptions

- The highlight goes on edges or is dry brushed. The user decides which; the plan gives only its colour.
- The picture is usually a render. It shows colours and light that paint in natural light cannot reach.
- A default for flat areas is not settled. Shadow and highlight stay optional there until the user has tried more.
- Three steps per area are enough for a first version. Further steps, such as edge highlights, can come later.
- The plan is not saved, because projects are a separate feature. It stays in the conversation, and the same request
  gives it again.
- The agent can see the picture and give the tool a file it can open.
- Purchase advice does not consider how much paint an area needs.
- This feature builds on the recipes and shelf of feature 001 and the photo handling of feature 002.

**Out of scope**: saving plans and projects, trying colours on a photo of the user's own miniature, alternative
colour schemes and ready-made shadow and highlight sets, choosing washes or glazes, painting techniques, finding areas
without an agent, printing, and a desktop interface.
