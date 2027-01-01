---
name: paint-project
description: Save a paint plan as a project and paint from it over several sessions. Use when the user says "save this as Knight", "open the knight", "what's next on the knight?", "the cloak shadow is done", "I used 2 drops of black instead", wants to change a saved plan, wants rust, mud, chipped paint, blood or a glaze on it, take back a change, add photos to it, or asks what to buy for all projects, or cannot get a paint ("72.052 is sold out"). For the first plan from a picture, use plan-miniature.
---

# Paint from a saved project

The program keeps the plan, the recipes, the pictures and what is done. Do not rely on memory for them: open the
project. Never estimate a colour yourself.

**Find the project** by what the user calls it: "the knight" is `project: "knight"`. If several fit, the error lists
them; ask which. If you do not know the names, call `project_list`.

**Revision**: every change needs the `revision` of the last result for this project. If you have none in this
conversation, open the project first. If the project changed in between, open it again, check that the change still
makes sense, and repeat it.

## Save a plan

Save only when the user asks for it or agrees. Send the same complete request as for the last `reference_plan`, with a
name. If the user chose an alternative or another recipe while planning, give it in `recipes`.

- Compare the saved recipes in the result with the ones you showed. Name every difference; the shelf may have changed.
- Show the scheme on the miniature, see below.
- Then a few lines: the name, areas and steps, and what is still to buy.
- If the name is taken, say how far that project is and ask: another name, or replace it. Replacing loses its notes,
  progress and added pictures. Use `replace` only after a yes, and `lose_done` only if the user agreed to lose the done
  steps that the error names.

**Without areas**: "start a project with this picture, areas later" is `project_save` with `pictures` and no `areas`. The
user can outline the areas in the app, or you add them later with `project_replan`. When you open such a project, show its
pictures and offer to outline the areas.

The user may change the same project in the app at any time. Areas, recipes and notes that you did not write are theirs:
use them as they are.

## At the painting desk

| The user says | Do |
| :---- | :---- |
| "What's next on the knight?" | `project_open` with `next: true`. Show both pictures, the recipe and what follows. Nothing else |
| "Open the knight" | `project_open`. Show the pictures and the order below |
| "The cloak shadow is done" | `project_update` with `done`. Without `step`, the whole area. Answer in one line: what was marked, what is next |
| "No, not yet" | `not_done` |
| "I used 2 drops of 72.015 and 1 of 72.021" | `recipes` with these ingredients. Say the predicted colour. Mark the step as done only if they painted it |
| "Take the second alternative" | `recipes` with the paints and drops of that alternative |
| "I added a drop of water to the cloak" | `notes` |
| "What would 3 drops of 72.015 and 1 of white give?" | `mix_try` with the project, area and step to compare with. It saves nothing. `recipes` saves the mix if they want it |
| "Take that back" | `project_undo`, see below |
| "It's finished", "I want to go on with it" | `finished` true or false |

When all steps are done, offer once to mark the project as finished.

**Order when opening**: the pictures; what changed on the shelf, if anything; progress and the next step with its
recipe; the areas with done, open and optional steps; what to buy and what to take from the shelf; other pictures in one
line. Keep it short, and never urge the user to buy optional paints.

## When the shelf changed

Saved recipes never change by themselves. If the result names steps whose paints are missing, bought or measured
differently, tell the user and offer to update. "Update it" always means the steps below, never switching to a saved
alternative: an alternative counts as the user's own choice, and later updates keep it.

1. Call `project_replan` with `use_shelf: true` and `preview: true`. Show what would change. Nothing is saved yet.
2. After a yes, call it again without `preview`.
3. If they want to keep the recipes, call it with `use_shelf: true` and `keep: true`. That is saved, and the same changes are
   not offered again. Do not raise changes that are marked as `declined`, unless the user asks.

Done steps always stay as they are.

## Show the scheme on the miniature

`project_picture` without `picture` shows the overview: all pictures with areas, painted over grey like primer, and the colours
of all steps of every area. Many users cannot imagine a scheme from colour squares, so show it after a plan is saved and
after each change of a colour or a highlight. For one picture, name it and set `painted: true`. An area is painted only in the picture it is outlined in. Colours on a screen are estimates.

## Change the plan

Use `project_replan` with only the areas that change, and in them only the fields that change. `null` removes a field.
All other areas keep their recipes. The words of the user mean the same fields as in the plan-miniature skill, for example
"only edges on the armour" is `areas: [{ "name": "armour", "steps": ["shadow", "base", "edges"] }]`. Show the changed steps, before and after, and the scheme if a colour changed.
If several areas have the colour that changes, ask whether all of them change, and send them in one call.

**Highlights**: if the user is unsure which one to take, show `project_picture` with `highlights` and the name of the area: the area with
a shadow, with layers, with dry brush and with edges. They can be combined. What suits which surface is in the plan-miniature skill. Steps that
someone chose in the app or with you stay when the outline changes; `"steps": null` goes back to what is suggested.

**A highlight only in places**: "no edges on the left shoulder" is `areas: [{ "name": "armour", "leave_out": { "edges": { "strokes":
[{ "points": [[0.2, 0.3], [0.3, 0.3]], "radius": 0.04 }] } } }]`, for `highlight`, `dry_brush` or `edges`. It replaces what was left out
for that highlight before; `null` paints it everywhere again. The recipe stays. If a note says that the highlight shows nowhere,
propose to take it out of `steps`.

**A new colour for something that is done**: done steps keep their recipe, so the new colour would not reach them. If the user
wants to paint them again, mark them as `not_done` first, then change the colour. The app does both at once.

- **A new area**: a new name with its outlines, and `picture` if the project has several pictures.
- **Take an area from another picture**: `picture` with new `outlines`; outlines belong to one picture. A new picture
  goes into `pictures` of the same call.
- **An area on top of another**: send the lower one again too, if its colour was measured with the upper one in it.
- **Remove an area**: `remove_areas`. If it has done steps, the error names them. Ask before you use `lose_done`.
  All areas may be removed; the project and its pictures stay.
- **Rename an area**: `rename_areas`. Never remove and add it again: recipes, notes and progress would be lost.
- **Rename a project**: `rename` in `project_update`.
- **A colour from a place in a picture**: `"colours": { "base": { "picture": "found", "at": [0.42, 0.31] } }`, with the label
  of a picture of this project. Use it when the outline is in a grey render, or when the user points at a colour in another
  picture.

- **A detail by places**: `places` in place of `outlines`, see "3D models" in the plan-miniature skill. Use `preview: true` first,
  and look at the outline. Only the outline is saved.

Look at the outlines in the returned picture. If one is off its area, correct it before you answer.

## Effects

Glaze, chipped paint, rust, mud and blood. **Only if the user asks.** Do not offer them and do not say that one is missing. They
can be combined.

| Effect | Shows on |
| :---- | :---- |
| `glaze` | Areas with a bright colour, whatever they are made of |
| `chips` | Metal, plastic, wood |
| `rust` | Metal |
| `mud` | Everything but glass and light |
| `blood` | Everything but light |

An area without a material gets every effect that is not too dark for it. If an effect looks wrong on such an area, give its
`material`. If you cannot see what it is made of, ask then.

- **Add**: `effects: [{ "effect": "mud", "on": [{ "areas": ["boots", "base"] }] }]` in `project_replan`. `on` takes `areas`, `shapes` or
  `strokes`, and `picture` if there are several. Inside them the effect finds its own places: chips on edges, rust from hollows
  down. Prefer strokes or shapes where the user names a part, such as "mud on the hem".
- **More or less of it**: `how_much` is `little`, `some` or `lot`. It starts with `some`.
- **Take it away in places**: `not_on`. `only_on` replaces all places in the pictures that it names. What the user brushed in the
  app is theirs: prefer `on` and `not_on` to `only_on`.
- **Another colour or paint**: `colours` and `paints` by step: `main`, `dark`, `light` or `metal`. If the user owns a weathering paint, such as a
  rust or a mud, it can be the paint of a step: look with `shelf_list`. Without one, the recipe comes from ordinary paints, so none has
  to be bought.
- **Remove**: `remove_effects`. Ask before `lose_done`, as for areas.
- **The user is unsure**: do not describe the effects. Show `project_picture` with `effects: "choices"`, or with the name of one effect
  for a little, some and a lot of it.

After adding or changing one, show the painted picture, and name the areas in `skipped` with the reason, such as "not on the cape, it
is cloth". Say how each step is painted with the line in `how`. `clean: true` of `project_picture` shows the miniature without effects.
A step of an effect is marked with `effect` in place of `area`. Effects come after all areas.

## Take a change back

`project_undo` takes back the last change of a project, whether you or the user in the app made it. Say what it took back.
Called again, it brings the change back, so it cannot reach an older one. For that, use `project_replan` or `project_update`. A
deleted project cannot be brought back.

## Pictures

| Kind | What it is |
| :---- | :---- |
| `reference` | A look to aim for: render, box art, another view |
| `own_model` | The user's own model, to see its surface and details |
| `progress` | The state of the painting |

Add them with `add_pictures` in `project_update`. They change no recipe. Give each a short label, such as "back" or "day 2".
If the kind is unclear, assume it and say so. Look at one with `project_picture`; do that before you answer a question about
it. Measure areas in references, unless the user names another picture.

**From a 3D model**: `model_view` with `project` shows the model that the project already has a picture of, from any side; nothing
is saved. `add_pictures: [{ "label": "back", "model": { "side": "back" } }]` adds the view. Give `folder` if the project has no such
picture yet, or if the files were moved. Saved pictures stay when the files are gone, and can still be outlined in. An area in
such a picture needs a paint or a colour from elsewhere, because the model is grey.

Ask before you remove a picture. One that areas are measured in cannot be removed; take those areas from another picture
first.

## What to buy

"What do I need for my projects?" is `project_shopping`: one list for all unfinished projects, with project, area and
step for each paint. Name only `needed` as needed. For some projects only, give their names in `projects`.

## Nothing owned is close

**If nothing owned is close** (the result says "Nothing owned is close"): say that first, and show the picture. The recipes are then
compromises, each best in something: closest overall, closest in darkness, most vivid. Let the user choose by eye, and do not argue
with numbers. Paints in `closer` come nearer, but they are no match. Do not say which of two is better if they are about equal,
because their colours are from a catalogue.

- The user takes one of the own ways: `project_update` with `recipes`.
- The user wants to buy one: `project_update` with `buy: [{ "area": "cloak", "step": "shadow", "paint": { "vendor": "Vallejo", "code": "72.017" } }]`.
  If the offer is a mix, add its drops: `"with": { "drops": 2, "paint": { "code": "72.025" }, "paint_drops": 1 }`. The step then
  waits for the paint, which is on the shopping list, and uses it as soon as it is on the shelf.

## A paint that cannot be got

"72.052 is sold out everywhere", "I can't get the silver":

1. Mark it: `shelf_update` with `unavailable: true`. It is then no longer suggested.
2. Call `paint_replacements` with the paint. It compares up to three ways for all open steps that need it: a mix of owned
   paints, another paint of the same series, and a pure paint of the other maker. Show the image and name the own mix first.
   Say how far off a way is with its words, not with numbers.
3. When the user chose one, call `project_update` with `replace: { "paint": …, "with": "mix" }` for each project, with the revisions
   of the result. `same_series` and `other_series` are the other two. Say what was taken. `project_undo` takes it back, one project
   at a time.

If nothing comes close, say so, and name the best own mix with its difference.

Paints of different makers or series are never mixed. A paint of the other maker is only used pure. Do not suggest anything else,
and do not suggest paints of a type that the user does not use.

If the paint is in the shops again, or the user bought it, set `unavailable: false`. Steps that were replaced stay as they are.

## Delete

Deleting removes the plan, the progress and the copies of all pictures, and cannot be undone. Say that, and ask first. The
original pictures stay where they are.

## Files

Give full paths of pictures. JPEG, PNG and WebP work. If a picture is only in the chat, ask for the file. If the program
runs on Windows and you are in WSL, convert the path with `wslpath -w` first. The project has its own copies, so the
originals can be moved or deleted after saving.
