# Contract: MCP Tools for the Desktop Painting Desk

Everything not named here stays as in features 001 to 004.

## Changed

| Tool | Change |
| :---- | :---- |
| `paint_search` | Words also match the type, in English: "wash black" |
| `shelf_list`, `paint_search`, `recipe_find`, `project_open`, `reference_plan` | Each paint has `rough`. The text of a recipe says "rough colour" at such a paint |
| `swatch_measure` | New warning when most colours moved the same way: "13 of 18 colours are bluer than their chart. The reference (…) may have another colour than assumed. Compare a dry swatch with the image before saving" |
| `swatch_measure` | New image after the outlined photo: the same part of the photo in corrected colours. `photo` has `revision` if it was saved before |
| `swatch_save` | New input `revision`, required if the photo was saved before. If it is missing or old, nothing is saved, and the error says to look at the saved state with `swatch_list` first. The result has the new `revision` |
| `swatch_list` | With a photo, the result has its `revision`. Each reading has `rough` and `used`. The text says why a reading is not used: "not used: rough, and there is a better reading" |
| `swatch_remove` | The result has `removed`, in the form that `swatch_restore` takes, and the text says how to take it back |

## `swatch_restore` (new)

Put back readings that `swatch_remove` removed.

| Input | Meaning |
| :---- | :---- |
| `removed` | Required. Exactly as `swatch_remove` returned it |

**Result**: `changed` as in `swatch_remove`, and `not_restored` with paints that have a newer reading in that photo. Not read-only, not destructive,
idempotent.

**Errors**: a value that does not fit the form names the field. An unknown paint names it and points to `shelf_add`. In both cases nothing is saved.

## Parity

| Outcome in the app | Tool | Test |
| :---- | :---- | :---- |
| List projects | `project_list` | exists |
| Area with recipes, pictures, progress, notes, shelf changes | `project_open` | exists, plus `rough` |
| An added picture | `project_picture` | exists |
| Shelf and catalogue, by any words | `shelf_list`, `paint_search` | plus type |
| Add a paint, also an unknown one | `shelf_add` | exists |
| Remove a paint, take it back | `shelf_update` with `owned` | exists |
| Mix or buy | `recipe_find` with `paint` | exists, plus `rough` |
| Measure with warnings | `swatch_measure` | plus the new warning |
| The photo in corrected colours | `swatch_measure` | new image |
| Save measured colours | `swatch_save` | plus `revision` |
| Measurements of a paint; what was saved from a photo | `swatch_list` | plus `rough`, `used` |
| Remove a measurement | `swatch_remove` | plus `removed` |
| Take that back | `swatch_restore` | new |

A test runs each outcome through the app's functions and through the tool, and compares recipes, colours, progress and advice (SC-006).
