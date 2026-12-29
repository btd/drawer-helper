# Data Model: Desktop Painting Desk

Builds on features [001](../001-find-paint-recipe/data-model.md), [002](../002-measure-swatch-colours/data-model.md) and
[004](../004-save-paint-projects/data-model.md). `shelf.json`, `swatches.json` and `project.json` keep their form.

## App memory (`<data-dir>/desktop.json`)

```json
{
  "version": 1,
  "language": "ru",
  "project": "knight-2026-12-29",
  "window": { "x": 80, "y": 60, "width": 1440, "height": 900, "maximised": false }
}
```

| Field | Rules |
| :---- | :---- |
| `version` | Required. Must be 1 |
| `language` | Optional. Only if the user chose one; otherwise the system decides |
| `project` | Optional. Folder of the project opened last. It does not change when a project is renamed. If it is gone, the list is shown |
| `window` | Optional. Ignored if it is not on any connected screen |

It is written when one of the values changes. Before writing, the file is read again and only the changed value is replaced, so
that two windows do not undo each other's changes. If the file is damaged, the app starts with
defaults, says so with the file and the problem, and replaces it only when the user next changes something.

## Changes to calculated values

| Value | Change |
| :---- | :---- |
| `ResolvedPaint.rough` | New. `true` if the colour used comes only from rough readings |
| `PhotoReading.rough`, `.used` | New. Whether the reading is rough, and whether it counts for the colour |
| Photo colour of a paint | Median of the readings that are not rough; only if there are none, of the rough ones |
| Spread, odd reading | Only from readings that are used |

## Values in place of texts

| Value | Contents |
| :---- | :---- |
| `Difference` | Up to three parts, largest first, each with a strength (slightly, plain, much) and a direction (lighter, darker, more colourful, duller, or one of seven hues) |
| `MeasureWarning` | Other colour profile, chart-only reference, estimated reference, uneven light, single reference, `Drift` with its direction |
| `TileProblem` | Why a tile was not measured or not settled: too bright, too dark, outside the photo, unknown paint, several paints, the same paint twice |
| `ReadingProblem` | Why a saved reading cannot be used: its reference is unknown, has no colour, or depends on itself |
| `PictureProblem` | Cannot be opened, not a supported format, cannot be read, too small, too bright, too dark, not neutral, copy changed or missing |
| `Missing` | Manufacturer, code, name, type, chart colour |
| `DataError` | As today, with the kind of request problem as a value: no match, several matches, changed elsewhere, nothing to save |

Every value has its English text (`Display`), equal to today's.

These are values already and only need their texts in the app: `Advice`, `Verdict`, `Step`, `PictureKind`, `PlanWarning`, `ShelfChange`, `TileWarning` and
`ProductType`. `PictureState.problem` becomes a `PictureProblem`. If the code has further cases, they are added to the value they belong to.

## Removed readings

What `remove_readings` returns and `restore_readings` takes: the photo with `id`, `file`, `added` and `references`, and the removed `readings`, in the form of
`swatches.json`, with the place of each. Restoring adds them to the photo, or adds the photo again. A paint that has a new reading in the same photo by then
is left as it is and named.

## State of the app (never stored)

| Value | Rules |
| :---- | :---- |
| Place | Projects, project, shelf (with an optional paint), refine |
| Chosen area | By name. After a change elsewhere it stays if the name still exists, otherwise the first area |
| Shown picture | The picture of the chosen area, until the user picks another one |
| Search text, "only for" | Kept while the app runs |
| Undo | The last removal, until the next change or until the place is left |
| Refining | Photo → neutral area chosen → tiles measured → saved. Each tile: area, paint or none yet, confirmed or not |

**Refining a photo that was saved before** starts with its saved neutral areas and tiles, all confirmed.
