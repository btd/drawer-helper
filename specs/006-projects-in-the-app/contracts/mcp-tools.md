# Contract: MCP Tools for Projects in the App

Everything not named here stays as in features 001 to 005.

## `mix_try` (new)

See what a mix of owned paints gives. Saves nothing.

```json
{ "ingredients": [ { "paint": { "code": "72.015" }, "drops": 3 }, { "paint": { "code": "72.001" }, "drops": 1 } ],
  "wanted": { "project": "Knight", "area": "cloak", "step": "base" } }
```

| Input | Meaning |
| :---- | :---- |
| `ingredients` | Required. As in `recipes` of `project_update` |
| `wanted` | Optional. Exactly one of `colour`, `paint`, or `project` with `area` and `step` |

**Result**: `predicted`; with `wanted` also `delta_e`, `difference` and `verdict`; `one_more_drop`: for each paint of the mix its name, the predicted colour and, with `wanted`, the
same three values. The drops are taken as given; the text says if the same mix is possible with fewer. **Image**: the mix, beside the wanted colour if there is one, and
below it the mixes with one more drop. Read-only.

**Errors**: those of an own recipe in `project_update`, with the same words. More than 6 drops or 3 paints: the limit.

## `project_undo` (new)

Take back the last change of a project. Called again, it brings the change back.

| Input | Meaning |
| :---- | :---- |
| `project`, `revision` | Required |

**Result**: as `project_update`: what is different now, progress, next step and `revision`. No images.

| Error | Message contains |
| :---- | :---- |
| Old revision | As for all changes |
| Nothing to take back | That only the last change through the program can be taken back |
| The former name is used by another project now | That name; nothing was changed |

Deleting cannot be taken back.

## Changed

| Tool | Change |
| :---- | :---- |
| `project_save` | `areas` may be missing or empty if there is at least one picture. The text then says how to add areas |
| `project_open`, `project_list` | A project without areas: "no areas yet". No plan picture; the pictures of the project instead, so that the agent can outline |
| `project_replan` | `remove_areas` may name all areas |
| `project_replan` | New input `rename_areas`: list of `name` and `new_name`. Recipes, notes and progress stay. Until now an area could not be renamed |
| `project_replan` | New input `keep`: `true` with `use_shelf`: the user saw the changes and keeps the recipes. Saves only that. Not together with other changes |
| `project_replan` | Each entry of `changes` has `declined`: the user already kept the recipe instead of this one. The text puts them last |
| `project_save` with `replace`, `project_replan`, `project_update` | The text ends with how to take the change back |
| `project_delete` | Also deletes `undo.json`. The description says that it cannot be taken back |

## Parity

| Outcome | App | Tool | Test |
| :---- | :---- | :---- | :---- |
| Create a project from pictures | New project | `project_save` | new: without areas |
| Add an area, correct outline, name, surface, colours | Outline, edit area | `project_replan` | new |
| Colour from another picture or a paint | Edit area, step | `project_replan` with `colours` or `paint` | new |
| Remove areas, change their order | Edit area, project settings | `project_replan` | new: the last one |
| Mark steps, notes, name, finished, pictures | Area, project settings | `project_update` | new |
| Choose a ready recipe, use an own mix | Step, mixing | `project_update` | new |
| Colour of a mix, one more drop | Mixing | `mix_try` | new |
| Changes for today's shelf: see, take, keep | Project | `project_replan` | new: `keep` |
| Take back the last change | Undo | `project_undo` | new |
| Delete a project | Project settings | `project_delete` | new |
| Shopping list | Shopping list | `project_shopping` | new |
| Recipes for any colour | Mix a colour | `recipe_find` | new: colour |
| Correct a paint, colour by hand | Paint, correct | `shelf_update` | new |
| Brightness of areas | Black and white | `project_open` | same `alike` |

A test does each outcome once through the app's functions and once through the tool, on two copies of the same data, and compares the saved files without `changed` and
`created`.
