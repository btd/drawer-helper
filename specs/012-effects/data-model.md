# Data Model: Effects

## Saved in `project.json`

| Field | Change |
| :---- | :---- |
| `effects` | New, optional. List in painting order: glaze, chips, rust, mud, blood. Each kind at most once |
| `areas[].input.material` | New, optional: `metal`, `plastic`, `wood`, `cloth`, `leather`, `skin`, `fur`, `stone`, `glass`, `light` |
| `areas[].leave_out` | New, optional, beside `input`, because the agent names areas and shapes and only strokes are saved: strokes for `highlight`, `dry_brush`, `edges`, where that highlight is not painted |

**Effect**

| Field | Meaning |
| :---- | :---- |
| `effect` | `glaze`, `chips`, `rust`, `mud`, `blood` |
| `how_much` | `little`, `some`, `lot`. Starts with `some` |
| `places` | For each picture: `picture` (label) and `strokes`. At least one stroke that adds |
| `steps` | See below, with the content of a step of an area |

**Stroke**: one of

```json
{ "points": [[0.41, 0.72], [0.44, 0.73]], "radius": 0.012 }
{ "shape": [[0.40, 0.70], [0.50, 0.70], [0.45, 0.80]], "erase": true }
```

| Rule | |
| :---- | :---- |
| `points` | At least 1, each from 0 to 1, saved with 4 decimals. Points on a straight line are left out |
| `radius` | Share of the longer side, from 0.001 to 0.2 |
| `shape` | At least 3 corners, as outlines |
| `erase` | Takes away from what is before it in the list. Missing: adds |

In `leave_out`, a stroke that adds removes the highlight there, and `erase` brings it back.

**Steps of effects**

| Effect | Steps | Usual colour |
| :---- | :---- | :---- |
| Glaze | `main` | From the area, [research.md](./research.md#5-glaze-colour-and-what-is-bright-enough) |
| Chips | `dark`, and `metal` if on metal and a metallic is owned | `#40322C`, nearest uncoloured metallic |
| Rust | `dark`, `light` | `#5A2A12`, `#B05A20` |
| Mud | `main` | `#75552F` |
| Blood | `main` | `#7A0C10` |

`source` gets the value `usual`: the colour was not chosen by anyone. The usual colour itself is saved as `original_colour`, also that of a glaze, which cannot be worked out again later. `given` is a colour from the user.

**Rules**

- A new effect starts with the simplest near recipe ([research.md](./research.md#4-which-recipe-an-effect-starts-with)). Its predicted colour is saved as the wanted one.
- Strokes, `how_much`, `material` and `leave_out` never change an existing recipe. The step `metal` comes and goes with the material and the strokes; its recipe is the paint itself.
- Labels in `places` follow a renamed picture. When a picture is removed, its strokes go with it, and an effect without any left goes too. The result names it.
- Removing an effect with done steps needs the same consent as removing an area.
- Planning again with the shelf treats steps of effects like those of areas.
- Damaged strokes: the error names file, effect, picture and number of the stroke.

## In the core, not saved

**Suits**: for each effect and area yes, or a reason. Checked in this order:

| Reason | When |
| :---- | :---- |
| `material` | The table in FR-008 says no. Without a material it never applies. A metallic paint as base counts as metal, unless a material was said |
| `too_dark` | Glaze, and no planned colour with lightness 55 or more |

A glaze looks only at the lightness, the others only at the material. Where areas overlap, the one on top counts.

Bare metal inside chips is drawn only on areas that are metal. Chips on plastic or wood beside them stay dark.

**Cover**: how much of an effect is seen at each pixel, from its strokes in order, 0 outside.

**Hardly differs**: the colour of the first step differs by less than 5 from the base of every area it lies on.

**Named values**: usual colours, limit 8 for a near recipe, 55 for a glaze, colours of glazes, length of what runs down, sizes and amounts of all patterns. They stand together in one file.

## State of an effect's page

| State | From | To |
| :---- | :---- | :---- |
| New | card under "Add effect" | Brushed, with the first stroke |
| Brushed | New, or opened from the project | Saved with "Done", if something changed |
| Empty | all strokes erased | Not saved with "Done"; a saved effect is removed |

Until "Done" everything is a draft: strokes, how much, colours and materials. "Undo" on the page takes back the last stroke. After "Done", "Undo" of the project takes back the whole visit.
