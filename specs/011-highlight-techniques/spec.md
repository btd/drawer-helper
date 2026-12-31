# Feature Specification: Highlight Techniques

**Created**: 2026-12-31

**Status**: Draft

**Input**: "I would like we research if we can add techniques that are usually used by painters: edge highlight, normal highlight, glazing, dry brushing." "In a lot of
situations it does not make sense: highlight on small surfaces does not bring too much, or if it is a flat surface nobody will dry brush it." "Highlight and dry brush
can be complementary, or some edges could be highlighted and other surfaces dry brushed."

## What changes

Today an area has one highlight, and the plan leaves open how to put it on. The painted picture always shows the same smooth shading. This feature adds three ways to
highlight, which can be combined:

| Highlight | What the painter does | Where it shows |
|---|---|---|
| **Layers** | Paints lighter colours one over another, each on a smaller place | Where the light falls |
| **Dry brush** | Brushes with almost no paint on the brush | On the raised parts, grainy |
| **Edges** | Draws a thin line | Only on edges |

An experiment on 2026-12-31 with the owner's own miniature showed: in pictures of a 3D model, whose shape is known, all three can be told apart. In a plain render, where
only light and dark are known, layers look good, edges show only on the side of the light, and the dry brush is weak. The owner chose this form from a sketch.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Choose highlights by looking (Priority: P1)

The user paints an area and finds it hard to imagine how it would look dry brushed. Below the colour they see small pictures of this same area, one for each highlight.
They switch on one, several or none. The large picture shows the result at once, together with all other areas.

**Why this priority**: This is the request. Everything else supports it.

**Independent Test**: Open an area of a picture of a 3D model, switch each highlight on and off alone and together, and compare the large picture.

**Acceptance Scenarios**:

1. **Given** an area with a colour, **When** its page opens, **Then** each offered highlight is a small picture of this area with this colour, painted with that highlight alone, and those in use are marked.
2. **Given** dry brush is on, **When** the user switches on edges, **Then** both are on, and the large picture shows light edges over the dry brushed parts.
3. **Given** one highlight is on, **When** the user switches it off, **Then** the area gets one colour, and the page says so.
4. **Given** the user changes the colour or the outline, **When** the change is made, **Then** the small pictures follow.
5. **Given** a changed area, **When** the user saves and then takes the change back, **Then** the highlights are as before.

---

### User Story 2 - A recipe step for each highlight (Priority: P1)

The user sits at the desk and mixes. The area lists its steps in painting order: shadow, base, then each highlight that is on. Each says in a few words how to put the
paint on, and has its own colour and recipe.

**Why this priority**: Without it the picture shows something that the recipe does not explain.

**Independent Test**: Save an area with all three highlights and compare its steps with the rules below.

**Acceptance Scenarios**:

1. **Given** dry brush and edges are on, **When** the area is saved, **Then** its steps are shadow, base, highlight with dry brush, highlight on edges, in this order.
2. **Given** several highlights, **When** their colours are planned, **Then** each later one is lighter than the one before, and edges have the lightest.
3. **Given** a step, **When** the user presses its colour, **Then** they can change it as today, and the other steps stay.
4. **Given** a base that hardly gets lighter, such as white, **When** a highlight is on, **Then** the area says that this highlight will not show, instead of giving a recipe for the same colour.

---

### User Story 3 - Only what suits the area (Priority: P2)

The user does not want to think about it for every area. What suits is already on, and what makes no sense is not in the way. They can still get it.

**Why this priority**: It saves work and keeps the page calm, but the choice works without it.

**Independent Test**: Outline a small area, a textured one, a smooth round one and a flat one with hard edges in a picture of a 3D model, and compare with the table in FR-012.

**Acceptance Scenarios**:

1. **Given** a new small area, **When** it is outlined, **Then** it gets one colour, the page says that one colour is enough, and "Show highlights" offers them.
2. **Given** a new textured area, **When** it is outlined, **Then** dry brush is on and edges are not offered.
3. **Given** a flat area, **When** its highlights are shown, **Then** dry brush is not offered, and "Show the others" adds it.
4. **Given** the user chose highlights, **When** the outline changes, **Then** their choice stays.
5. **Given** a plain render, **When** an area is outlined, **Then** all three are offered, because the surface is not known.

---

### User Story 4 - The same through the agent (Priority: P2)

The user says "dry brush the smoke and only edges on the armour". The agent changes both areas and shows the painted picture. When the user is unsure, the agent shows the
small pictures and lets them choose.

**Why this priority**: The app and the agent have to be able to do the same.

**Independent Test**: Do stories 1 to 3 through the agent only, then open the project in the app.

**Acceptance Scenarios**:

1. **Given** a saved project, **When** the agent sets the highlights of an area, **Then** the app shows the same highlights, steps and picture.
2. **Given** an unsure user, **When** the agent asks for the choices of an area, **Then** it gets one image with a small picture for each highlight, with its name and which are suggested.
3. **Given** a plain render, **When** the agent plans from it, **Then** it can say what the surface is like, because it sees the picture, and the suggestion follows.

### Edge Cases

- **Nothing outlined yet, or no colour yet**: no small pictures; the page says what is needed first.
- **Small pictures are not ready**: their places are there with the names, and switching works already.
- **A small area that is textured**: dry brush is on, because texture always gets a highlight.
- **The area is part flat, part textured**: the suggestion follows what outweighs, and the user can add another highlight. For different highlights in different places, the user makes two areas.
- **Many details with hard edges, such as the fighter**: the shape does not tell whether a dry brush suits, because smooth armour with details looks the same. Edges are suggested, all three are offered.
- **The shape saved with a picture is damaged or missing**: the picture counts as a plain render. The project opens.
- **Two highlights come out almost alike in the user's paints**: the user is told, as today for neighbouring steps.
- **A special paint, such as a metallic, is the base**: it starts without highlights, because it shines by itself. "Show highlights" offers them. Where no lighter colour can be worked out, the step says so and the user can choose a paint.
- **A project from before this feature**: its recipes stay. Its highlight counts as layers until the user changes it.
- **An area with a shadow but no highlight, planned earlier or by the agent**: it stays so until the highlights are changed.
- **A coloured picture instead of a grey render**: highlights are worked out from its light and dark, as for a plain render.

## User Experience *(mandatory)*

**Situation**: the user plans at the computer or is about to paint. They recognise a good result when they see it, and do not want to read about techniques.

**The page of an area**, from top to bottom: name and "Save", colour, **"Highlight"** with one line of explanation and the small pictures, name field, "Remove area". The
choices "Surface" and "Colours" are gone.

- A small picture shows the most telling part of the area, not all of it. Under it stands the name, and "Suggested" where it applies. A tick shows whether it is on. It
  looks different from a choice of one, because several can be on.
- The line says "You can combine them." or why there is only one colour.
- At most one button follows: "Show the others", or "Show highlights" for a small area.

**The project page**: each step has its large colour, a title such as "Highlight · dry brush", one short line on how to put it on, and its recipe.

| State | What is shown |
|---|---|
| Nothing outlined | "Brush over the part you want to paint." No small pictures |
| Working out | Empty places with names |
| All off | "This area gets one colour." |
| Highlight does not show | A line at that small picture and at the step |
| Shape unknown | Nothing special in the way. In the help text of the group: the picture is guessed from light and dark |

**Both ways to each outcome**:

| Outcome | In the app | Through the agent |
|---|---|---|
| See how each highlight would look on an area | Small pictures on the page of the area | Image of the choices, for a plan and for a saved project |
| Choose, combine or remove highlights | Switch them, save | Give the list of steps of the area when planning, saving or changing. Only the base is one colour |
| Know what is suggested and why | "Suggested", and the line for small areas | Suggested highlights and the reason in the result |
| Say what the surface is like | Not needed: switch the highlights | As today, as help for the suggestion |
| Change the colour of one highlight | Press the colour of the step | Give the colour of that step |
| See everything painted together | Large picture, overview | Picture of the project |
| Take a change back | "Undo" | Undo of the project |
| Leave out or add only the shadow | Missing, as today. Comes with the feature for effects | Choose the steps |

## Requirements *(mandatory)*

### Functional Requirements

**Highlights of an area**

- **FR-001**: An area MUST have any combination of layers, dry brush and edges, or none.
- **FR-002**: The app MUST show each offered highlight as a picture of the area itself, in its planned colours, painted with that highlight alone. It MUST NOT offer only a word for it.
- **FR-003**: Switching a highlight MUST change the large picture before saving, and MUST keep the others as they are.
- **FR-004**: The choices "Surface" and "Colours" MUST be removed from the app.

**Steps and recipes**

- **FR-005**: The steps MUST be, in this order: shadow, base, layers, dry brush, edges. Highlights that are off are left out.
- **FR-006**: An area without highlights MUST have only a base, and an area with a highlight MUST have a shadow if one can be told apart from the base. Exceptions are steps that were chosen through the agent or planned before this feature.
- **FR-007**: Each highlight step MUST be lighter than all steps before it. How much lighter is one named value for each highlight, set in the plan. Colours that the user gave are kept.
- **FR-008**: If a highlight cannot be told apart from the step before it, the user MUST be told so in words, and it MUST NOT get a recipe unless the user gave its colour.
- **FR-009**: Each step MUST say in at most 12 words how to put the paint on, in English and Russian.
- **FR-010**: The rules for recipes, for buying and for sharing paints between the steps of an area MUST hold for every highlight step. Paints of all steps MUST be in the shopping list.

**What suits**

- **FR-011**: For pictures of a 3D model, the size and the surface of an area MUST be worked out from the picture and its shape. For other pictures only the size is known, unless the agent says what the surface is like.
- **FR-012**: A new area MUST start with the suggested highlights of this table:

  | Area | Suggested | Offered at once |
  |---|---|---|
  | Small, not textured | None | None |
  | Small, textured | Dry brush | Layers, dry brush |
  | Textured | Dry brush | Layers, dry brush |
  | With hard edges, not flat | Edges | All |
  | Smooth and round | Layers | Layers, edges |
  | Flat, with hard edges | Edges | Layers, edges |
  | Flat, without hard edges | None | Layers, edges |
  | Surface not known | Layers | All |

- **FR-013**: Highlights that are not offered at once MUST be reachable with one press, and MUST work like the others.
- **FR-014**: Once the user or the agent chose highlights, suggestions MUST NOT change them. Until then they follow the outline. An area whose outline did not change keeps its highlights when it is planned again.

**The painted picture**

- **FR-015**: Every picture that shows the plan MUST show the chosen highlights: the large picture, the overview, the plan in black and white, and the pictures for the agent.
- **FR-016**: Layers MUST show as steps that get smaller towards the light. Dry brush MUST show as grain on raised parts and leave hollows free. Edges MUST show as a thin line where the surface bends outwards.
- **FR-017**: In pictures of a 3D model, edges and raised parts MUST come from the shape, not from light and dark.
- **FR-018**: The same area with the same highlights MUST look the same every time and in both clients.
- **FR-019**: The app MUST say, where the highlights are explained, that the picture shows a direction and not the exact result of the brush.

**Agent and saved projects**

- **FR-020**: Everything in the table "Both ways to each outcome" MUST work through the agent. Errors MUST name the area and the allowed values.
- **FR-021**: The instructions of the agent MUST say which highlights suit which surface, and that it shows the choices instead of describing them.
- **FR-022**: Projects from before this feature MUST open without a change to their recipes, their colours and their files, until the user changes something.
- **FR-023**: Highlights MUST be saved in the project so that both clients read and change them, and a change MUST be undoable.

### Rules of earlier features that this one replaces

| Rule | Until now | From now on |
|---|---|---|
| 003 FR-004 | Up to three steps | Up to five |
| 003 FR-022 | The steps follow from "textured", "flat" and size; on flat areas shadow and highlight are optional | FR-012. New areas have no optional steps, because each highlight can be switched off |
| 003, assumptions | The user decides whether the highlight goes on edges or is dry brushed | It is chosen per area |
| 006, settings of an area | "Surface" and "Colours" | "Highlight" |

### Key Entities

- **Highlight**: layers, dry brush or edges. An area has a set of them, and whether they were suggested or chosen.
- **Step**: as today, with a highlight step for each one that is on.
- **Surface of an area**: textured or not, round or flat, with or without hard edges. Worked out from the shape, or said by the agent.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: The user gets from an outlined area to a saved combination of two highlights with at most three presses, if both are offered at once.
- **SC-002**: On the owner's 3D model, the suggestions for armour, cape, smoke, fighter, troopers, lightsaber and eyes match those of the agreed sketch in at least 6 of 7 areas. Of the troopers, whose sketch combines two, one match is enough. The fighter, whose sketch combines two as well, is the one that may miss.
- **SC-003**: For test shapes with a known surface (ball, box, rough ball, small box), the suggestion follows the table in every test.
- **SC-004**: The large picture shows a switched highlight within half a second, and all small pictures are there within one second, on the owner's Mac with a picture of a 3D model.
- **SC-005**: On test shapes, at least 90% of the pixels of an edge highlight lie on edges, and none of a dry brush lies in a hollow.
- **SC-006**: The small pictures of one area can be told apart in black and white, in pictures of a 3D model.
- **SC-007**: All projects saved before this feature open with the same recipes as before.
- **SC-008**: The owner says that edges and dry brush look like what they get on a real miniature, and that the suggestions are seldom in the way.

## Assumptions

- The colours of highlight steps are worked out from the base, except layers, whose colour is measured in the picture where that is possible, as today.
- Which numbers make a surface textured, flat or edged was measured for the plan with test shapes and the owner's model, see [research.md](./research.md). They come from one real model, so other models can need a correction.
- In a plain render the dry brush stays weak. A picture of a 3D model is the better way, and the app does not refuse the other one.
- Suggesting edges on flat areas is a start. The owner has not settled how they want to paint flat areas.
- One recipe for each highlight is enough. Layers can be several coats on the miniature, mixed by eye between base and highlight.

**Not included**: brushing a highlight on or off in places, glazes, washes, weathering such as mud, rust, chips and blood, and what an area is made of. They belong to the
next feature, which needs the same brush. Metallic effects painted with matte paints are not planned.
