# Contract: MCP Tools for Projects

Field rules are in [data-model.md](../data-model.md). Every result that shows one project includes its `revision`; every change of a
project needs the latest one.

**Names**: `project` is found by its name, ignoring case. If none is equal, a single project whose name contains the text is used.
Otherwise the error lists the possible ones.

## `reference_plan` (changed)

```json
{
  "pictures": [
    { "label": "front", "file": "/Users/me/knight-front.png" },
    { "label": "back", "file": "/Users/me/knight-back.png" }
  ],
  "areas": [
    { "name": "face", "picture": "front", "share": 0.03, "outlines": [[[0.45, 0.18], [0.54, 0.18], [0.5, 0.27]]] },
    { "name": "cloak", "picture": "back", "share": 0.5, "surface": "textured", "outlines": [[[0.2, 0.3], [0.8, 0.3], [0.5, 0.9]]] }
  ]
}
```

A request with `picture` works as before. New in the result: `picture` in each area. Images: one area picture per picture used, then
the plan picture. With several pictures, the text names the picture of each area and says that contrast between them is less
certain. An area without a valid `picture` goes to `not_planned`, with the labels to choose from.

## `project_save`

Plan and save a new project.

| Input | Meaning |
| :---- | :---- |
| `name` | Required |
| `picture` or `pictures`, `areas` | As for `reference_plan` |
| `recipes` | Optional. `OwnRecipe` list: alternatives or own recipes the user chose |
| `note` | Optional |
| `replace` | Optional. Revision of the project with this name to replace completely, with notes, progress and pictures |
| `lose_done` | Needed with `replace` if that project has done steps |

**Result**: `name`, `revision`, `progress`, `next`, `shopping_list`, `same_pictures`, and in `areas` only the recipe of each step, so that
the agent can compare it with the planned one. No images. The text is short: name, number of areas and steps, paints to buy, and pictures kept once
under another label. If an area cannot be planned, nothing is saved.

## `project_list`

No input. **Result**: `projects` (name, finished, done and total steps, changed, number of pictures), unfinished first, then last changed
first; `damaged` (file and problem). Empty: how to plan and save one.

## `project_open`

| Input | Meaning |
| :---- | :---- |
| `project` | Required |
| `next` | Optional. `true`: only the next step |

```json
{
  "name": "Knight", "revision": "3fa91c0b77de", "finished": false, "note": "…",
  "progress": { "done": 5, "total": 14, "optional_done": 0 },
  "next": { "area": "cloak", "step": "base", "optional_before": [], "then": { "area": "cloak", "step": "highlight" } },
  "shelf_changes": [ { "area": "boots", "step": "shadow", "change": "paint_missing", "paints": [], "delta_e": null } ],
  "areas": [ { "name": "cloak", "picture": "front", "note": "…",
               "steps": [ { "step": "shadow", "done": true, "recipe_from": "tool", "recommended": {} } ] } ],
  "shopping_list": { "needed": [], "optional": [] },
  "take_from_shelf": { "needed": [], "optional": [] },
  "alike": [],
  "pictures": [ { "label": "front", "kind": "reference", "added": "2026-12-29", "areas": ["cloak"], "problem": null } ]
}
```

- Areas and steps have the fields of `reference_plan`, plus those shown.
- **Images**: the plan picture, then one area picture per picture used. With `next`: both for that area alone.
- **Text order**: as in the spec, "What the user sees". With `next`: the step, its recipe, open optional steps before it, and what follows.
- A picture copy that is missing or damaged is named in `pictures`; everything else is shown.
- If only optional steps are open, `next` is null and they are named. If nothing is open, the text suggests marking the project as finished.

## `project_replan`

Change the plan of a project. Only the named areas change; done steps stay.

| Input | Meaning |
| :---- | :---- |
| `project`, `revision` | Required |
| `areas` | Optional. `AreaChange` list |
| `pictures` | Optional. New `PictureInput`s for these areas |
| `remove_areas` | Optional. Names |
| `lose_done` | Needed if a removed area has done steps |
| `order` | Optional. All area names in their new order |
| `use_shelf` | Optional. `true`: plan all areas with open steps again with today's shelf |
| `preview` | Optional. `true`: show the changes, save nothing |

At least one of `areas`, `remove_areas`, `order` and `use_shelf` is needed.

**Result**: as `project_open`, plus `changes`: area, step, and the recipe before and after, or that it was added, removed or kept because it is
done. The text starts with these changes and says whether they were saved. The images are those of `project_open`.

## `project_update`

Mark steps, choose recipes, and change notes, name, pictures or status. All changes of one call are saved together or not at all. Planned colours do not change.

| Input | Meaning |
| :---- | :---- |
| `project`, `revision` | Required |
| `done`, `not_done` | Optional. `StepRef` lists |
| `recipes` | Optional. `OwnRecipe` list. For a done step, it records what was used |
| `notes` | Optional. List of `text` with optional `area`. Replaces the note; empty text removes it |
| `rename` | Optional. New name |
| `finished` | Optional. `true` or `false` |
| `add_pictures` | Optional. `PictureInput` list |
| `change_pictures` | Optional. `label` with `new_label` or `kind` |
| `remove_pictures` | Optional. Labels |

**Result**: what changed, progress, next step and `revision`. No images. A step can be marked as done even if its paints are not
owned; the result names them. A picture that is already there is named and not added again.

## `project_picture`

`project` and `picture` (label). **Result**: the picture, with label, kind and date.

Without `picture`: the overview, one image with every picture that has areas, painted, and shadow, base and highlight of every area. **Result**: `pictures`
with the areas `painted` in each, `areas`, `colour_not_known`, and `not_shown` for pictures that cannot be opened.

`painted`: optional. With `true`, the areas in the picture have their planned colours over a grey copy of it, so that light and shadow stay. **Result**: also
`painted`, the areas that are shown, and `colour_not_known`, those without a known colour.

## `project_shopping`

`projects`: optional names. Without it: all unfinished ones. **Result**: `needed` and `optional`; `not_read` for damaged projects. The text says when nothing is needed.

## `project_delete`

`project` and `revision`. **Result**: name, number of deleted pictures, and files that were left because the program did not put them there. The description
tells the agent to ask the user first.

## Errors

| Case | Message contains |
| :---- | :---- |
| No project matches, or several do | The possible names |
| Name already used | Its progress, and how to replace it or to choose another name |
| Revision missing or old | That nothing was changed, and to open the project again |
| Done steps would be lost | Which ones, and `lose_done` after asking the user |
| Unknown area, step or label | Those that exist |
| Own recipe breaks a rule | Which rule. For a paint not owned: `shelf_add`. For more drops: use a note |
| Picture in use cannot be removed | The areas measured in it, and how to change them |
| Label used twice, or another picture with the same label | To choose another label |
| Project file damaged | The file and the problem; nothing was changed |
| All areas would be removed | To delete the project instead |
| Saving failed | That the previous state is intact |
| Problems with areas or pictures | As for `reference_plan` |

## Parity list

| User action | Tool |
| :---- | :---- |
| Plan from several pictures | `reference_plan` |
| Save a plan | `project_save` |
| List projects | `project_list` |
| Open a project; ask what is next | `project_open` |
| Change the plan; update it to today's shelf | `project_replan` |
| Mark steps; choose or record a recipe; notes; rename; finish or reopen | `project_update` |
| Add, relabel or remove a picture | `project_update` |
| Look at a picture | `project_picture` |
| See what to buy for all projects | `project_shopping` |
| Delete a project | `project_delete` |

The plugin gets a new skill `paint-project` for all of this, and `plan-miniature` learns to use several pictures and to offer saving. There is no
desktop interface in this feature.
