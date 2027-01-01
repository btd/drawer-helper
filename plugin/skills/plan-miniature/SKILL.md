---
name: plan-miniature
description: Plan which paints to use for a miniature from a reference picture, such as a render, box art or a photo of a painted model, and correct that plan. Also looks at 3D models (STL files) and uses views of them as pictures. Use when the user sends a picture or the STL files of a miniature and says "I want to paint this", asks which paints or recipes it needs, or changes a plan that is not saved. For saved projects, use paint-project. Not for photos of paint pots or painted swatch cards.
---

# Plan a miniature from a picture

You find the areas; `reference_plan` measures their colours and finds recipes from the user's paints. Never estimate a
colour yourself. This saves nothing, so there is nothing to confirm first.

## Make the plan

1. **Look at the picture.** If it shows several miniatures and the user did not say which, ask. With several pictures
   of one miniature, see "Several pictures" below.
2. **List the areas** that would be painted differently: cloak, armour, skin, belt, and so on. Leave out the background.
   Include the stand if the picture shows it as part of the model; the user can leave it out later.
3. **Outline each area** with one or more simple polygons. Corners are `[x, y]` as fractions from 0 to 1 of the
   upright picture.
   - Stay a little inside the edge. The outline does not need to follow every curve.
   - Use several polygons for an area that is split by something in front of it.
   - Where areas overlap, the later one gets the pixels. List what lies behind first, then what lies on it: armour,
     then belt.
4. **Judge the surface**, because it decides which highlights are suggested, see "Highlights" below. Set `textured` for fur,
   hair, chain mail, folds, scales or a rough surface; `flat` for smooth plates and panels; `round` for smooth curved parts;
   `hard_edges` for parts with many sharp edges. Leave it out in a picture of a 3D model, whose shape is measured, or if you
   cannot tell. This is about the user's model: judge from a photo of it if there is one, otherwise say what you assumed.
5. **Metal**: if it is unclear whether metal should be metallic paint or ordinary colours, ask once, together with
   your other questions. For metallic paint, look for a fitting one with `shelf_list`, then with `paint_search`, and
   prefer an owned one. Give it as `paint`.
6. **Material**: give `material` for each area where you can see it or the user said it: `metal`, `plastic`, `wood`, `cloth`,
   `leather`, `skin`, `fur`, `stone`, `glass` or `light`. It decides only which effects suit the area later. Leave it out if you
   cannot tell, and do not ask for it.
7. Call `reference_plan`. Compare the outlines in the first picture with the miniature. If one is off its area, correct
   it and call again before you answer.

## Highlights

There are three, and they can be combined. `steps` chooses them; without `steps` the program suggests what suits the area.

| Step | What it is | Suits |
| :---- | :---- | :---- |
| `highlight` | Layers that get smaller towards the light | Smooth and round parts |
| `dry_brush` | An almost dry brush over what is raised | Fur, folds, smoke, rough surfaces. It looks dirty on smooth parts |
| `edges` | A thin light line along the edges | Armour, plates, machines |

Small areas get one colour, unless they are textured. The result says for each area what is suggested and why.

- "Only edges on the armour" is `steps: ["shadow", "base", "edges"]`. "Dry brush too" adds `dry_brush` to the steps it has. One colour is
  `steps: ["base"]`.
- If the user is unsure, or asks how it would look, do not describe it. Name the area in `show_highlights` (up to 4 areas) and show
  the image: the area with the shadow alone and with each highlight. For a saved project it is `highlights` of `project_picture`.
- A highlight can be left out in places, but only in a saved project: `leave_out` of `project_replan`, see the paint-project skill.
- The picture shows a direction, not the exact brush strokes. Without a 3D model it is guessed from light and dark; say so.

## Effects

Glaze, chipped paint, rust, mud and blood can be added to a saved project, see the paint-project skill. Do not offer them, and do
not say that one is missing: many miniatures stay clean. If the user asks for one while planning, say that it comes on top of the
saved plan.

## Several pictures

Other sides and angles show details that one picture hides. Give all of them in `pictures`, each with a short label such as
"front" or "back", and name one in `picture` of every area with outlines.

- For each area, take the picture that shows it most clearly: large, in focus, evenly lit. Say in one line which picture you used
  for which area.
- Measure in references. A photo of the user's own model (`own_model`) or of its painting (`progress`) shows surface and detail, not
  the colours to aim for. Measure in it only if the user says so.
- Give `share` for every area: your estimate of its part of the whole miniature. Sizes in different pictures cannot be compared.
- Light differs between pictures, so contrast between their areas is less certain. Say so if it matters.

## Colours from another place

A model often comes with grey renders, and painted pictures show other sides. Outline an area where it is seen best, and give
its colour from elsewhere:

- **From a picture**: `"colours": { "base": { "picture": "found", "at": [0.42, 0.31] } }`. `picture` is a label from `pictures`,
  `at` is the place as fractions of its width and height. Choose a place in even light, not on an edge or a reflection.
- **From a paint**: `paint`, or the colour of a paint as a value in `colours`.

For one colour without a plan, `recipe_find` takes a picture and a point too. Do not give it a picture that was made from a
3D model: its grey is not the colour of anything.

## 3D models

If the user has the STL files, any side can be a picture, also one that no render shows.

- **Look first** with `model_view` and `folder`, the full path of the folder with the STL files. Without a side it shows front,
  left, back and right, and lists the parts. Nothing is saved. Show the picture.
- If the model lies on its side, give `up`, such as `y`. If another side is the front, give `front` in degrees.
- `side` or `turn` chooses the view, `zoom` and `centre` enlarge a place, `hide` and `only` take parts by their names. Hide what is in
  the way, such as a cape or an advertisement. `part_colours` makes parts easy to tell apart.
- If the files seem to be for printing, with supports, ask for the folder without them.
- **Use a view** in `pictures`: `{ "label": "back", "model": { "folder": "…", "side": "back", "hide": ["cape"] } }`.
- **Outline by places** in place of `outlines`: `"places": { "on": [[[0.34, 0.46], [0.48, 0.42]]], "beside": [[[0.40, 0.52]]] }`. Put strokes
  through the middle of the detail; the outline follows its grooves and edges. A belt of several pieces needs a stroke across
  all of them. In a view of a whole diorama small details are hard to hit: use a view that is enlarged or shows `only` the part.
  If a neighbour was taken too, put a stroke on it in `beside`. Places work in other pictures too, where they follow
  colours. A piece without a groove in it cannot be divided this way; use `outlines` for that.
- **A model has no colours.** Every area in such a picture needs `paint`, or `colours.base` from another picture or a value. If the
  user has not said which, ask; do not choose one yourself.

## Show it

Show all pictures, then in this order, short:

1. What to buy. Only `needed` paints are needed. Call `optional` ones optional: they come closer to the picture or are
   for an optional step. The user does not have to match a render, so never urge them to buy those.
2. What to take from the shelf.
3. Per area: why its highlights are suggested, in a few words, then the steps in painting order: shadow over everything, base,
   layers, dry brush, edges. Give the recommended recipe in drops. Mark optional steps.
4. One line each: what you assumed about surfaces, areas hard to tell apart, areas not planned and why, and that light
   in the picture is part of the colours.
5. The reminder to check a dry swatch.

**Which paints**: paints of different makers or series are never mixed, so do not suggest it, also not as a way out. Do not suggest
paints of a type that the user does not use; `shelf_kinds` shows and changes which those are. If the user cannot get a paint
that the plan needs, see "A paint that cannot be got" in the paint-project skill.

**Other recipes**: a step can have up to three more recipes in `alternatives`, each from clearly different paints. Show one if the
recommended recipe does not look right to the user. Do not list all of them without being asked.

**If nothing owned is close** (the result says "Nothing owned is close"): say that first, and show the picture. The recipes are then
compromises, each best in something: closest overall, closest in darkness, most vivid. Let the user choose by eye, and do not argue
with numbers. Paints in `closer` come nearer, but they are no match. Do not say which of two is better if they are about equal,
because their colours are from a catalogue. In a saved project, a step can wait for such a paint, see the paint-project skill.

When the user seems happy with the plan, offer once to save it as a project, so that they can go on in another conversation. Save
only after a yes, with the paint-project skill.

After saving, show the colours on the miniature: `project_picture` without `picture`.

If the user would rather outline the areas themselves, save a project with only the pictures. They outline it in the
app, and you can go on from there.

If an area is reported with several colours, check its outline first. If the outline is right, propose to split the area.

## Correct it

Change the input and call `reference_plan` again. **Always send the complete request**: every area, with everything that
was given before. Say what changed.

| The user says | Change |
| :---- | :---- |
| An area is missing, wrong or two parts | Its `outlines`, or add an area |
| "Leave out the stand" | Remove the area |
| "The armour is flat", "the belt has texture" | `surface` |
| "That part is leather" | `material` |
| "Only a base there", "only edges there", "dry brush it too" | `steps`, see "Highlights" |
| "Make it dark green", a colour value | `colours`, usually only `base`. Agree on a value or a paint if it is only a word |
| "Use 72.024 for the cloak" | `paint` |
| "Use the red at this place of that picture" | `colours` with the picture and the point |
| "Is there another way to this colour?" | Nothing. Show `alternatives` of that step |
| "What if I mix 2 drops of this and 1 of that?" | Nothing. Call `mix_try` with the mix and the colour to compare with |
| "Just plan the belt" | Only that area, with `share` as its rough part of the whole miniature, so that it still counts as small |

"Base" is the base colour. If the user could mean the stand of the miniature, ask.

`colours` and `paint` exclude each other. `steps` does not work with a paint that cannot be mixed, such as a metallic.

## Files

Give the full path of the picture. JPEG, PNG and WebP work. If the picture is only in the chat, ask for the file. If
the program runs on Windows and you are in WSL, convert the path with `wslpath -w` first.
