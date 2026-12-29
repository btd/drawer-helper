# Data Model: Save Paint Plans as Projects

`Colour`, paints, recipes and verdicts are defined in [feature 001](../001-find-paint-recipe/data-model.md), areas and steps in
[feature 003](../003-plan-from-reference/data-model.md).

## Files

```text
<data-dir>/
├── shelf.json, swatches.json, shelf.lock
└── projects/
    └── knight-2026-12-29/
        ├── project.json
        └── pictures/9f2c1a77b0e4d3c5.png
```

```json
{
  "version": 1,
  "name": "Knight",
  "created": "2026-12-29",
  "changed": "2026-12-30T19:12:04Z",
  "finished": false,
  "note": "three models for the same unit",
  "pictures": [
    { "label": "front", "kind": "reference", "file": "9f2c1a77b0e4d3c5.png", "id": "9f2c1a77…", "added": "2026-12-29" }
  ],
  "areas": [{
    "input": { "name": "cloak", "picture": "front", "surface": "textured",
               "outlines": [[[0.21, 0.30], [0.44, 0.28], [0.47, 0.81]]] },
    "share": 0.33, "share_estimated": false, "size": "normal", "several_colours": false,
    "note": "added a drop of water",
    "steps": [{
      "step": "shadow", "done": true, "optional": false, "source": "measured",
      "original_colour": { "lab": [14.2031, 22.1174, -38.0466] }, "aim": { "lab": [14.2031, 12.1646, -20.9256] },
      "recipe": {
        "from": "tool",
        "ingredients": [ { "paint": { "vendor": "Vallejo", "code": "72.015", "name": "Hexed Lichen" }, "drops": 3 } ],
        "predicted": { "lab": [15.0127, 11.8302, -18.2214] }, "delta_e": 2.1034
      },
      "alternatives": [], "verdict": "near", "advice": "usable_mix", "suggested": null
    }]
  }]
}
```

### Project

| Field | Rules |
| :---- | :---- |
| `version` | Required. Must be 1 |
| `name` | Required, not empty, at most 80 characters. Unique among projects, ignoring case and outer spaces |
| `created` | Required. Local date |
| `changed` | Required. Time in UTC. Set with every change |
| `finished` | Required |
| `note` | Optional, not empty |
| `pictures` | Required, may be empty |
| `areas` | Required, at least one. The order is the painting order of areas, and later areas lie on top in a picture |

### ProjectPicture

| Field | Rules |
| :---- | :---- |
| `label` | Required, not empty, at most 60 characters. Unique in the project, ignoring case |
| `kind` | `reference`, `own_model` or `progress` |
| `file` | Required. A file name in `pictures/`, without folder |
| `id` | Required, unique. SHA-256 of the file content |
| `added` | Required. Local date |

### ProjectArea

| Field | Rules |
| :---- | :---- |
| `input` | Required. A `PlanArea` of feature 003 with `picture` as below. Names are unique in the project, ignoring case |
| `share`, `share_estimated`, `size`, `several_colours` | From the plan |
| `note` | Optional, not empty |
| `steps` | Required, at least one, each step at most once, in painting order |

### ProjectStep

| Field | Rules |
| :---- | :---- |
| `step`, `source`, `optional` | As in feature 003 |
| `done` | Required |
| `original_colour`, `aim` | As in feature 003. Four decimals |
| `recipe` | Missing if there is none or the paint is used as it is |
| `recipe.from` | `tool`, `alternative` or `own` |
| `recipe.ingredients` | 1 to 3 paints, whole drops, at most 6 in total |
| `recipe.predicted`, `recipe.delta_e` | Required. Predicted colour and error to `aim`, as when the recipe was found. Four decimals |
| `alternatives` | Recipes as above, without `from` |
| `verdict` | As in feature 001, for `recipe`. Missing without one |
| `advice`, `suggested` | As in feature 001; `suggested` is a paint. A bought paint written into a done step: research.md section 4 |
| `paint` | Only for a paint used as it is. Then no `recipe`, `alternatives`, `verdict` or `aim` |

Errors to the original colour, whether a step is less vivid, and steps that look alike are calculated from these values. Empty and missing
values, such as `alternatives` without any, are left out of the file. Unknown fields and invalid values are errors
that name the file and the place. A paint that is no longer known is shown with its saved name and counts as not owned.

**Lifecycle**: planned (not stored) → saved → changed, any number of times → finished ⇄ reopened → deleted.

## Calculated values (never stored)

| Value | Rule |
| :---- | :---- |
| `revision` | First 12 hexadecimal digits of the SHA-256 of `project.json` |
| Progress | Done steps and all steps that are not optional; done optional steps are counted apart |
| Next step | First step that is neither done nor optional, in the order of areas and steps. Open optional steps before it in the same area are named |
| Effective recipe | `recipe` if the user chose it (`from` is not `tool`); else the suggested paint unmixed if the advice was to buy and it is owned now; else `recipe` |
| Shelf changes | research.md section 8, open steps only |
| Take from the shelf | Owned paints of the effective recipes of open steps; those only for optional steps apart |

## Changes to feature 003

### PlanRequest

| Field | Rules |
| :---- | :---- |
| `picture` | As before. Its label is `reference` when saved. Not together with `pictures` |
| `pictures` | At least one `PictureInput` |

One of the two is required.

### PictureInput

| Field | Rules |
| :---- | :---- |
| `file` | Required. Full path to a JPEG, PNG or WebP file |
| `label` | Required, as in ProjectPicture |
| `kind` | Optional. Default `reference` |

### PlanArea

| Field | Rules |
| :---- | :---- |
| `picture` | Optional. Label of a picture. Required for an area with outlines when the request has several pictures |

### PaintPlan

| Field | Values |
| :---- | :---- |
| `pictures` | Label and outlined areas of each picture in which an area is measured |
| `areas[].picture` | Label of its picture; empty without outlines |

## Inputs for changes

### AreaChange

| Field | Rules |
| :---- | :---- |
| `name` | Required. An unknown name adds an area at the end |
| other fields of `PlanArea` | Optional, or `null` to remove. Merged as research.md section 5 says |

### StepRef

| Field | Rules |
| :---- | :---- |
| `area` | Required. Name of an area in the project |
| `step` | Optional. A step of that area. Without it: all its steps |

### OwnRecipe

| Field | Rules |
| :---- | :---- |
| `area`, `step` | Required. A step of the plan, but not one with a paint used as it is |
| `ingredients` | Required. 1 to 3 different `paint`s, owned and mixable, with whole `drops`, at most 6 in total |

## Shopping list for projects

| Field | Values |
| :---- | :---- |
| `needed`, `optional` | Paints that are not owned, each once, sorted by vendor and code |
| `for` | List of project, area and step |
