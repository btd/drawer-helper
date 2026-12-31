# Data Model: Highlight Techniques

## Saved in `project.json`

The version stays 1. Nothing is converted.

| Field | Change |
| :---- | :---- |
| `areas[].steps[].step` | New values `dry_brush` and `edges`. Order: `shadow`, `base`, `highlight`, `dry_brush`, `edges` |
| `areas[].input.steps` | The same values. Missing: suggested. Given: chosen, at least one |
| `areas[].input.colours` | New: `dry_brush`, `edges`, each a colour or a point |
| `areas[].input.surface` | New values `round` and `hard_edges`, beside `textured` and `flat`. Only what the agent said, never what was worked out |
| `areas[].not_visible` | New, optional: steps that were suggested or chosen and left out, because they cannot be told apart from the step before |

`highlight` means layers. `optional` is no longer set for new steps, and is kept where it is saved.

**Rules**

- A colour of a step without `input.steps` adds that step to the suggested ones. A colour of a step that is not in `input.steps` is an error. Colours saved before stay readable.
- `paint` and `colours.base` exclude each other. `paint` with other `colours` is allowed.
- A chosen list may leave out any step, also the shadow. The app always sends shadow and base with a highlight, and only the base without one.
- An area is planned again with the steps it has if `input.steps` is missing and outline, picture, surface and given share are unchanged ([research.md](./research.md#10-areas-saved-before)).

## In the core, not saved

**Relief** of a picture: four values from 0 to 255 for each pixel: edge, raised, hollow, light. From the shape, at its size; or from light and dark, for the rectangle of one area. A damaged or missing shape means light and dark.

**Surface found**: textured, round, flat, hard edges, flat with hard edges, or not known.

**Tones**: colours of shadow, base, layers, dry brush, edges. All but the base may be missing.

**Choices** of an area. In the code, `Suggestion` has size, surface, reason, suggested and offered, and `Choices` has the tones and what is not visible:

| Field | Meaning |
| :---- | :---- |
| `size` | small or normal, by [research.md](./research.md#12-whether-an-area-is-small) |
| `surface` | Found, or said by the agent. What the agent said wins |
| `suggested` | Set of highlights by FR-012 |
| `offered` | Those shown at once |
| `reason` | `small`, `textured`, `hard_edges`, `flat`, `round`, `not_known`, `special_paint` |
| `tones` | Wanted colours with all three highlights on |
| `not_visible` | Highlights that cannot be told apart from the step before |

| Reason | Suggested | Offered |
| :---- | :---- | :---- |
| `small`, not textured | – | – |
| `textured`, small ones too | dry brush | layers, dry brush |
| `hard_edges` | edges | all |
| `flat` with hard edges, or `flat` said by the agent | edges | layers, edges |
| `flat` without hard edges | – | layers, edges |
| `round` | layers | layers, edges |
| `not_known` | layers | all |
| `special_paint` | – | – |

The agent's `flat` means smooth plates and panels, as it does today; these have edges. An even area without edges is `steps: ["base"]`.

**Named values**: lightness 15, 20, 28 above the base, at least 6 above a lighter step before and more until the two can be told apart; all distances and limits of [research.md](./research.md). They stand together in one file.

## State of an area's page

| State | From | To |
| :---- | :---- | :---- |
| Suggested | new area, or saved without `steps` | Chosen, with the first press on a highlight |
| Chosen | saved with `steps` | stays, also when the outline changes |

There is no way back to Suggested in the app, except "Undo" of the saved change. The agent can remove `steps` with `null`.
