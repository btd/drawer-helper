# Data Model: Plan and Change Projects in the App

Builds on [feature 004](../004-save-paint-projects/data-model.md) and [feature 005](../005-desktop-painting-desk/data-model.md). `shelf.json`, `swatches.json` and
`desktop.json` keep their form.

## Files

```text
<data-dir>/projects/knight-2026-12-29/
├── project.json
├── undo.json        # new
└── pictures/
```

### Project (changed)

| Field | Change |
| :---- | :---- |
| `areas` | May be empty |

### ProjectStep (changed)

| Field | Rules |
| :---- | :---- |
| `declined` | New, optional. What the user was offered for this step after a change of the shelf and did not take |
| `declined.ingredients` | Paints with drops, as in `recipe`. Empty if the offer had no recipe |
| `declined.suggested` | Optional. The paint the offer advised to buy |

```json
"declined": { "ingredients": [ { "paint": { "vendor": "Vallejo", "code": "72.050", "name": "Wolf Grey" }, "drops": 1 } ] }
```

At least one of the two is given. It goes away when the step gets another recipe or is planned again.

### `undo.json` (new)

| Field | Rules |
| :---- | :---- |
| `version` | Required. Must be 1 |
| `after` | Required. Revision of the `project.json` that it belongs to |
| `project` | Required. The complete former content, as text, so that it is put back exactly |

Written with every change of an existing project, before `project.json`. It is ignored if `after` is not the current revision, or if it is damaged: then there is
nothing to take back. Deleting a project deletes it. `project_undo` needs no picture files, because copies stay while `undo.json` names them.

**Lifecycle of a project**: created without areas → areas added → changed, any number of times, each time with one step back → finished ⇄ reopened → deleted.

## Values in the core

### Colour by picture and point

`picture` and `at` (contracts/mcp-tools.md) are only an input. They become the colour that is read there; only this colour is saved. The core reads it, for app and agent.

### Outlining

| Value | Contents |
| :---- | :---- |
| `Canvas` | The picture reduced to 900 pixels, prepared once |
| `Mark` | Points as fractions of the picture, radius of the brush, add or take away |
| `Selection` | The canvas, the pixels chosen now, and those before each mark. Starts empty or with saved outlines. `mark`, `undo`, `outlines` |
| `Outline` | As in feature 003: corners as fractions. The only part that is saved |

A click is a mark with one point. A shape drawn by hand is an `Outline` that is added to the selection or taken away from it.

### Mix

| Field | Rules |
| :---- | :---- |
| `ingredients` | 1 to 3 different paints that are owned, mixable and have a colour; whole drops, at most 6 in total. Not reduced |
| `predicted` | Colour of the mix |
| `wanted` | Optional: a colour, a paint, or a step of a project |
| `delta_e`, `difference`, `verdict` | Only with `wanted` |
| `one_more` | For each paint of the mix: the colour with one more drop. Empty at 6 drops |

### ProjectEdit

The changes of `project_update` as one value: steps done or not, recipes, notes, name, finished, pictures added, changed or removed. Applying it gives the changed project and
a list of what was done, as values. The texts for agent and app are made from these.

### Offer

A `StepChange` of `replan` with `use_shelf`, with `declined: true` if the step already remembers the same offer.

## State of the app (never stored)

| Value | Rules |
| :---- | :---- |
| Place | New: new project, outline (new or existing area), step, mixing, shopping list, project settings, mix a colour, correct a paint |
| Outlining | Per project: picture, selection, name, the area as it was when opened. Kept while the app runs, also when another place is opened |
| Mixing | Where it was opened, the mix at the start, the mix now |
| Offers | For the open project and the current shelf. Dropped when either changes |
| Undo | Revision after the app's own last change. Gone when the project has another revision |
| Entered but not saved | Stays after a refused or failed change |
