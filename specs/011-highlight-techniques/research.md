# Research: Highlight Techniques

Measured on 2026-12-31 with trial programs outside the repository, on the owner's Mac: the owner's 3D model (six kinds of parts), ten generated test shapes, and two areas of the owner's real project.
Shapes are 1400 pixels on the longer side, as saved today.

## 1. How an area says which highlights it has

**Decision**: two new steps, `dry_brush` and `edges`, after `highlight`. `highlight` keeps its name in files and tools and means layers. The set of an area is its list of
steps: `steps` given means chosen, `steps` missing means suggested.

**Rationale**: a highlight and its recipe are the same thing, so a second list could contradict the first. Old files are valid as they are, and their highlight counts as
layers (FR-022).

**Alternatives**: a field `highlights` beside `steps`: two lists that must agree. Renaming `highlight` to `layers`: every old file must be converted, and older instructions of
the agent stop working.

**Effect**: in the tools, one colour is `steps: ["base"]`, not an empty list. The spec is adapted. A version of the app from before this feature cannot open a project that
has one of the new steps; projects without them stay readable for it.

## 2. What the surface is like

**Decision**: for every third pixel of the area, compare the direction of the surface on both sides, at four distances. "Bend" is the strongest of four directions, positive outwards.
Pixels seen almost from the side and pairs across a jump in depth are left out.

| Value | Meaning |
| :---- | :---- |
| sharp | Share of pixels that bend more than 0.45 within 2 |
| bent | Share that bend more than 0.35 within 8 |
| hollow | Share that bend more than 0.35 inwards within 8, of the pixels whose surroundings within 8 belong to the area. Otherwise the groove beside a smooth part, such as an eye in its socket, would make it textured |
| even | Share that bend less than 0.10 within 70, or within the largest of 40, 24, 12 and 6 that still fits on the part |

| Order | Rule | Surface |
| :---- | :---- | :---- |
| – | bent > 0.3 % and sharp ÷ bent ≥ 0.10 | has hard edges |
| 1 | hollow ≥ 6 %, or ≥ 30 % with hard edges | textured |
| 2 | even > 50 % | flat, with or without hard edges |
| 3 | hard edges | hard edges |
| 4 | otherwise | round |

Distances are pixels at zoom 1. In an enlarged view they are multiplied by its zoom, which is saved with the picture.

**Results**

| Part or shape | Found | Right |
| :---- | :---- | :---- |
| Cape, lightsaber | round | 8 of 8 (four sides each) |
| Smoke | textured | 4 of 4 |
| Armour, troopers, fighter | hard edges | 12 of 12 |
| Ball, cylinder, ball with soft bumps | round | 3 of 3 |
| Box, plate, faceted rock | flat with hard edges | 3 of 3 |
| Plate with grooves | hard edges | suggestion is the same as for flat |
| Folds, fur, fine roughness | textured | 3 of 3 |
| Six enlarged views, zoom 2 and 3, all parts in them | as above | 25 of 30; without the zoom 21 of 30 |

The five wrong ones in enlarged views were not examined further.

**Two corrections on the way**: a narrow part such as the lightsaber counted as flat, because a distance of 70 leaves it; that is why the largest one that fits is used. Close-ups turned smooth
armour into "textured" at zoom 3; that is why distances follow the zoom.

**Limit**: the numbers come from one real model. They stand in one place. The user's choice always wins.

## 3. Texture and hard edges together

**Finding**: the shape cannot tell the fighter, where the sketch combines dry brush and edges, from smooth armour with many details. Both have hard edges, with 14 to 23 % hollows on the fighter and 7 to 20 % on the armour.

**Decision**: with hard edges only "edges" is suggested, and all three are offered. The row "Textured, with hard edges" of FR-012 is replaced by "With hard edges, not flat".

**Rationale**: a dry brush suggested on smooth armour looks dirty, which is the worse mistake. Adding it is one press.

**Effect on SC-002**: cape, smoke, eyes, armour, troopers (one match) and lightsaber match, the fighter does not: 6 of 7, exactly the limit. This looked at the surface only, not at the size.

**Check with the finished program** (whole parts, four sides, without the text plate):

| Area | Share of the model | Suggested | Sketch | Match |
| :---- | :---- | :---- | :---- | :---- |
| Armour | 13 to 26 % | edges | edges | yes |
| Cape | 6 to 20 % | layers; edges from the right | layers | yes, 3 of 4 sides |
| Smoke | 25 to 36 % | dry brush | dry brush | yes |
| Fighter | 17 to 21 % | edges | dry brush and edges | no |
| Troopers | 16 to 24 % | edges | edges and one more | yes, one is enough |
| Lightsaber | 0.5 to 2.2 % | none, because it is small | layers | no |
| Eyes | below 2 %, estimated | none, because they are small | none | yes |

In the real app, brushed on by hand: smoke 10.7 % dry brush; one half of the helmet 4.3 %, the visible part of the cape with the blade 4.7 % and an eye 0.4 % one colour, because they are below the limit of 5 %.

**SC-002 is not met: 5 of 7.** The surface of the lightsaber is found as round, but areas below 5 % get one colour. The eyes are about as small, so no
limit for the size separates the two. "Show highlights" and one press give it layers.

These results are from the first limit of 5 %. Section 12 has the one in use now.

## 4. Where a highlight lies

**Decision**: one set of four maps for each picture, called relief: edge, raised, hollow, light. In pictures of a model they come from the shape. In others they come from light and dark, separately for each area.

From the shape, distances again times zoom:

- **Edge**: bend within 3, less 0.30 of the bend within 9, from 0.22 to 0.42. The second part keeps round fingertips free of a line. Undersides get about half.
- **Raised**: how far a place stands above its surroundings within 6 and 16, and its mean bend within 5.
- **Hollow**: how far it lies below them within 7 and 22.
- **Light**: from the upper left, the same in every picture.

From light and dark: the lightness of the area is stretched to its own range (2 % to 98 %). Raised and edge are the difference to soft copies with radius 6 and 16. The soft copies are
divided by the equally soft outline, so that the border of the area does not become an edge.

**Results**: thin lines on helmet and gloves, grain on the raised parts of smoke and fighter with free hollows. In the owner's area "Back" (plain render): layers clear, edges at the hem and collar, dry
brush weak on the smooth cloth, no false line at the outline.

**Alternatives**: finding edges in the drawn picture of a model: gives edges on the lit side only. A map for each highlight in the project files: more files that can be lost, though 38 ms are enough to work them out.

## 5. How the paint is drawn

**Decision**: one painter for all highlights, from below to above: shadow in hollows, base, layers as two darker and three lighter bands, dry brush as grain on raised parts and never in hollows, edges.
The grain comes from the place in the picture, not from chance, so it is the same every time (FR-018). An area without any highlight is drawn as today.

**Rationale**: both clients and all pictures use the same function in the core.

## 6. Time

| Work, 1300 × 1400 | Time |
| :---- | ---: |
| Read the saved shape | 16 to 26 ms |
| Relief from the shape, 15 threads | 38 ms |
| Paint all areas, one thread | 69 ms |
| Recognise the surface of every part | 30 to 40 ms |
| Relief of "Back" from light and dark, 728 × 474 | 20 ms |

The limits are 500 ms and 1 s (SC-004). The relief of the last opened picture is kept in memory, so switching needs only the painting. The app's picture is larger than the one measured; the painter
therefore works in several threads.

**Measured with the finished code** on the owner's Mac, release build, from the press to the picture in the window: 25 ms for a highlight on the large picture and 105 ms for the small pictures of a test shape, 21 ms and 78 ms for the owner's model. The largest picture (2400 × 2219) is painted in 17 ms.

## 7. Colours of the highlights

**Decision**: lightness above the base: layers 15 (as today), dry brush 20, edges 28. If the step before is lighter than that, for example because it was measured, the next one is at least 6 lighter than it, and more until the two can be told apart. A step less
than 5 (delta E, as today) from the one before is left out with a message.

**Rationale**: the values keep all three apart when combined, and edges the lightest (FR-007). A dark base such as black armour gets a clear line; the sketch used 45 there, which is brighter than most
painters start with. Each value stands in one place, for the owner to change after trying it.

**Alternatives**: the same colour for all highlights: combined ones could not be seen.

## 8. Colours before saving

**Decision**: before saving, the pictures use the wanted colours; after saving, those of the recipes, as today.

**Rationale**: searching recipes for each press takes too long, and today's picture already works this way.

## 9. Which part a small picture shows

**Decision**: a square, at least 240 pixels or 45 % of the area's longer side, where the highlight that shows least still shows most. The square is the same for all, so that they can be compared.

**Alternatives**: the whole area: edges vanish on a large cape. The middle: often the smoothest place.

## 10. Areas saved before

**Decision**: when an area without chosen steps is planned again, and neither outline, picture, surface nor a given share changed, it keeps the steps it has, with their "optional" marks. Suggestions are worked out for new areas and changed outlines.

**Rationale**: otherwise "Update these steps" after buying a paint would change the look of an old project (FR-022). The size alone does not count: it shifts when other areas are added.

## 11. Metallic and other special paints

**Finding**: today an area with such a paint can have no other step. The spec wants highlights to be possible there.

**Decision**: it starts with none, because it shines by itself, and all are reachable. A highlight is worked out from the paint's known colour. Without a known colour, the user gives one. For this,
`paint` may be combined with `colours` of the other steps; only `colours.base` still excludes it.

## 12. Whether an area is small

**Finding**: today the size is the share of all outlined areas together. The first area has all of it, so an eye that is outlined first is not small.

**Decision**: in a picture of a 3D model, an area is small if it covers less than 1.5 % of the model that the picture shows, divided by the square of the zoom. A share that was given wins. Other pictures keep today's rule. The share for
the plan and the scheme does not change.

The limit for models was 5 % at first. Then half of a helmet (4.3 %) and the visible cape (4.7 %) got one colour, so the owner chose 1.5 %. In other pictures it stays 5 %, about a belt or a face.

**Limit**: in an enlarged view the visible part of the model fills more of the picture than the whole model would, so an area can count as small up to about twice the limit.
