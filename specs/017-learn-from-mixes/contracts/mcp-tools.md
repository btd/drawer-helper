# Contract: MCP Tools

25 tools, none new. What is not named here stays.

`mix` is everywhere a list of 2 or 3 `{ "paint": { "vendor", "code" } or a name, "drops": 2 }`, the same as in `mix_try`.

## Changed

| Tool | Change |
| :---- | :---- |
| `swatch_measure` | A tile has `paint` or `mix`. In the result such a tile has `mix`, `colour`, `expected`, `delta_e`, `difference` in words, `fit` (`fits`, `alone`), and `not_measured`: its paints without a measured colour. `leave_out` and `painted` also take `{ "mix": […] }`. `sheet.empty` and `sheet.is_painted` can have mixes, and `input` has them in the form for saving |
| | The picture of the colours has expected and measured side by side for each mix, with its drops |
| `swatch_save` | The same inputs. In the result `mixes` with the saved ones, and `learned`: the paints whose strength changed. To undo: `swatch_remove`, or for a photo that was saved before, `swatch_save` with `before` from the result, which has the former input |
| `swatch_sheet` | New input `mixes`, a list of mixes. **Without `paints` and `mixes`**: the paints worth a swatch and the proposed mix. **Only `mixes`**: these, and their paints without a measured colour. **With `paints`**: exactly what is given. The result has `mixes`, and `added`: paints that got a box because of a mix, and `not_measured`: paints of the mixes without a measured colour and without a box |
| `swatch_list` | With a paint: `strength: { "drops": 1.6, "is": "stronger" }` (or `weaker`, `as_expected`) and `mixes`, each with `mix`, `colour`, `expected`, `delta_e`, `fit` and its photo. With a photo: its mixes, also in `input`. Without input: all mixes, and `project_mixes`: those in open steps, with `steps`, `measured`, `proposed` |
| `swatch_remove` | New input `mix`, instead of `paint`: only this mix of the photo |
| `swatch_restore` | Takes the new form of `removed` |
| All tools that return recipes | `measured: true` at a recipe whose colour is measured. In the text "(measured mix)" |

**Errors**, each with what to do: both `paint` and `mix`, or neither where one is needed; a mix of one paint; the same paint twice; more than 6 drops or 3 paints; paints of different series; a paint that cannot be mixed; a paint without any colour ("measure it first, it can be in the same photo"); on a sheet, a paint that is not owned.

**Texts**

- "2 drops Magic Blue + 1 drop Dead White: expected `#5D86B8`, measured `#4A74AC`. Darker and bluer than expected."
- `alone`: "No strength of these paints explains this colour. Check the paints and the drops with the user. If it is saved, only this recipe uses it."
- `swatch_list` with a paint: "Stronger in mixes than expected: a drop of Magic Blue counts as 1.6 drops."

## Instructions of the agent

In the server and in the skill `measure-swatches`:

- If the user says that a mix came out differently, offer to measure it. Do not ask for mixes on your own.
- Take the drops that were really mixed, not those of the recipe. Repeat them before saving: the program cannot notice exchanged drops.
- Show expected and measured, and save only after the user confirmed.
- The spot must be dry and cover the ground, and the paint not thinned.

## Parity

| Outcome | App | Tool | Test |
| :---- | :---- | :---- | :---- |
| Measure a mix | "Measure this mix", "A mix" | `swatch_measure` | Same colours and words |
| Save | "Save" | `swatch_save` | Same file |
| Undo saving | "Undo" | `swatch_remove`, or `swatch_save` with `before` | Same file |
| Mixes that the projects use | Third group of the sheet, "A mix" | `project_mixes` in `swatch_list` | Same mixes, same proposed one |
| A sheet without a choice | Page for the sheet | `swatch_sheet` | Same page, pixel by pixel |
| A sheet with chosen mixes | Press them | `mixes`, `paints` | Same page |
| Measure its photo | Open or drop it | `swatch_measure` | Same boxes |
| What was learned | Page of a paint | `swatch_list` | Same mixes, same word for the strength |
| Correct, remove, undo | Photo, button at the mix, "Undo" | `swatch_save`, `swatch_remove`, `swatch_restore` | Same file |
| Recipes | Everywhere | Every tool with recipes | Same for 20 colours |

Undo in the app restores the file exactly. `swatch_save` with `before` saves the former readings as a new save: the photo moves to the end of the file with the date of today. The files are the same if it was the last photo, saved on the same day.
