# Data Model: Measure Paint Colours from Swatch Photos

Builds on [feature 001](../001-find-paint-recipe/data-model.md). `Colour` and paint identity are defined there.

## Area

`[left, top, right, bottom]`, fractions of the upright photo.

| Rule |
| :---- |
| Each value is from 0 to 1, left < right, top < bottom |
| The inner part used for sampling must be at least 8 × 8 pixels. Checked only when a photo is measured or saved, because it needs the photo |

## Swatches file (`<data-dir>/swatches.json`)

```json
{
  "version": 1,
  "photos": [
    {
      "id": "9f2c…",
      "file": "card-1.jpg",
      "added": "2026-12-29",
      "references": [
        { "paint": { "vendor": "Vallejo", "code": "74.601" },
          "area": [0.60, 0.65, 0.74, 0.70], "raw": [139.2, 140.1, 139.0] },
        { "colour": "#F0F0F0", "label": "paper", "estimated": true,
          "area": [0.1, 0.1, 0.2, 0.2], "raw": [160.0, 160.5, 158.9] }
      ],
      "readings": [
        { "vendor": "Vallejo", "code": "72.021",
          "area": [0.41, 0.49, 0.56, 0.55], "raw": [16.1, 80.3, 104.2] }
      ]
    }
  ]
}
```

### SwatchesFile

| Field | Rules |
| :---- | :---- |
| `version` | Required. Must be 1 |
| `photos` | Required, may be empty |

### Photo

| Field | Rules |
| :---- | :---- |
| `id` | Required, unique. SHA-256 of the file content, lower-case hex |
| `file` | Required. File name without folder |
| `added` | Required. Local date of saving, `YYYY-MM-DD` |
| `references` | Required, at least one |
| `readings` | Required, at least one |

### Reference

| Field | Rules |
| :---- | :---- |
| `paint` or `colour` | Exactly one. `paint` has `vendor` and `code` |
| `label` | Optional, only with `colour`: what it is |
| `estimated` | Optional, only with `colour`. Default `false` |
| `area` | Required, see Area |
| `raw` | Required. Uncorrected sRGB, three numbers from 0 to 255, one decimal |

The true colour must be neutral: CIELAB chroma at most 10. This is checked when a photo is measured or saved. If a
later change makes a reference colourless or not neutral, readings that use it are left out and named in
`swatch_list`.

**True colour of a paint reference**, first that applies:

1. its hand-given measured colour,
2. its colour from photos in which every reference has a `colour` or a paint with a hand-given colour,
3. its chart colour.

### Reading

| Field | Rules |
| :---- | :---- |
| `vendor`, `code` | Required. A known paint, but not one used as reference in the same photo |
| `area`, `raw` | As for a reference |

The same paint may appear several times in one photo.

Unknown fields and invalid values are errors naming the file, the photo and the entry.

**Lifecycle of a photo**: measured (not stored) → saved → saved again (everything from it is replaced) →
removed. Removing the last reading of a photo removes the photo.

## Calculated values (never stored)

| Value | Rule |
| :---- | :---- |
| Corrected reading | `raw` divided by the light at its position, see research.md section 1 |
| Photo colour of a paint | Median per CIELAB channel over photos; tiles in one photo are averaged first |
| Spread | Largest delta E00 between a reading and the photo colour |
| Odd reading | More than 10 from the photo colour |

## Changes to `ResolvedPaint`

| Field | Rules |
| :---- | :---- |
| `measured_colour` | Hand-given value if set, otherwise the photo colour |
| `colour_used` | `chart`, `measured` (hand-given) or `photo` (new) |
| `photos` | New. Number of photos with a usable reading; 0 if none |

A recipe result is `measured` only when all its paints use a hand-given colour. With photo colours it stays
`estimated`, so purchase advice keeps its reminder (FR-024).

## Tile result

| Field | Values |
| :---- | :---- |
| `outcome` | `measured`, `unsure` (paint not settled; `matches` lists candidates) or `not_measured` (with `message`) |
| `paint` | The resolved paint; empty when `unsure` |
| `colour` | Corrected colour, for `measured` and `unsure` |
| `chart_delta_e` | Distance to the chart colour, if there is one |
| `warnings` | `uneven`, `special_finish` (metallic, wash, ink, varnish, effect, contrast, fluorescent) |
