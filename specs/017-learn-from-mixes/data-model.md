# Data Model: Learn from Real Mixes

## swatches.json

One new optional list in a photo. Version stays 1. Files without mixes are as before.

```json
{
  "id": "…", "file": "palette.jpg", "added": "2027-01-03",
  "references": [ … ],
  "readings": [ … ],
  "mixes": [
    {"paints":[{"vendor":"Vallejo","code":"72.021","drops":2},{"vendor":"Vallejo","code":"72.001","drops":1}],"area":[0.41,0.3,0.5,0.38],"raw":[61.2,88.4,131.9]}
  ]
}
```

| Field | Rule |
| :---- | :---- |
| `readings`, `mixes` | Together at least one. `mixes` is left out if empty |
| `mixes[].paints` | 2 or 3 different paints that are known. In the order given |
| `drops` | Whole, at least 1, together at most 6 |
| `area`, `raw` | As in `readings` |

A broken rule is an error with the place in the file, as today. Not an error, but without effect until it is right again: a paint that cannot be mixed any more or has no colour.

Before saving it is also checked that the paints are of one series, can be mixed, and have a colour. A colour that is measured in the same photo is enough. A paint can be the neutral reference of the photo and also be in a mix.

Two mixes are **the same** if paints and proportions are the same: 2 and 2 drops are 1 and 1, in any order. Several places of the same mix in one photo are averaged, as tiles of a paint are.

**Removed** (what `swatch_remove` returns): also gets `mixes`, each with its `place`. Putting back follows the rules for readings: if the photo has the same mix again by now, it is left as it is.

**Undo of saving**: the result of saving (`SavedPhoto`) has `before`: the photo as it was saved before with its place in the list, or nothing. Undoing needs the revision after saving. If the photo has another one by now, nothing changes and the user is told.

## Learned

Worked out whenever paints are read. Part of a paint (`ResolvedPaint`), never saved.

| Field | Meaning |
| :---- | :---- |
| `strength` | How many drops one drop counts as. ¼ to 4 |
| `group` | The paints that it can be compared with. Missing if it is only in mixes that cannot be explained |
| `measured` | The mixes with this paint: proportions and colour |

Order of work: colours of paints from photos → colours of mixes with the same light → mixes that can be explained alone → groups → strengths.

## Mixer

| Parts of a mix | Result |
| :---- | :---- |
| One paint | Its colour, as today |
| The same as a measured mix | The measured colour |
| All in one group | Calculated with the strengths |
| Otherwise | Calculated with equal strengths, as today |

## MixReading

What both clients show of a saved mix.

| Field | Meaning |
| :---- | :---- |
| `ingredients` | Paints with drops |
| `colour`, or why there is none | Corrected with the light of today |
| `expected` | With equal strengths |
| `photo`, `file`, `added`, `rough`, `used` | As for a reading of a paint |
| `strength` of a paint in words | `stronger`, `weaker`, `as_expected`, with the limits of research.md section 6. Both clients use the same |
| `fit` | `fits`, `alone` (no strength explains it), `apart` (far from what the others teach) |

## Tile (measured, not saved)

`paint` or `mix`. For a mix: `expected`, `delta_e`, `difference` in words, `fit`, and the paints without a measured colour. A mix does not count for the hint that the reference has another colour (`drift`).

## SwatchSheet

| Field | Rule |
| :---- | :---- |
| `paints` | As today, can be empty if there are mixes |
| `mixes` | Each once, paints owned and mixable with each other. After the paints, 32 boxes on a page together. A page with mixes ends earlier if its code would have more than 230 letters, because photos do not show a longer one clearly enough: 10 mixes of three different paints, more if the mixes share paints |

**ProjectMix**, what is offered: each recipe of two or more paints that an open step uses and whose paints are all owned. With its steps, whether it is measured, and how far its colour is from the step that it fits best. In the order of the projects. The **proposed** one is the nearest that is not measured; if equal, the first.

## SheetCode, version 2

Only for pages with mixes.

```text
PH2:2/2-3.1-2/1-1.1-3:VALLEJO:74.601+2.019+01+21
```

| Part | Rule |
| :---- | :---- |
| `2/…` | How many of the paints have a box, then each mix. Separated by `/` |
| `2-3.1-2` | 2 drops of paint 3 and 1 drop of paint 2 |
| Rest | As in version 1: the primer, which is number 0, the paints with a box, then other paints of the mixes |

Version 1 is read as before. A number without a paint, or drops against the rules, is a damaged code.
