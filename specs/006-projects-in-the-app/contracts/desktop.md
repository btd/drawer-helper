# Contract: Desktop App, Projects

Adds to the [contract of feature 005](../../005-desktop-painting-desk/contracts/desktop.md). Contents and states are in the [spec](../spec.md#ux-design), the arrangement in
[ux-sketch.html](../ux-sketch.html).

## Ways

| From | Press | To |
| :---- | :---- | :---- |
| Projects | "New project" | New project |
| Projects, project | "Shopping list" | Shopping list; from a project it starts with "Only" and its name |
| Project | "Add area" | Outline |
| Project | "Edit area" | Outline with the saved shape, surface and colours |
| Project | Colour of a step | Step |
| Project | "Edit" | Project settings |
| Step | "I mixed my own" | Mixing |
| Shelf | "Mix a colour" | Mix a colour |
| Paint | "Correct" | Correct a paint |

"Back" and Escape lead to where the place was opened. Adding pictures is in project settings, beside the pictures of a project, and
where a colour is chosen from a picture. There the added picture opens at once for pointing, and the outline stays.

## Outlining

| Action | Mouse | Keyboard, picture in focus |
| :---- | :---- | :---- |
| Mark | Brush, or click | Space or Enter at the cross |
| Move the cross | – | Arrows 1 %, Page Up/Down and Home/End 10 % |
| Add, take away, draw | Buttons | A, T, D |
| Corner of a drawn shape | Click. Finish: click the first corner, or "Close shape" | Space. Finish: Enter |
| Take back the last mark | "Undo" | Ctrl+Z, on a Mac Cmd+Z |
| Larger, smaller | Buttons; wheel with Ctrl or Cmd | +, − |
| Move the enlarged picture | Wheel, scroll bars | Follows the cross |

The brush is 16 points wide on screen. The outline has a white line with a dark one on each side. While the outline is being worked out, the stroke stays visible.

**Names**: at most 80 characters. The field has the focus after the first mark only if the user goes there; it never takes the focus by itself.

## Undo

| Where | Takes back |
| :---- | :---- |
| While outlining | Marks and corners, one by one |
| Elsewhere in a project | The app's last saved change, by the line that names it. Ctrl+Z or Cmd+Z does the same |

## Questions before something is lost

| When | Question |
| :---- | :---- |
| Delete a project | Name, number of done steps and pictures; "Delete", "Keep it" |
| Remove an area with done steps | Its done steps; "Remove", "Keep it" |

An area without done steps is removed at once, with "Undo".

## Sizes

| Element | Points |
| :---- | :---- |
| Colour of a recipe to choose, "Your mix", "Wanted" | 120 or higher |
| Colour of a paint while mixing, "One more drop", before and after, shopping list | 80 or higher |
| Plus and minus | 56 × 56 |
| Drops while mixing | Text of 26 or larger |

Below 1100 points, the panel moves under the picture while outlining, and "Your mix" and "Wanted" stay above the paints while mixing.

## Copied shopping list

One paint per line, needed ones first, in the language of the app: `Vallejo 72.056 Glorious Gold (Game Color)`. Optional ones follow after an empty line and their heading.
