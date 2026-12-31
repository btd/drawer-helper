# Feature Specification: Effects

**Created**: 2026-12-31

**Status**: Draft

**Input**: "Weathering effects, dirt, blood, stains etc could be." "Effects are very conditional, for example originally even in the render there were no effects. Also
effects should apply conditionally, and combinations of them. There is no oxidation on wood for example." "Glazing is only possible with bright paint." The owner agreed to
the form from a sketch in which effects are brushed onto the picture.

## What changes

Today the plan ends when all areas are painted cleanly. This feature adds what comes on top, and lets the user limit it to places:

| Effect | What the painter does | Where it shows inside the strokes | Suits |
|---|---|---|---|
| **Glaze** | Very thin paint over the finished colour | Everywhere, stronger in the shade | Bright colours |
| **Chipped paint** | Dabs with a piece of sponge | On edges, in small irregular spots | Metal, plastic, wood |
| **Rust** | Thin paint, pulled down | From hollows downwards, in streaks | Metal |
| **Mud** | Dabs on thick paint | In patches, more in hollows | All but light and glass |
| **Blood** | Flicks paint from a brush | In drops, large ones run down | All but light |

The same brush takes a highlight away in places, and the app gets a choice for the shadow, which only the agent has today.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Brush an effect onto the picture (Priority: P1)

The user has all areas planned and wonders how the model would look with muddy boots. They add mud, brush over the boots and the base, and see it at once. It is too much, so
they choose "A little" and erase some.

**Why this priority**: This is the request. Everything else supports it.

**Independent Test**: Add each effect in turn to a picture of a 3D model, brush, erase, change how much, and remove it.

**Acceptance Scenarios**:

1. **Given** a project without effects, **When** it is opened, **Then** its pictures are clean, and the effects are offered as small pictures of this model.
2. **Given** mud was added, **When** the user brushes over boots and base, **Then** mud shows there, across both areas, and nowhere else.
3. **Given** chipped paint, **When** the user brushes over a flat surface with an edge, **Then** chips show at the edge and the flat part stays as it was.
4. **Given** strokes, **When** the user erases a part or takes the last stroke back, **Then** the picture follows.
5. **Given** an effect, **When** the user chooses "A little", "Some" or "A lot", **Then** the strokes stay and the picture shows that much. Each choice is a small picture.
6. **Given** effects, **When** the user switches to "Clean", **Then** the picture shows the model without them, and nothing is lost.

---

### User Story 2 - Only where it makes sense (Priority: P1)

The user brushes rust along the armour and touches the cape. The cape is cloth, so it stays clean.

**Why this priority**: The owner named it as a condition for effects.

**Independent Test**: Give areas each material, brush every effect over all of them, and compare with FR-008.

**Acceptance Scenarios**:

1. **Given** the cape is cloth, **When** the user brushes rust over cape and armour, **Then** only the armour gets rust, and the list of areas says at the cape: not here, cloth.
2. **Given** an area whose material was not said, **When** an effect is brushed over it, **Then** it shows, and the user can say the material at the effect.
3. **Given** an area with a metallic paint as its base, **When** an effect is chosen, **Then** the area counts as metal without a question.
4. **Given** rust on an area, **When** its material changes to wood, **Then** the rust goes from it. **When** it changes back, **Then** the rust is there again.
5. **Given** a dark area, **When** glaze is chosen, **Then** the area says: not here, too dark.

---

### User Story 3 - A recipe for each effect (Priority: P1)

After the areas, the project lists the effects in painting order, each with its colour, how to put it on, and a recipe from the paints on the shelf.

**Why this priority**: Without it the picture shows something the user cannot paint.

**Independent Test**: Add all effects with a shelf that has only matte paints and one silver, and compare the steps with FR-012 to FR-016.

**Acceptance Scenarios**:

1. **Given** rust and mud, **When** the project is shown, **Then** rust comes before mud, whatever was added first.
2. **Given** a shelf without weathering paints, **When** mud is added, **Then** it starts with an owned brown as it is, not with a mix that hits an exact colour.
3. **Given** chipped paint on metal, **When** the shelf has a silver, **Then** a second step uses it as it is, for the bare metal inside the chips.
4. **Given** an effect, **When** the user presses its colour, **Then** they can change it like the colour of an area, and picture and recipe follow.

---

### User Story 4 - A highlight only in places (Priority: P2)

The user likes the edges on the front of the helmet, but not on the back. They erase them there. The recipe stays the same.

**Why this priority**: Asked for with the highlights. Until now it needs two areas with the same colour.

**Independent Test**: Erase edges from half of an area, brush them on again, save, reopen.

**Acceptance Scenarios**:

1. **Given** edges are on, **When** the user erases them on the back, **Then** they are gone there only, and the other highlights stay.
2. **Given** a highlight was erased in places, **When** it is switched off and on, **Then** it returns with the same places.
3. **Given** a highlight was erased everywhere, **When** the user saves, **Then** the page says that it does not show anywhere, and it stays in the plan.

---

### User Story 5 - Choose the shadow (Priority: P3)

The user wants a flat area with a shadow but no highlight, or a highlight without a shadow. The shadow is one more small picture that they switch.

**Why this priority**: It closes the last gap to the agent. Most areas are fine without it.

**Independent Test**: Save an area with only a shadow and one with only a highlight, and compare with what the agent sees.

**Acceptance Scenarios**:

1. **Given** an area with one colour, **When** the user switches on the shadow, **Then** it gets the steps shadow and base.
2. **Given** an area with a highlight, **When** the user switches off the shadow, **Then** the step is gone and the highlight stays.
3. **Given** an area with one colour, **When** the first highlight is switched on, **Then** the shadow comes with it, as today, unless the user switched it off before.

---

### User Story 6 - The same through the agent (Priority: P2)

The user says "make the boots muddy and let the fighter rust a bit". The agent knows from the picture what the areas are made of, adds both effects in these places and shows
the picture.

**Why this priority**: The app and the agent have to be able to do the same.

**Independent Test**: Do stories 1 to 5 through the agent only, then open the project in the app.

**Acceptance Scenarios**:

1. **Given** a saved project, **When** the agent adds an effect to a place, **Then** the app shows the same picture, steps and strokes, and the user can brush on.
2. **Given** an effect that suits none of the places, **When** the agent adds it, **Then** the result says for each area why not, and nothing is changed.
3. **Given** a user who did not ask for effects, **When** the agent plans a miniature, **Then** it adds none, but may say what each area is made of.

### Edge Cases

- **No areas yet**: effects are not offered. The page says that the model needs a colour first.
- **A part that belongs to no area**: the brush skips it, because it has no paint yet.
- **An area is outlined, changed or removed below an effect**: the strokes stay where they are, and show wherever there is an area that suits.
- **Several pictures of one model**: strokes belong to the picture they were brushed on. The effect has one recipe and one "how much" for the project. The other pictures say nothing about it.
- **A picture of a 3D model is turned, so that its view changes**: treated like outlines are today.
- **A plain render**: edges and hollows are guessed from light and dark. Chips and rust are less exact, and the help text says so.
- **Blood or drops on an edge of an area**: a drop continues into the next area if that suits.
- **All effects on one place**: later ones cover earlier ones, in painting order.
- **The effect hardly differs from what is below, such as mud on brown**: the user is told so at the effect.
- **The shelf has nothing near the usual colour, or cannot reach a colour the user chose**: as for areas, with the best mix next to the wanted colour.
- **Metal without any metallic paint on the shelf**: chips get only the dark step. No purchase is suggested.
- **An effect without strokes**: it is not kept when the user is done.
- **The strokes in the file are damaged**: an error names file and effect, as for other damaged data.
- **A project with effects in an older version of the program**: it says that a newer version is needed, and does not change the file.

## User Experience *(mandatory)*

**Situation**: the plan is ready, or the model is painted and looks too clean. The user has an idea but cannot picture it.

**The project page** gets a part "Effects" below the areas. Without effects it is one line with "Add effect". With effects each has its large colour, name and one line on how to
put it on. Below the picture "With effects" and "Clean" appear, only if there are effects.

**Adding**: small pictures of this model, one for each effect that is not there yet, with the name and where it suits. A press opens the effect with the brush ready.

**The page of an effect**, from top to bottom: name with "Remove" and "Done", "How much" as three small pictures, its colour, "Made of" with the material of each area. At the
picture: "Brush on" and "Erase". The list of areas dims those that do not suit and says why in at most four words.

**The page of an area**: the group "Highlight" becomes "Shadow and highlight" and starts with the shadow. Each highlight that is on has a brush button for "only in places".

| State | What is shown |
|---|---|
| No effects | One line and "Add effect". Clean pictures |
| Effect added, nothing brushed | "Brush over the picture where you want it." |
| Brushed only where it does not suit | Which areas were skipped and why, next to the brush |
| Working out | The stroke itself shows at once, the effect follows |
| Shape unknown | In the help text: guessed from light and dark |

**Both ways to each outcome**:

| Outcome | In the app | Through the agent |
|---|---|---|
| See how each effect would look | Small pictures under "Add effect" | Image of the choices |
| Add an effect and say where | Press it, brush | Name it, with areas or outlines as places |
| Take it away in places | Erase | Give places to leave out |
| Say how much | Three small pictures | One of three values |
| Say what an area is made of | "Made of" at the effect | Material of the area, when planning, saving or changing |
| Know why it does not suit | Dimmed area with the reason | Reason for each area in the result |
| Change its colour or paint | Press the colour | Give the colour or the paint |
| See with and without effects | "With effects", "Clean" | Picture of the project, either way |
| Remove an effect | "Remove" | Remove it by name |
| Limit a highlight to places | Brush button at the highlight | Give places for that highlight |
| Shadow alone or left out | Switch its small picture | Choose the steps, as today |
| Take a change back | "Undo" | Undo of the project |

Nothing is missing on either side.

## Requirements *(mandatory)*

### Functional Requirements

**Effects**

- **FR-001**: A project MUST have no effects until the user, or the agent at the user's request, adds one. Nothing MUST suggest that one is missing.
- **FR-002**: The effects MUST be glaze, chipped paint, rust, mud and blood. A project MUST have each at most once, and MAY have all.
- **FR-003**: An effect MUST show only inside its strokes, and there as in the table "What changes". Strokes MUST be able to cross areas.
- **FR-004**: In pictures of a 3D model, edges, hollows and "down" MUST come from the shape and the way the model stands. In other pictures they are guessed from light and dark, and "down" is the lower edge of the picture.
- **FR-005**: "How much" MUST be one of three choices, each shown as a picture of this model. It MUST NOT be a slider.
- **FR-006**: The same strokes and choices MUST look the same every time and in both clients. Brushing on MUST NOT change what earlier strokes look like.
- **FR-007**: Every picture that shows the plan MUST be available with effects and clean. With effects is the default if there are any.

**What suits**

- **FR-008**: An area MUST have at most one material: metal, plastic, wood, cloth, leather, skin, fur, stone, glass or light. Effects MUST show only on:

  | Effect | Areas |
  |---|---|
  | Glaze | Those whose lightest planned colour is bright enough, whatever the material |
  | Chipped paint | Metal, plastic, wood |
  | Rust | Metal |
  | Mud | All but glass and light |
  | Blood | All but light |

- **FR-009**: The material MUST be asked only at an effect, and never be required. An area without one MUST count as suitable. A metallic base MUST count as metal until the user says otherwise.
- **FR-010**: Where an effect does not suit, both clients MUST give the reason. Strokes there MUST be kept and MUST show again once it suits.
- **FR-011**: From which lightness on a colour is bright enough for a glaze MUST be one named value, set in the plan.

**Steps and recipes**

- **FR-012**: The steps of effects MUST come after all areas, in this order: glaze, chipped paint, rust, mud, blood.
- **FR-013**: An effect MUST have one step, or two where the first alone looks flat: chipped paint has a dark one and, on metal, bare metal; rust has a dark and a light one.
- **FR-014**: Each step MUST have a usual colour, one named value. For a glaze it is worked out from the colour below. A new effect MUST start with the simplest recipe from owned paints that is
  near it, fewest paints first, and the colour of that recipe is the planned one. How near is one named value, set in the plan. If none is near, the usual colour is planned like the colour of an area.
  The user MUST be able to change each colour.
- **FR-015**: The rules for recipes and for buying MUST hold. A metallic, wash or effect paint MUST be used only as it is, not in a mix. An effect MUST NOT need a weathering paint.
- **FR-016**: Each step MUST say in at most 12 words how to put the paint on, in English and Russian. A glaze says that the paint is thinned. Blood says to cover it with gloss varnish if one is owned, and otherwise that it dries matt.
- **FR-017**: Paints of effects MUST be in the shopping list under the same rules as those of areas.

**Highlights in places and shadow**

- **FR-018**: Each highlight that is on MUST be removable in places and MUST be able to be brushed on again there. It is everywhere in its area until then. Its recipe MUST NOT change.
- **FR-019**: The app MUST offer the shadow as a small picture beside the highlights. Shadow and highlights MUST be switchable independently.

**Agent and saved projects**

- **FR-020**: Everything in the table "Both ways to each outcome" MUST work through the agent. Errors MUST name the effect or area and the allowed values.
- **FR-021**: The instructions of the agent MUST say that it adds effects only when asked, which effect suits which material, and that it shows the choices instead of describing them.
- **FR-022**: Effects, strokes and materials MUST be saved in the project so that both clients read and change them. Every change, also a stroke, MUST be undoable.
- **FR-023**: Projects from before this feature MUST open without a change to their recipes, pictures and files, until the user changes something.

### Rules of earlier features that this one replaces

| Rule | Until now | From now on |
|---|---|---|
| 011 FR-006 | An area with a highlight has a shadow, except when chosen through the agent | The same at the start, but the shadow can be switched in both clients |
| 011, page of an area | "Highlight" | "Shadow and highlight" |
| 011, edge cases | Different highlights in different places need two areas | A highlight can be limited to places |

### Key Entities

- **Effect**: one of five kinds, with how much, its strokes on each picture, and its one or two steps. Belongs to the project, not to an area.
- **Strokes**: where on one picture an effect shows, or where a highlight does not.
- **Material**: what an area is made of. Optional.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: From the project page, the user sees the first bit of an effect on their model after at most two presses and one stroke.
- **SC-002**: While brushing, the stroke follows the pointer without a visible delay, and the finished effect shows within half a second after the stroke, on the owner's Mac with a picture of a 3D model.
- **SC-003**: For every pair of effect and material, the effect shows or not exactly as in FR-008.
- **SC-004**: On test shapes, at least 90% of the pixels of chips lie on edges, all rust starts in a hollow or below one, and no pixel of any effect lies outside its strokes.
- **SC-005**: The three small pictures for "how much" can be told apart for each effect.
- **SC-006**: With the owner's shelf of today, which has no weathering paint, all five effects get a recipe.
- **SC-007**: All projects saved before this feature open with the same recipes and pictures as before.
- **SC-008**: The owner says that the effects look like what they would paint, and that nothing about them is in the way when a model should stay clean.

## Assumptions

- The five effects are enough to start. Others, such as dust, snow, moss or verdigris, can follow the same form.
- The picture shows a direction. Where each chip or drop lands on the miniature is up to the hand of the painter.
- The owner's shelf has matte paints, four metallics and two washes, but no weathering or effect paint. If they own one that suits, they choose it as the paint of the step.
- One recipe and one "how much" for each effect is enough. Heavy mud on the base and light mud on the cape differ by the strokes.
- A trial on 2026-12-31 with the owner's model showed that chips, rust and mud follow the shape well in pictures of a 3D model. In a light plain render they are usable but less exact, in a dark one chips and rust are weak.

**Not included**: similar paints from other makers (the next feature), a wash over a whole area, effects that need other material than paint such as pigment powder or
texture paste, and light that shines on neighbouring areas.
