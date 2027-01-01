# Research: Effects

Measured on 2026-12-31 with trial programs outside the repository, on the owner's Mac: the owner's 3D model in two enlarged views, two plain renders, and the owner's shelf of 46 paints with the colours from the charts.

## 1. Whether today's maps are enough

**Decision**: all five effects are drawn from the four maps that exist since feature 011 (edge, raised, hollow, light), a fixed pattern of spots, and one new map: how much runs down to a pixel.

| Effect | Drawn from |
| :---- | :---- |
| Glaze | Everywhere, stronger where the light map is dark |
| Chipped paint | Edge map times small spots. Never where there is no edge |
| Rust | What runs down from hollows, broken into lanes, and patches in the hollows |
| Mud | Large patches, more in hollows |
| Blood | Drops at fixed places. Large ones run down |

**What runs down**: for each column from top to bottom, the value starts at a hollow and fades over 100 pixels (longer side 1400). It stops at a jump in depth and at the border to an area
that does not suit. Seen from above the length gets shorter by the angle of the view, so from straight above nothing runs.

**Results**

| Picture | Result |
| :---- | :---- |
| 3D model, zoom 1.5 and 3 | All five look right. Chips sit on edges, rust starts in hollows |
| Light grey render | Usable. Fewer chips. Rust ran across borders of parts, because the trial had one area for everything; hence the stop at borders |
| Light render, outlined helmet and pod | All five as intended. Rust skips the plastic pod |
| Dark painted render, outlined helmet and pod | All five as intended, chips and rust included. A first trial showed them weak only because its area was cut out badly |
| A picture without shape (flat noise) | Rust and chips show nothing, because there is no hollow and no edge |

No value had to be changed for these pictures. In an optimised build with the owner's shelf and ten pictures, the small pictures and the recipe are there 300 ms after the press. A debug build needs several seconds.

**Alternatives**: finished textures laid over the picture: they do not follow the shape. A generated image: needs a model or a network, and looks different every time (FR-006).

## 2. Strokes uncover a pattern that is already there

**Decision**: for each effect and picture the pattern is fixed by the place in the picture. Strokes only decide where it is seen.

**Rationale**: brushing on cannot change what is there (FR-006), both clients draw the same, nothing lies outside the strokes (SC-004), and a stroke costs only the effects on it, because the picture below them is kept.

**Effect**: a drop at the end of a stroke is cut off there. Another stroke uncovers the rest.

**Alternative**: drops placed for each stroke: they would have to be saved, and erasing half of a drop looks the same as here.

## 3. How strokes are saved

**Decision**: an ordered list for each picture. An entry is a stroke (points and radius) or a shape (outline), and adds or takes away. Later entries win.

| Way | For | Against |
| :---- | :---- | :---- |
| **Ordered strokes and shapes** | Readable, one stroke can be taken back, the agent can write shapes | Grows with each stroke |
| Outlines of the result | Short | Soft edges and single strokes are lost |
| An image as a mask | Constant size | Not readable, a further file for each effect |

An area named by the agent is saved as its outlines at that moment, so strokes stay where they are when an area changes, as the spec asks.

## 4. Which recipe an effect starts with

This also answers the owner's question "how can I paint with something I do not yet clearly have?"

**Decision**: each step has a usual colour. It starts with **the simplest recipe from owned paints that is near it**: fewest paints first, then the closest, within a delta E of 8. The colour of that recipe is then the planned colour.
Only if nothing is that near, the usual colour itself is planned, with the rules for areas: best mix, a paint to buy if that makes more sense, and the message that the shelf does not reach it.
A colour that the user gives is searched exactly, as for areas.

**Rationale**: dirt has no exact colour. The exact search answers "mud" with orange and night blue at delta E 1.3, where Beasty Brown alone is what a painter takes.
For dark rust it even says "not reachable", although Dark Flesh Tone is right.

| Step | Usual colour | With the owner's shelf | Delta E |
| :---- | :---- | :---- | :---- |
| Chips, dark | `#40322C` | Charred Brown 72.045 | 5.5 |
| Chips, metal | nearest metallic to `#E0E2E4`, not coloured | Silver 72.052 as it is | – |
| Rust, dark | `#5A2A12` | Dark Flesh Tone 72.044 | 6.2 |
| Rust, light | `#B05A20` | Orange Fire 72.008 + Beasty Brown 72.043, 1:1 | 1.1 |
| Mud | `#75552F` | Beasty Brown 72.043 | 3.6 |
| Blood | `#7A0C10` | Gory Red 72.011 | 3.4 |
| Glaze | from the area, see 5 | 14 of 14 bright paints | ≤ 8.0 |

SC-006 holds: every effect gets a recipe, and no effect needs a purchase.

**Limit**: 8 lies between what is still the same kind of dirt (6.2) and what is not: Plague Brown as light rust, 9.3, is too yellow. "Not coloured" for a metallic means a chroma below 15, so gold is not used for bare metal.
With the owner's shelf only gold is above it, with 16.8. Copper is not (6.4), but Silver is nearer. Makers show metallics in the colour of their lightest reflection, so the usual colour is as light as that; with the darker `#C8CACC`, Tinny Tin won over Silver.

**Gloss**: the shelf has only a matt varnish. The step for blood therefore says that it dries matt. With a gloss varnish on the shelf it says to cover it. No purchase is suggested.

## 5. Glaze: colour, and what is bright enough

**Decision**: an area suits if the lightest of its planned colours has a lightness of **55** or more (FR-011).

| Paint of the shelf | Lightness | |
| :---- | :---- | :---- |
| White, flesh tones, Moon Yellow, Sunrise Blue, Squid Pink, Orange Fire | 57 to 100 | suits |
| Plague Brown, Scorpy Green, Neutral Grey, Scarlet Blood, Magic Blue | 42 to 53 | only if the area has a lighter highlight |

**Its colour** is worked out from the base of the area with the largest part of the first stroke, and then stays:

| Base | Glaze |
| :---- | :---- |
| Nearly grey (chroma below 12) | 18 darker, towards blue (b −18) |
| Yellow (hue 65° to 110°) | 15 darker, 25° towards red |
| Others | 15 darker, same hue |
| Chroma of the last two | 15 % more if below 40, otherwise 15 % less |

Tried with all 14 matte paints of the shelf at or above the limit: each gets one or two paints within 8. The first version, always more chroma and the same hue, asked for a yellow and an orange that no paint reaches.

**Alternative**: the shadow colour of the area. It is mixed already, but in the shade, where a glaze is strongest, it would not be seen.

## 6. Steps of an effect

**Decision**: `project.effects[]` with own steps `main` (glaze, mud, blood), `dark` and `metal` (chips), `dark` and `light` (rust). They have the same content as steps of areas, so recipes, alternatives, notes about buying, progress and shopping work the same.

**Alternative**: an effect as another area: it would need outlines, a size and a share, and would turn up everywhere areas are counted.

Bare metal is planned only if strokes lie on an area that is metal, said or by its paint. An area without a material gets only the dark step, until the user says metal.

## 7. File format

**Decision**: the new fields are added to `project.json`, and the version stays 1. Older programs refuse such a file because of the unknown field, and nothing more is done about it.

**Rationale**: the owner said on 2027-01-01 that there is nothing to keep and that breaking changes are fine.

## 8. Where the agent sets effects

**Decision**: `project_replan`, together with material and places of highlights. It has preview, revision and undo already, and one call can set a material and add an effect.

**Alternatives**: a tool of its own: a 23rd tool, and two calls that each save. `project_update`: does not plan recipes. `reference_plan` gets only the material, because effects belong to saved projects.

## 9. Speed

One thread, about 1300 × 1400 pixels, whole picture:

| Effect | Time |
| :---- | :---- |
| Runs down | 5 to 13 ms |
| Glaze, chips, mud, rust | 4 to 30 ms each |
| Blood, looking up all drops for each pixel | 240 to 375 ms |

**Decision**: blood goes through the drops instead of the pixels. All effects draw on several threads, 1 to 6 ms for each. The painted picture without effects and the maps stay in memory. The goal of half a second (SC-002) is checked with a performance test.

## 10. Highlights in places

**Decision**: the area keeps the same kind of strokes for each highlight, but they say where it is **left out**. Without strokes it is everywhere. Recipes and steps never look at them, and they stay when the highlight is switched off.

**Alternative**: strokes where it is: a highlight of today would first need a stroke over the whole area.
