# Contract: MCP Tools

24 tools, two of them new. What is not named here stays.

## New: `paint_replacements`

"What to do without a paint that the user cannot get: a mix of owned paints, another paint of the same series, or a pure paint of the other maker. Saves nothing."

| Input | Meaning |
| :---- | :---- |
| `paint` | The paint, as everywhere |
| `projects` | Names. Left out: all unfinished ones. `[]`: only the colour of the paint |

| Result | Content |
| :---- | :---- |
| `steps` | Project, area or effect, step, wanted colour |
| `ways` | `way` (`mix`, `same_series`, `other_series`), recipe for each step or the paint with its code and the recipes of the steps that it does not fit, `difference` in words, delta E, the step where it differs most |
| `revisions` | For each project, for `project_update` |
| Image | One row for each way: wanted colour beside the offered one, paints and difference |

Nothing close: says so, with the best own mix and its difference as text. An owned paint: works, with the note that it is owned.

## New: `shelf_kinds`

"Kinds of paint the user does not use, such as speedpaints. Paints of these kinds are left out of search, recipes and advice."

| Input | Meaning |
| :---- | :---- |
| `off`, `on` | Types. Nothing given: only shows |

Result: for each type whether it is used, and how many owned paints it has. Error: the same type in both, or an unknown one, with the allowed values.

## Changed

| Tool | Change |
| :---- | :---- |
| `recipe_find`, `reference_plan`, `project_replan` | `alternatives` has up to three clearly different recipes. Each from one series. Advice to buy only from the series of the user |
| `mix_try`, `project_update` with `recipes` | Error for two series: "Magic Blue is Vallejo Game Color and Matt White is The Army Painter Warpaints Fanatic. Paints of different series are never mixed". Nothing saved. Without a range: what to set with `shelf_update` |
| `paint_search` | Leaves out kinds that are off; `left_out` with the number, and a sentence. New input `all_kinds: true` |
| `shelf_update` | New input `unavailable: true` or `false` |
| `shelf_list` | Names kinds that are off and paints that are unavailable |
| `project_update` | New input `replace: { "paint": …, "with": "mix" \| "same_series" \| "other_series" }`. The ways are worked out again, so the result names what was taken. Error if this way is not there, with those that are |
| `project_shopping` | `unavailable` at a paint |
| `project_undo` | Names replaced paints |
| all | Type `speedpaint` instead of `contrast` |

## Instructions of the agent

In the server and in the skills `plan-miniature`, `paint-project` and `add-paints`:

- Paints of different makers or series are never mixed. Do not suggest it.
- If the user cannot get a paint: mark it, call `paint_replacements`, show the image, name the own mix first.
- A second recipe is worth showing when the first does not look right. Do not list all of them without being asked.
- Do not suggest paints of a kind that is off.

## Parity

| Outcome | App | Tool | Test |
| :---- | :---- | :---- | :---- |
| Several ways to a colour | Press the colour | `recipe_find`, `reference_plan` | Same recipes |
| What to do without a paint | "Can't get it" | `paint_replacements` | Same ways |
| Take one | Press the tile | `project_update` with `replace` | Set in one, read in the other |
| Take it back | "Undo" | `project_undo` | As before |
| Mark, and take the mark back | "Can't get it" | `shelf_update` | Set in one, read in the other |
| Kinds | "Kinds I use" | `shelf_kinds` | Set in one, read in the other |
| See paints of a kind that is off | Press the line | `all_kinds` | Same paints |
| Warpaints on the shelf | Type, "Add" | `shelf_add` | Same entry |
