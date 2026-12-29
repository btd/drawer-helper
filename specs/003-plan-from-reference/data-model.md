# Data Model: Plan Paints from a Reference Picture

Nothing is stored. `Colour`, `PaintRef`, `ResolvedPaint`, recipes and verdicts are defined in
[feature 001](../001-find-paint-recipe/data-model.md).

## Request

### PlanRequest

| Field | Rules |
| :---- | :---- |
| `picture` | Required. Full path to a JPEG, PNG or WebP file |
| `areas` | Required, at least one |

### PlanArea

| Field | Rules |
| :---- | :---- |
| `name` | Required, unique in the request, not empty |
| `outlines` | Polygons, each with at least 3 points `[x, y]` from 0 to 1 of the upright picture. Required unless `colours.base` or `paint` is given |
| `colours` | Optional. `shadow`, `base` and `highlight`, each a `Colour`. Not together with `paint` |
| `paint` | Optional. A known paint. If mixable, it is the base; otherwise the only step |
| `surface` | Optional. `textured` or `flat` |
| `steps` | Optional, at least one of `shadow`, `base`, `highlight`. Wins over every default. Not with a paint that cannot be mixed |
| `share` | Optional. Above 0, at most 1: share of the whole miniature. All given shares together at most 1, and below 1 if another area has outlines but no share |

## Calculated values

### Share

A given `share` is used as it is. The rest of 1 is divided between areas with outlines by their number of pixels. An
area with neither gets the average of the others, is marked `share_estimated` and never counts as small. The size is
judged by this share. Only for drawing, all shares are divided by their sum.

### Choosing steps

1. `steps`, if given.
2. Otherwise by surface and size, plus every step with a given colour:

| Surface | Share below 5% | Other |
| :---- | :---- | :---- |
| Textured | base, highlight | shadow, base, highlight |
| Flat | base | base; shadow and highlight optional |
| Not given | base | shadow, base, highlight |

### Colour of a step, first that applies

1. the given colour or mixable paint,
2. the measured colour, unless the base was given,
3. worked out from the base: a highlight in a textured area, any step in `steps`, or any chosen step when the base was
   given.
   Not used if it is closer than delta E00 5 to the base,
4. otherwise the step is left out, with a note if it was in `steps`. An area without any step left is not planned.

## Result

### AreaPlan

| Field | Values |
| :---- | :---- |
| `name`, `surface` | As given; `surface` is empty if not given |
| `share`, `size` | `size` is `small` or `normal` |
| `steps` | In painting order: shadow, base, highlight |
| `paints` | Different owned paints it uses, including a special paint used as it is |
| `warnings` | `several_colours`, `steps_alike` (with the steps), `steps_left_out` (with the chosen steps that cannot be told apart from the base), `share_estimated` |

### PlanStep

| Field | Values |
| :---- | :---- |
| `step` | `shadow`, `base` or `highlight` |
| `source` | `measured`, `given` or `worked_out` |
| `optional` | True for shadow and highlight of a flat area, unless chosen with `steps` |
| `original_colour` | The measured, given or worked-out colour before any change |
| `aim` | Colour the recipe aims for. Empty for a paint that cannot be mixed; its `original_colour` is the colour in the picture |
| `less_vivid` | True if `aim` is less vivid than `original_colour`. Never for `given` |
| `original_delta_e` | From the predicted colour to `original_colour` |
| recipe fields | As one result of `recipe_find`. `verdict` and `delta_e` refer to `aim` |

### PaintPlan

| Field | Values |
| :---- | :---- |
| `areas` | AreaPlan in the order of the request |
| `not_planned` | Areas with a problem: name and message |
| `shopping_list` | `needed` and `optional`; `for` names area and step, such as "cloak highlight" |
| `take_from_shelf` | `needed` and `optional`: all owned paints of recommended recipes and special paints used as they are. `optional` has those used only by optional steps |
| `alike` | Groups of area names. With areas sorted by the lightness of their planned base colours, neighbours less than 5 apart are in one group |

The planned base colour is the predicted colour of the recommended recipe, otherwise the colour of the paint to use or
buy. For a paint that cannot be mixed, it is the paint's own measured colour, otherwise the colour of the area in the
picture, never the chart colour. Without either, the area is left out of `alike` and drawn without a colour. An area without a
base step uses its first step.

A paint is `needed` if a step that is not optional needs it under research.md section 4. Everything else is `optional`.
