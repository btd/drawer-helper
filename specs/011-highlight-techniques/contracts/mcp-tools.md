# Contract: MCP Tools for Highlights

Everything not named here stays as in features 001 to 009. No new tool; there are still 22.

## An area

In `reference_plan`, `project_save` and `project_replan`:

```json
{ "name": "smoke", "outlines": [ … ], "surface": "textured", "steps": ["shadow", "base", "dry_brush", "edges"], "colours": { "edges": "#c4ae88" } }
```

| Input | Meaning |
| :---- | :---- |
| `steps` | In any order: `shadow`, `base`, `highlight` (layers), `dry_brush`, `edges`. Only if the user chose. `["base"]` is one colour. Left out: suggested by size and surface. `null` in `project_replan`: suggested again |
| `colours.dry_brush`, `colours.edges` | As the other colours. Without `steps`, a colour adds its step to the suggested ones |
| `colours` with `paint` | Allowed for all steps but `base` |
| `surface` | `textured` (fur, folds, scales, smoke), `flat` (smooth plates and panels), `round` (smooth cloth, skin), `hard_edges` (armour with details). In a view of a 3D model it is worked out and may be left out |

**Result** of each area in `reference_plan`, new: `highlights` with `suggested`, `reason`, `offered` and `chosen` (true if `steps` was given). A note names the highlights that would not show. The text has one line for it: "Highlights: dry brush, suggested because it is textured".

Each step has `how`, one sentence on how to put the paint on.

| Error | Message contains |
| :---- | :---- |
| `steps` empty | Area, all five values, and that `["base"]` is one colour |
| Unknown step or surface | Area and the allowed values |
| A colour for a step that is not in `steps` | Area, step, and that it must be added to `steps` or the colour removed |
| `colours.base` with `paint` | Area, and that one must be removed |
| A highlight of a paint without a known colour | Area, step, and that `colours.<step>` can be given |

## Image of the choices

| Tool | Input | Image |
| :---- | :---- | :---- |
| `reference_plan` | `show_highlights`: names of up to 4 areas | One more image for each |
| `project_picture` | `highlights`: name of an area. Not with `picture` or `painted` | That one image |

The image has a small picture for each of the three highlights, also those not offered. Below each: name, "suggested", "in use", or "will not show". In `project_picture`, the pictures use the colours of the recipes for steps that exist, and the wanted ones for the others, and the result has `in_use`, `suggested`, `reason` and `not_visible`.

**Errors**: unknown area with the names that exist; an area without outlines or without a colour, and which is missing.

## Changed

| Tool | Change |
| :---- | :---- |
| `project_picture`, `reference_plan` | Painted pictures show the highlights. The overview has up to five colours for each area |
| `project_update` | `step` takes the new values |
| `project_open`, `project_replan` | Show and compare the new steps, and name those that do not show. `project_open` does not return suggestions: they are in the image of the choices |

## Instructions of the agent

`plan-miniature` and `paint-project`: which highlight suits which surface (FR-012); show the image of the choices when the user is unsure, instead of describing them; highlights can be combined; "only edges on the armour" is `steps: ["shadow", "base", "edges"]`;
the picture shows a direction, not the exact brush. "Highlight on the edges or by dry brush" leaves `plan-miniature`, because it is a step now.

## Parity

| Outcome | App | Tool | Test |
| :---- | :---- | :---- | :---- |
| See each highlight on an area | Page of the area | `project_picture` with `highlights`, `reference_plan` with `show_highlights` | Same pixels from the same core function |
| Choose, combine, remove | Press, save | `steps` | Set in one, read in the other |
| What is suggested and why | "Suggested", line | `highlights` in the result | Same `Choices` |
| Colour of one highlight | Press the colour of the step | `colours.<step>` | Other steps unchanged |
| Everything together | Large picture, overview | `project_picture` | Highlights are in it |
| Take back | "Undo" | `project_undo` | Highlights as before |
