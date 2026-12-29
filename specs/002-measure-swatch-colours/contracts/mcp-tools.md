# Contract: MCP Tools for Swatches

Added to the tools of [feature 001](../../001-find-paint-recipe/contracts/mcp-tools.md). General rules, `Colour`,
`PaintRef` and `ResolvedPaint` are defined there. Field meanings are in [data-model.md](../data-model.md).

## `swatch_measure`

Measure paint tiles in a photo of painted swatches. Saves nothing.

```json
{
  "photo": "/Users/me/card-1.jpg",
  "references": [
    { "paint": { "vendor": "Vallejo", "code": "74.601" }, "area": [0.60, 0.65, 0.74, 0.70] }
  ],
  "tiles": [
    { "paint": { "vendor": "Vallejo", "code": "72.024" }, "area": [0.41, 0.49, 0.56, 0.55] },
    { "label": "top left, smudged", "area": [0.05, 0.43, 0.21, 0.47] }
  ]
}
```

- `area`: `[left, top, right, bottom]` as fractions of the upright photo.
- A reference has `paint`, or `colour` with optional `label` and `estimated`. It must be neutral.
- A tile is measured as `unsure` when it has no `paint`, one that fits several paints, or one that is in neither
  the catalogue nor the shelf. In the last case the text says how to add the paint.

**Result**

```json
{
  "photo": { "id": "9f2c…", "file": "card-1.jpg", "saved_before": false },
  "tiles": [
    { "outcome": "measured", "paint": {}, "colour": "#1B7197", "chart_delta_e": 17.3, "warnings": [] },
    { "outcome": "unsure", "label": "top left, smudged", "colour": "#569C2C", "matches": [], "warnings": [] }
  ],
  "warnings": ["The colour of 74.601 Grey is only known from its chart."]
}
```

- **Images**: the check picture (JPEG) with outlines and codes, then the colour sheet (PNG) with measured and
  chart colour per tile.
- **Text order**: reference used, ready to save, unsure, not measured with reasons, warnings, and that nothing is
  saved yet.
- If no tile can be measured, the call is a tool error with the reasons.

## `swatch_save`

Save confirmed readings from a photo. Input as for `swatch_measure`, with only the confirmed tiles.

**Result**: `{ "saved": [{ "before": {}, "after": {} }], "removed": [ResolvedPaint], "not_saved": [Tile result] }`

- Saving a photo again replaces everything saved from it. `removed` lists paints that lost their reading.
- `unsure` and `not_measured` tiles are not saved. If none can be saved, nothing changes and the call is a tool
  error.
- A paint with a hand-given colour gets its reading, and the text says that the hand-given colour still wins.
- The text names the number of paints updated and the three largest changes.

## `swatch_list`

List saved readings by paint or photo.

`{ "paint": PaintRef }`, `{ "photo": "9f2c" }` or `{}`. `photo` is an id, its first characters or a file name.

**Result**

```json
{
  "paints": [{ "paint": {}, "spread": 3.4,
    "readings": [{ "photo": "9f2c…", "file": "card-1.jpg", "added": "2026-12-29",
                   "colour": "#1B7197", "odd": false }] }],
  "photos": [{ "id": "9f2c…", "file": "card-1.jpg", "added": "2026-12-29", "readings": 18 }],
  "last_references": [{ "paint": { "vendor": "Vallejo", "code": "74.601" } }]
}
```

- With `photo`, the result also has `input`: the saved references and tiles in the form `swatch_save` takes, so
  that a correction can be sent without finding the tiles again.
- `last_references` are those of the last saved photo, without positions.
- Readings left out because of their reference are listed with a `message` instead of a `colour`.
- No readings is a normal, empty result that explains how to take a first photo.

## `swatch_remove`

Remove saved readings. `{ "photo": "9f2c", "paint": PaintRef }`; without `paint`, the whole photo.

**Result**: `{ "changed": [{ "before": {}, "after": {} }] }`

## Changes to existing tools

- `ResolvedPaint.colour_used` can be `photo`, and `photos` is new.
- `recipe_find` says "photo colour" for such paints. Its reminder reads "Based on chart or photo colours".
- `shelf_update` returns `also_changed`: how many other paints changed because this one is their reference.

## Errors

| Case | Message contains |
| :---- | :---- |
| Photo not found or unreadable | The path, and in WSL how to convert it for a Windows program |
| Format not supported | JPEG, PNG and WebP, and to export HEIC as JPEG |
| No reference | What can serve as one, and the last one used |
| Reference overexposed, too dark or not neutral | Which one and why |
| Reference paint without a colour | A request for `colour` instead |
| Area invalid or too small | Which one, and the correct form |
| Photo or reading to remove not found | The saved photos, or the paints in that photo |
| Several photos fit | Their ids, names and dates |
| Invalid `swatches.json` | File, entry and problem |
| Changed during an edit, or save failed | As in feature 001 |

## Parity list

| User action | Tool |
| :---- | :---- |
| Measure a card | `swatch_measure` |
| Save the measured colours | `swatch_save` |
| See how well a paint is known | `swatch_list` |
| Remove a reading or a photo | `swatch_remove` |
| Correct a reference paint | `shelf_update` |
| Correct a saved photo | `swatch_save` again |

The plugin skill `measure-swatches` uses these tools and `paint_search`.
