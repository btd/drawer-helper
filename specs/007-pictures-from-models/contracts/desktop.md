# Contract: Desktop App, Model

Adds to the [contract of feature 006](../../006-projects-in-the-app/contracts/desktop.md). Contents and states are in the [spec](../spec.md#ux-design).

## Ways

| From | Press | To |
| :---- | :---- | :---- |
| New project | "From a 3D model" | Choose folder or files, then Model |
| Project settings, "Add picture" | "From a 3D model" | Model. The folder is known if the project has a picture of a model |
| Model | "Done" | A new project: outlining its first area. Otherwise: back |
| Model | "Other files" | Choose folder or files |

"Back" and Escape lead to where Model was opened. Pictures already taken stay.

## Turning

| Action | Mouse | Keyboard, model in focus |
| :---- | :---- | :---- |
| Turn | Drag; or arrows on screen, 15° each | Arrows, 15° |
| Named side | Buttons | 1 front, 2 back, 3 left, 4 right, 5 top |
| Larger, smaller | Buttons; wheel with Ctrl or Cmd | +, − |
| Move the enlarged view | Wheel | Shift with arrows |
| Whole model again | "Fit" | 0 |
| Take picture | Button | Enter |

Dragging over the whole width turns the model once around. It cannot turn over: from straight above it goes on only to the sides.

"Stand upright" goes through the six directions, one with each press. "This is the front" makes the side in view the front.

## Parts

One line per part: name, "Hide" or "Show", "Only this". The names are the file names without `.stl`. With "A colour for each part", the line has a sample of the colour, 24 points or higher. Pressing a part in the
model does nothing; it only turns.

## Taking a picture

The picture is saved at once. It appears small beside the model with its name and "Undo". For a new project the first picture creates it; if the name is missing, the app
says so at the name before the model is opened.

## Outlining in a picture of a model

As in feature 006, same keys, buttons and brush. New:

| When | What is shown |
| :---- | :---- |
| No colour is chosen yet | In place of "Show recipes": "Choose a colour for it", with "From another picture" and "A paint" |
| "From another picture" | Only pictures that are not of a model. If there are none, "Add picture" |
| The shape file is missing | "This picture has lost its shape. You can still draw the area.", with "Draw" chosen |

## Sizes

The model has at least 60 % of the width. Below 1100 points the parts move under it. While turning, the picture is coarser and becomes sharp when the model rests, within 0.3 seconds.
