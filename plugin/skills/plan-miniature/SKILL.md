---
name: plan-miniature
description: Plan which paints to use for a miniature from a reference picture, such as a render, box art or a photo of a painted model, and correct that plan. Use when the user sends a picture of a miniature and says "I want to paint this", asks which paints or recipes it needs, or changes a plan that is not saved. For saved projects, use paint-project. Not for photos of paint pots or painted swatch cards.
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
4. **Judge the surface.** Set `textured` for fur, hair, chain mail, folds, scales or a rough surface; `flat` for smooth
   plates and panels. Leave it out if you cannot tell. This is about the user's model:
   judge from a photo of it if there is one, otherwise say what you assumed.
5. **Metal**: if it is unclear whether metal should be metallic paint or ordinary colours, ask once, together with
   your other questions. For metallic paint, look for a fitting one with `shelf_list`, then with `paint_search`, and
   prefer an owned one. Give it as `paint`.
6. Call `reference_plan`. Compare the outlines in the first picture with the miniature. If one is off its area, correct
   it and call again before you answer.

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

For one colour without a plan, `recipe_find` takes a picture and a point too.

## Show it

Show all pictures, then in this order, short:

1. What to buy. Only `needed` paints are needed. Call `optional` ones optional: they come closer to the picture or are
   for an optional step. The user does not have to match a render, so never urge them to buy those.
2. What to take from the shelf.
3. Per area: textured, flat or small, then the steps in painting order: shadow over everything, base, highlight on the
   edges or by dry brush. Give the recommended recipe in drops. Mark optional steps.
4. One line each: what you assumed about surfaces, areas hard to tell apart, areas not planned and why, and that light
   in the picture is part of the colours.
5. The reminder to check a dry swatch.

When the user seems happy with the plan, offer once to save it as a project, so that they can go on in another conversation. Save
only after a yes, with the paint-project skill.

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
| "Only a base there", "I want a highlight there" | `steps` |
| "Make it dark green", a colour value | `colours`, usually only `base`. Agree on a value or a paint if it is only a word |
| "Use 72.024 for the cloak" | `paint` |
| "Use the red at this place of that picture" | `colours` with the picture and the point |
| "What if I mix 2 drops of this and 1 of that?" | Nothing. Call `mix_try` with the mix and the colour to compare with |
| "Just plan the belt" | Only that area, with `share` as its rough part of the whole miniature, so that it still counts as small |

"Base" is the base colour. If the user could mean the stand of the miniature, ask.

`colours` and `paint` exclude each other. `steps` does not work with a paint that cannot be mixed, such as a metallic.

## Files

Give the full path of the picture. JPEG, PNG and WebP work. If the picture is only in the chat, ask for the file. If
the program runs on Windows and you are in WSL, convert the path with `wslpath -w` first.
