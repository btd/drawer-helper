# Research: When No Paint Comes Close

**Date**: 2027-01-01. Measured on a copy of the owner's data: 38 owned paints that can be mixed, 177,897 recipes, 203 paints to buy of Game Color and Warpaints Fanatic. Sources: [data], [code], [decision].

## 1. Shadows that are worked out

**Today** [code]: lightness 15 lower, a and b unchanged, limited to what a screen can show.

Shadows of the 110 matte Game Color paints, and how many the shelf reaches [data]:

| Rule | Within 2 | Within 5 | Only after the less vivid versions | Never | Chroma kept |
|---|---|---|---|---|---|
| Today | 51 | 72 | 36 | 2 | 95 % |
| **Chroma × (L' + 16) / (L + 16)** | 59 | 94 | 16 | 0 | 75 % |
| Same surface in less light (XYZ scaled) | 60 | 95 | 15 | 0 | 73 % |
| Chroma × L' / L | 78 | 106 | 4 | 0 | 64 % |

**Decision**: the second rule. It is how CIELAB changes for the same surface in less light, except for very dark colours, and it keeps the hue exactly, as FR-008 asks.

**Alternatives**: the last rule reaches more, but dark shadows get nearly grey: the shadow of the owner's purple becomes `#181224` instead of `#190E33`. The less vivid versions that exist already cover most of the rest.

**Target of SC-003**: at least 90 of 110 within 5, 72 before.

The shadow of the owner's project stays out of reach with every rule but the last: 10.0 instead of 12.9.

## 2. The measure for large differences

For the saved shadow `#130747` [data]:

| Measure | Owned, closest first | To buy, closest first |
|---|---|---|
| CIEDE2000 | Hexed Lichen, Royal Purple, Night Blue | Triumphant Navy, Imperial Blue |
| Oklab | Night Blue, Midnight Purple, Royal Purple | Triumphant Navy, Imperial Blue |
| **Oklab, a and b doubled** | Royal Purple, Hexed Lichen, Night Blue | Triumphant Navy, Imperial Blue |
| HyAB | Hexed Lichen, Royal Purple, Night Blue | Diabolic Plum, Alien Purple |

**Decision**: Oklab with a and b doubled, times 100. Plain Oklab puts Night Blue first here, but it ignores hue in dark colours: for the dark green `#003010` it takes Night Blue before every green. Doubled, it takes Dark Green, and for the dark brown `#301000` Charred Brown.

The eye of the owner prefers Night Blue for the saved shadow. This measure puts it third, so "Closest in darkness" has to offer it. For the new shadow `#190E33` the measure puts Night Blue first.

CIEDE2000 stays for everything within 5, and decides whether a colour is reached.

## 3. Which compromises

**Decision** [data, decision], all values in one place:

| Value | Setting | Why |
|---|---|---|
| Hue | At most 30° from the wanted one, if both have a chroma of at least 6 | Night Blue is 25° away. Greys have no hue |
| Another paint in the mix | Only if it brings 4 more, in the value that is compared | With 1.5, darkness is won by 2 Night Blue + 1 Black + 1 Midnight Purple. In a compromise, simple is better |
| Distance of the second and third way | At most 1.25 times that of the closest | Otherwise light paints win as "most vivid" |
| Shown as closest in darkness | At least 2 closer in lightness than the first way | Otherwise it looks the same |
| Shown as most vivid | At least 3 closer in chroma, and only if the first way is duller than wanted | As above |

"Most vivid" takes the chroma that is closest to the wanted one, so it never gets more vivid than needed for its own sake.

Result for the saved shadow: Royal Purple, Night Blue, Hexed Lichen, each pure. These are the three tiles of the sketch. For 21 test colours that are not reached: 5 have one way, 6 have two, 10 have three.

If no owned recipe has the hue, the closest one without this rule is shown alone.

**Time**: 4 ms for each colour on top of walking through all recipes once.

## 4. Which paints to buy

**Decision**: the closest of each of the two series, if it is at least 1 closer than every way that is shown, in the measure of section 2.

| Colour | Closest own | To buy |
|---|---|---|
| Saved shadow `#130747` | 15.6 | Triumphant Navy 12.3, Imperial Blue 14.3 |
| New shadow `#190E33` | 11.4 Night Blue | None: Imperial Blue 10.5 is 0.9 closer |
| Base `#3B276C` | 9.4 Hexed Lichen | None: Ultramarine Blue 8.7 is 0.7 closer |

**Effect**: when the owner's area is planned again, its shadow recommends Night Blue and no purchase. Less than 1 says nothing, as catalogue colours are off by more.

**Alternative**: no least difference. Then nearly every such colour suggests a purchase, also where the eye would see none.

## 5. A paint to buy for a mix

The closest with one paint to buy of Game Color [data]. Distances in the measure of section 2:

| Colour | Own | Pure | With one owned paint | With two |
|---|---|---|---|---|
| Saved shadow `#130747` | 15.6 | 14.3 | 14.3 | 14.4 |
| `#00FF40` | 22.7 | 31.8 | 18.2: 2 Bile Green, 1 Jade Green | 17.2 |
| `#301000` | 9.6 | 13.2 | 7.2: 3 Scarlet Red, 3 Black | 7.4 |
| `#FFFF00` | 15.0 | 12.4 | 9.2: 1 Bile Green, 1 Dead White | 9.1 |
| Pure Red `#B90119` | 6.9 | 6.9 | 3.0: 2 Bloody Red, 1 Gory Red | 3.1 |

Of 21 colours that are not reached, one owned paint brings at least 1 for 17, and at least 4 for 10. A second owned paint brings 1 or more for few of them, and takes 45 ms instead of 1 ms for each colour.

**Decision**: one owned paint. The mix is shown instead of the pure paint if it is at least 2 closer. Less than for a compromise (4), because such a mix never has more than two paints. Warpaints stays pure, because series are not mixed. The hue rule of section 3 holds for these mixes too.

## 6. What is saved

**Decision**: one optional field, the mix that waits for a paint. Without it, the step would use the paint pure once it is bought. The ways are the recipe and the alternatives of a step, as today. Their names follow from the colours, so both clients and old projects get them. Paints to buy are worked out for each look, so they follow the shelf and "Can't get it" at once [code: a step is already worked out with today's shelf when it is shown].

**Taking a paint to buy** uses what "Can't get it" added: the step waits for the paint, it is on the list, and planning again keeps it [code: `wait_for`, `keep_paint`].

## 7. Measured or not, and worth a swatch

- Each paint knows already where its colour is from [code: `colour_used`]. The app shows only "Rough colour" today, the agent says "chart colour".
- Worth a swatch: owned paints with a catalogue colour in the recipe in use of an open step, in projects that are not finished. For the owner: Night Blue, Black, Dead White [data]. Alternatives do not count, otherwise Electric Blue and others join.
