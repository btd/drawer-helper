# Contract: MCP Tools for Effects

Everything not named here stays as it is. No new tool; there are still 22.

## Areas

In `reference_plan`, `project_save` and `project_replan`:

| Input | Meaning |
| :---- | :---- |
| `material` | One of the ten values. What the part is made of, if you see it or the user said it. Never needed. `null` in `project_replan` removes it |
| `leave_out` | `{ "edges": Spots }`, for `highlight`, `dry_brush`, `edges`. Where that highlight is not painted. Only in `project_replan`. Replaces what was there for it; `null` for a highlight, or for all of `leave_out`, paints it everywhere. A shape without `picture` is in the picture of the area |

In the result, a step that is not painted everywhere has `painted`: `in_places` or `nowhere`, and a note says it.

## Effects in `project_replan`

```json
{ "project": "Knight", "revision": "…",
  "areas": [{ "name": "cape", "material": "cloth" }],
  "effects": [{ "effect": "mud", "how_much": "little", "on": [{ "areas": ["boots", "base"] }], "not_on": [{ "shapes": [[…]] }] }],
  "remove_effects": ["rust"] }
```

| Input | Meaning |
| :---- | :---- |
| `effect` | `glaze`, `chips`, `rust`, `mud`, `blood`. An unknown one in the project is added, a known one is changed. Only what is given changes |
| `how_much` | `little`, `some` (at the start), `lot` |
| `on` | Places to add it. Needed for a new effect |
| `not_on` | Places to take it away, after `on` |
| `only_on` | Instead of both: replaces all places in the pictures that are named |
| `colours` | By step: `main`, `dark`, `light`, as the colours of an area. `null` for a step returns to the usual colour |
| `paints` | By step: a paint to use as it is, such as an owned rust paint or another metallic for `metal`. One that can be mixed and is not owned is matched from the owned paints, as for areas. `null` for a step returns to the recipe from the usual colour |
| `remove_effects` | Names of effects |

**Spots**: `picture` (needed if there are several), and one or more of `areas` (names), `shapes` (outlines), `strokes` (points and `radius`, which may be left out).

**Result**, new, for each effect of the project:

| Field | Content |
| :---- | :---- |
| `effect`, `how_much`, `steps` | Steps as those of areas, each with `how`. A step with a recipe near its usual colour also has `usual_colour` and the delta E to it |
| `shows_on` | Names of areas |
| `skipped` | Areas below the strokes where it does not show, each with `reason` and one sentence, for example "cape: rust does not suit cloth" |
| `notes` | Hardly differs from what is below; dries matt; the metal step is missing because no metallic is owned |

`preview` works for effects too.

| Error | Message contains |
| :---- | :---- |
| New effect without `on` or `only_on` | Effect, and what places can be |
| It suits none of the places | Each area with its reason, and that nothing was changed |
| Places outside of every area | Effect, and the areas of that picture |
| Unknown effect, amount, material or step | The given and the allowed values |
| A colour or paint for a step the effect does not have | Effect and its steps |
| Nothing is left after `not_on` | That `remove_effects` removes it |
| Project without outlined areas | That the model needs a colour first |

## Pictures

| Tool | Input | Image |
| :---- | :---- | :---- |
| `project_picture` | `painted`, and the overview | With effects |
| `project_picture` | new: `clean: true` | The same without effects |
| `project_picture` | new: `effects: "choices"` with `picture` | One small picture for each effect, as if it was brushed on everything that suits. Below: name, "in use", or "suits nothing here" |
| `project_picture` | new: `effects: "mud"` with `picture` | Three small pictures: a little, some, a lot. "In use" below the chosen one |

`effects` excludes `painted`, `highlights` and `clean`. The black and white copy shows the effects too, unless `clean`.

## Changed

| Tool | Change |
| :---- | :---- |
| `project_open` | Lists effects after the areas, with steps, places in words (areas and pictures) and `skipped`. Strokes only as a number |
| `project_update` | A step is named by `area` or by `effect`, for `done`, `not_done` and `recipes`. Exactly one of them |
| `project_shopping` | `needed_for` has `effect` instead of `area` for paints of effects |
| `project_undo` | Names effects that came, went or changed |

Steps of effects count in the progress and as the next step, after those of all areas.

## Instructions of the agent

`plan-miniature` and `paint-project`:

- Effects only if the user asks. Do not offer them and do not say that one is missing.
- Give the material of an area if it can be seen. Do not ask for it when planning.
- Which effect suits which material (FR-008).
- When the user is unsure: show the image of the choices, do not describe them.
- After adding: show the painted picture and name skipped areas.
- An owned weathering paint can be the paint of a step.

## Parity

| Outcome | App | Tool | Test |
| :---- | :---- | :---- | :---- |
| See how each effect would look | "Add effect" | `project_picture` with `effects: "choices"` | Same core function |
| Add, and say where | Card, brush | `effects[].on` | Set in one, read in the other |
| Take away in places | Erase | `not_on` | Same pixels |
| How much | Three small pictures | `how_much`, `effects: "mud"` | Same core function |
| Material | "Made of" | `areas[].material` | Set in one, read in the other |
| Why it does not suit | Dimmed area with reason | `skipped` | Same reason |
| Colour or paint | Press the colour | `colours`, `paints` | Other steps unchanged |
| With effects, clean | Switch at the picture | `clean` | Same pixels |
| Remove | "Remove" | `remove_effects` | Gone in both |
| Highlight in places | Brush button | `leave_out` | Same pixels, same recipe |
| Shadow | Its small picture | `steps` | Set in one, read in the other |
| Take back | "Undo" | `project_undo` | As before |
| Paints to buy | Shopping page | `project_shopping` | Same list |
