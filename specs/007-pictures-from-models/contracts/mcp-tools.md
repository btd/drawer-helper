# Contract: MCP Tools for Pictures from 3D Models

Everything not named here stays as in features 001 to 006.

## `model_view` (new)

Look at a 3D model from STL files. Saves nothing. Read-only.

```json
{ "model": { "folder": "/Users/me/models/vader/STL", "hide": ["DATA"], "side": "back" } }
```

| Input of `model` | Meaning |
| :---- | :---- |
| `folder` | Full path. Required, unless `project` is given |
| `project` | Name of a project: folder, files, hidden parts, up and front are taken from its newest picture of a model. Everything given here wins |
| `files` | Optional. Only these files of the folder |
| `hide`, `only` | Optional, not both. Names of parts |
| `up` | Optional. `x`, `-x`, `y`, `-y`, `z`, `-z`. Default: as found |
| `front` | Optional. Degrees. Default 0 |
| `side` | `front`, `front_left`, `left`, `back_left`, `back`, `back_right`, `right`, `front_right`, `top`, `bottom` |
| `turn` | Optional, in place of `side`: `[around, above]` in degrees |
| `zoom`, `centre` | Optional. As in [data-model.md](../data-model.md) |
| `part_colours` | Optional. `true`: a colour for each part. The text names the colour of each |

**Result**: the parts with their names and all files with the same content; files that could not be read, with the reason; the up that was used; the view; a hint if these seem to be files for printing. **Image**: the view, at most
1600 pixels. Without `side` and `turn`: front, left, back and right in one image, each named.

| Error | Message contains |
| :---- | :---- |
| Folder missing or not a full path | The path; for a Windows path in WSL and the other way round, the other form, as for pictures |
| No STL files | Which other kinds are there, or which folders below have STL files |
| Too large | Size, limit, and that `files` can name fewer |
| Unknown part | The names that exist |
| All parts hidden | That at least one must be shown |

## A picture from a model

Where a picture is given with `label` and `file`, `model` may be given in place of `file`, with the inputs above except `project`. `side` or `turn` is required there. In a project that has a picture of a model, `folder` may be left out:
then folder, files, hidden parts, up and front are taken from the newest one, and everything given wins.

```json
{ "name": "Vader", "pictures": [ { "label": "back", "model": { "folder": "/Users/me/models/vader/STL", "hide": ["DATA"], "side": "back" } } ] }
```

In `project_save`, `project_update`, `project_replan` and `reference_plan`. The picture is the one that the app takes for the same view. **Errors**: those of `model_view`; `file` and `model` together, or neither; no `folder` where the project has no picture of a model.

## An area by places

An area may have `places` in place of `outlines`, in every picture:

```json
{ "project": "Vader", "revision": "…", "preview": true,
  "areas": [ { "name": "belt", "picture": "back", "paint": { "code": "72.051" },
    "places": { "on": [ [[0.34, 0.46], [0.48, 0.42]] ], "beside": [ [[0.40, 0.52]] ] } } ] }
```

| Input | Meaning |
| :---- | :---- |
| `on` | Required. Strokes on the detail, each one or more points as fractions from 0 to 1 |
| `beside` | Optional. Strokes on what does not belong to it |

They are taken in this order, first all of `on`, then all of `beside`, with a brush of 0.6 % of the longer side. In a picture of a model the outline follows grooves and edges, in others colours. Only the outline is saved. The result names its
number of corners, and the image shows it. In `reference_plan`, `project_save` and `project_replan`.

**Errors**: `places` and `outlines` together; a point outside 0 to 1; places that lie beside the model; the shape file missing: that `outlines` still work.

## Changed

| Tool | Change |
| :---- | :---- |
| `reference_plan`, `project_save`, `project_replan` | An area outlined in a picture of a model needs `paint` or `colours.base`. Otherwise it is refused: the picture has no colours, and how to give one |
| The same | A colour by `picture` and `at` is refused if the picture is one of a model |
| `project_open` | For each picture of a model: side, folder, hidden parts |

`recipe_find` takes files, not pictures of a project, so it cannot tell that a file shows a model. It stays as it is. The skills tell the agent not to give it such a file.

## Parity

| Outcome | App | Tool | Test |
| :---- | :---- | :---- | :---- |
| See a model, its parts, unreadable files | Model | `model_view` | same parts and picture |
| Turn, enlarge, stand upright, front | Model | `model_view` | same picture |
| Hide, only, all, colours of parts | Model | `model_view` | same picture |
| Take a picture, new project | Model from "New project" | `project_save` | same files |
| Take a picture, existing project | Model from "Add picture" | `project_update` | same files |
| Outline a detail by its shape | Outline | `project_replan` with `places` | same outline |
| Colour required | Outline | `project_replan` | both refuse, both accept with a paint |
| Which folder, side and parts a picture shows | Project settings | `project_open` | same view |

Tests as in feature 006: once through the functions of the app, once through the tool, on two copies, then the files are compared.
