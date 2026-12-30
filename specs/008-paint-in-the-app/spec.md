# Feature Specification: Paint in the App

**Created**: 2026-12-30

**Status**: Implemented

**Input**: "If we have ability to outline why not paint? This way maybe not ideal but I can see all colours together and see that I took the right direction."
"This seems kinda fancy organizer and progress tracker, but it does not make sense on practice. I know the progress from the mini itself." "If we take a grey
picture, we can use opacity coloured paint over it, and it will give you shadows automatically."

This was agreed in conversation and built directly, so there is no plan or task list.

## User Scenarios

### User Story 1 - See all colours together (Priority: P1)

The user finds it hard to imagine a scheme from colour squares. They choose a colour, brush it onto a render or a picture of a 3D model, and go on with the
next part until they see the whole miniature.

1. **Given** a chosen colour, **When** the user brushes over a part, **Then** the part takes the colour, with the light and shadow of the picture.
2. **Given** a painted part, **When** the user chooses another colour, **Then** the picture shows it before anything is saved.
3. **Given** an own mix, **When** the user adds a drop, **Then** the part takes the new colour.
4. **Given** parts of the same colour, **When** the colour of one changes, **Then** all change, unless the user chooses only this one.

### User Story 2 - Get the recipe of a part (Priority: P1)

1. **Given** a painted picture, **When** the user clicks a part, **Then** its shadow, base and highlight are shown in drops.
2. **Given** an own mix, **When** the area is saved, **Then** the mix is its base recipe, and is still there weeks later.

### User Story 3 - See the complete idea (Priority: P1)

"Merging colours from all areas to show on one overview, to see the complete idea." Areas are outlined in different pictures, so no single picture shows them
all.

1. **Given** areas in several pictures, **When** the user chooses "Overview" beside the names of the pictures, **Then** all pictures with areas are side by
   side, painted, and below them are the shadow, base and highlight of every area.
2. **Given** the overview, **When** the user presses a painted part, the colours of an area or its name, **Then** its recipes are shown and the overview stays.
3. **Given** the overview, **When** the user chooses a view in black and white, **Then** pictures and colours are both without colour.
4. **Given** the overview, **When** the user chooses a picture, **Then** only that one is shown.

## Requirements

- **FR-001**: A picture MUST show its areas in their planned colours over a grey copy. The original, and the views in black and white, MUST be one press away.
- **FR-002**: The painted picture MUST change while the user brushes, chooses a colour or mixes.
- **FR-003**: A colour MUST come from an owned paint, an own mix, another area, a point in a picture, or the outlined part of a picture with colours.
- **FR-004**: A name MUST be optional. Without one, the area is called like its paint, or "Area", with a number if that name is used.
- **FR-005**: The app MUST NOT show or mark which steps are done. The saved project and the agent keep them.
- **FR-006**: An area that gets another colour in the app is to be painted again, so the marks of its done steps MUST be cleared. Undo MUST bring them back.
- **FR-007**: Removing an area MUST NOT ask. Undo MUST bring it back.
- **FR-008**: The agent MUST be able to show the same painted picture (`project_picture` with `painted`).
- **FR-009**: "Mark as finished" stays, because it takes a project off the shopping list.
- **FR-010**: A project with areas MUST have an overview: every picture with areas, and shadow, base and highlight of every area. An area without a picture
  is among the colours only. Pictures without areas are left out.
- **FR-011**: The agent MUST be able to show the same overview (`project_picture` without `picture`).

## Limits

- An area is painted only in the picture it is outlined in. Another side needs its own area.
- Colours on a screen are estimates. A dry swatch decides.
