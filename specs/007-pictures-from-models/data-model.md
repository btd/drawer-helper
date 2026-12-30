# Data Model: Pictures from 3D Models

Builds on [feature 006](../006-projects-in-the-app/data-model.md). `shelf.json`, `swatches.json`, `desktop.json` and `undo.json` keep their form.

## Files

```text
<data-dir>/projects/vader-2026-12-30/
├── project.json
├── undo.json
└── pictures/
    ├── 3f9a…c2.png          # as today
    └── 3f9a…c2-shape.png    # new, only for pictures of models
```

The shape file has the size of the picture reduced to 1400 pixels. Red and green: direction of the surface to the right and up. Blue and alpha: distance behind the nearest place, in steps of 1/8 pixel
from 1, 0 where there is nothing. It is kept and removed together with its picture.

### ProjectPicture (changed)

| Field | Rules |
| :---- | :---- |
| `model` | New, optional. Only for pictures of models |

### ModelView (new, in `model`)

| Field | Rules |
| :---- | :---- |
| `folder` | Required. Full path |
| `files` | Optional. File names, if not all of the folder were chosen. At least one |
| `hidden` | Optional. File names of hidden parts. Never all |
| `up` | Required. `x`, `-x`, `y`, `-y`, `z` or `-z` |
| `front` | Required. Degrees around the upright axis from the usual front, from 0 to below 360. Usual front: the side that −Y points to if Z or −Z is up, otherwise the side that Z points to |
| `turn` | Required. `[around, above]` in degrees from the front. Around: from −180 to 180, positive shows the left side of the miniature. Above: from −90 to 90 |
| `zoom` | Optional, from 1 to 20. Default 1: all shown parts fit, without empty borders. An enlarged view keeps the proportions of the view at zoom 1 |
| `centre` | Optional. `[x, y]` in the view at zoom 1, as fractions. Default the middle |
| `part_colours` | Optional. `true` if each part has its own colour |
| `shape` | Required. SHA-256 of the shape file |

```json
{ "label": "Back", "kind": "reference", "file": "3f9a….png", "id": "3f9a…", "added": "2026-12-30",
  "model": { "folder": "/Users/me/models/vader/STL", "hidden": ["DATA.stl"], "up": "y", "front": 0, "turn": [180, 0], "shape": "77b1…" } }
```

A missing or changed shape file does not make the project damaged: the picture is shown, "Draw" works, and the brush says why it does not.

A program from before this feature calls a project with `model` damaged and changes nothing.

## Values in the core

| Value | Contents |
| :---- | :---- |
| `Model` | Parts with name, file names and triangles; files that could not be read, with the reason; up as found |
| `View` | As `ModelView`, without `shape`. Checked once, for app and agent |
| `Drawn` | Picture and shape for a `View` in a given size. A saved picture has 2400 pixels on its longer side |
| `Canvas` | As in feature 006, or made from a shape. `Selection` does not know which |
| `Places` | Only an input: strokes on and beside a detail. They become outlines, as a point becomes a colour. Never saved |

**Side names**, from `turn`: front, front left, left, back left, back, back right, right, front right, each for 45 degrees; top and bottom from 60 degrees above or below.

**Area in a picture of a model**: outlines give its share. Its colour comes from `colours.base` or `paint`; one of them is required. The part in other pictures stays as in feature 006.

## State of the app (never stored)

| Value | Rules |
| :---- | :---- |
| Model | One at a time. Files, parts, view, pictures taken since it was opened, whether the project was created here. Released when the place is left |
| New project from a model | The first picture creates the project, as "Create project" does. "Undo" deletes it again, only while it has this one picture, no areas, and nobody else has changed it |
