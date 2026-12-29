# Research: Plan Paints from a Reference Picture

Numbers come from experiments on 2026-12-29 with computer-made colours, the real mixing model, the user's shelf
(38 mixable paints) and 100 catalogue paints. No real reference picture has been tested. All limits are starting
values, kept as named constants.

## 1. Finding shadow, base and highlight

**Decision**: work on lightness (CIELAB L, rounded to whole numbers) of all pixels in an area.

1. Split into 6 groups with exact one-dimensional k-means.
2. Drop groups with less than 8% of the pixels: lines, reflections, spill.
3. Split the rest into 3 groups. Each group's colour is its median per channel.
4. Merge neighbours closer than delta E00 5, the most similar first.

With three groups, the middle one is the base. With two, the larger one is the base and the other is the shadow or
highlight. With one, it is the base.

| Method | 192 areas with three known colours | 48 even areas | Smooth shading: largest change from 5% dirt |
| :---- | :---- | :---- | :---- |
| 3 groups only | 68 wrong | 0 wrong | 4.0, number of steps changed in 18 of 36 |
| 5 groups, then merge | 0 wrong, error up to 0.5 | 0 wrong | 5.6 |
| **6 groups, drop, then 3** | 0 wrong, error up to 0.8 | 0 wrong | **1.6** |

The three-colour cases had shares from 12% to 68%, noise, and 5% black, white or orange pixels. This meets FR-003 and
SC-002.

**Rejected**: fixed percentiles (depend on how large the highlight is); clustering in three dimensions (splits by hue
instead of light and needs random starts, against FR-018).

## 2. Areas with several colours

**Decision**: warn when at least 15% of the pixels are more than 18 from the area's median in the CIELAB a/b plane.

Dirt of 5% and 10% stays below. 20% orange, 20% white trim and halves in two hues are found. A cool shadow with warm
light on one material is not reported, as intended.

## 3. Render colours that paint cannot reach

The closest mix by delta E00 can have the wrong hue. On the user's shelf, a vivid violet (`#5C17A1`) gives the grey
`#35464E`.

**Decision**: if the closest mix for a measured or worked-out colour is not at least a near match, try the same colour with its chroma
times 0.85, 0.7, 0.55 and 0.4, and aim for the first with a near match. If none has one, keep the original colour and
its closest mix.

For 15 vivid colours, tested with steps of 0.1:

| | Closest mix | Less vivid, same hue |
| :---- | :---- | :---- |
| Mean hue difference | 16° | 3° |
| Largest hue difference | 80° | 11° |
| Mean lightness difference | 2.4 | 2.0 |

The violet becomes `#543C68`. Four coarser steps are used for speed (section 7), so implementation checks SC-009 again.

**Rejected**: correcting the light of the picture (nothing in a render has a known colour); making all colours
less vivid (changes colours that paint can reach).

## 4. Buying

**Decision**: a paint suggested for a measured or worked-out colour is optional. It must be a near match for the original
colour and closer to it by 1.5 than the mix. A paint is needed only when section 3 finds no near match. Then the original
colour and its less vivid versions are tried in this order, and the first one that a known paint comes near is used. If
none is, nothing is suggested. Given colours and paints keep the rules of feature 001. The existing search for the fewest paints runs on the needed ones; a paint bought anyway also
covers optional ones.

**Rationale**: the user follows the picture loosely, so missing a render colour is no reason to buy.

## 5. Sharing paints within an area

**Decision**: for each step, collect the best ratio of every paint set that has the same verdict as the closest offered
recipe and is at most 1.5 further away. Sets of 3 paints count only if they beat the best simpler recipe by 1.5
(constitution III). For each candidate of the base, pick the shadow and highlight candidates that add the fewest
paints. The result with the fewest paints wins, then the lowest total error, then paint codes. In a flat area, the
base keeps its own recommendation and only the optional steps adapt. A step without a usable mix keeps its own
recommendation; its paints still count as used by the area.

| Colours, user's shelf | Paints per area before | After | Best possible | Extra error per step |
| :---- | :---- | :---- | :---- | :---- |
| Muted | 4.9 | 4.1 | 4.0 | 0.10 |
| Vivid | 4.8 | 3.8 | 3.8 | 0.14 |

A margin of 1.0 saves less (4.3 and 4.0), 2.0 hardly more (4.1 and 3.6).

**Rejected**: checking every combination (slow with many candidates, saves at most 0.1 paints); sharing across areas
(one correction would change other areas, against SC-006).

## 6. Defaults without measurements

| Value | Setting | Reason |
| :---- | :---- | :---- |
| Small area | Share below 5% | About a belt or a face. The share is part of the planned areas; the agent gives it when only part of a miniature is planned |
| Worked-out shadow or highlight | Lightness 15 lower or higher, same hue; less vivid if the screen cannot show it | Three times the merge limit in lightness, so clearly visible |
| Hard to tell apart | Lightness of the planned base colours differs by less than 5 | Starting value. Named in groups, so that many areas do not give a long list of pairs |

## 7. Speed

Measured with 100 paints and 18 vivid colours, the slowest case: closest recipes 1.8 s; all less vivid versions, 6.2 s
with 7 levels and 2.8 s with 3; collecting candidates for sharing about 1 s. With 4 levels the search takes about 7 s in
total, estimated, within the 10 s of SC-003. Muted colours need 0.3 s. The user's shelf is far smaller.

## 8. Areas and outlines

**Decision**: an area is one or more polygons with points as fractions of the upright picture. Where areas overlap, a
pixel belongs to the last one, so a belt can lie on a cloak. An area needs at least 64 pixels of its own.

**Rationale**: rectangles do not fit a cloak. Section 1 tolerates outlines that are slightly off.

**Not tested**: how well an agent places polygons. The area picture shows mistakes, and the walk-through checks it.

## 9. Pictures

- **Area picture** (JPEG): the reference cropped to the areas, outlined and named, with a greyscale copy beside it, or
  below it if it is wider than high.
- **Plan picture** (PNG): on top, a bar in which each area has its share of the width in its planned base colour. Below,
  one row per area with a sphere per step in painting order, sized by share between a smallest and largest radius, and
  a small sphere with the picture colour. Greyscale copies of both.

The bar shows true proportions, because very small spheres would be unreadable (constitution I).

**Metallic paints**: their chart colours in the catalogue are nearly white (72.054 Dark Gunmetal is `#DADADA`), so
pictures and the contrast check do not use them. They use a measured colour or the colour in the picture.

No new dependency is needed.
