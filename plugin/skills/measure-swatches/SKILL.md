---
name: measure-swatches
description: Measure paint colours from photos of painted swatch cards, save them after the user confirms, and correct or remove what was saved. Use when the user sends a photo of painted swatches or tiles, says "measure these", wants a sheet to print for swatches, asks how well a paint's colour is known, says that a mix came out different from its recipe, or says that a measured paint, code or reference was wrong. Not for pictures of a miniature to paint or of paint pots.
---

# Measure paint colours from swatch photos

The tool measures the colours. Never estimate a colour yourself. Save nothing before the user confirms.

## A printed sheet

- **Make one** only when the user asks: `swatch_sheet`. Without `paints` it takes those worth a swatch
  and one mix of the projects. With only `mixes` it takes these and their paints that are not measured yet. Write `note` in
  the user's language. Give the path of the PDF, and say that the four corner boxes need the grey primer, because
  they show the light.
- **Measure one**: if the photo shows boxes with printed names and a square code, call `swatch_measure` with only
  `photo`. Do not read codes or areas yourself.
  - Show the pictures. Ask about each paint in `is_painted`, because white and clear paint can look like paper. Name
    the paints in `empty`.
  - After the user confirmed, call `swatch_save` with `photo`, the paints that are painted in `painted`, and those to
    skip in `leave_out`.
  - Boxes of mixes are in the same lists, as `mix`. Repeat their drops before saving.
  - If another paint is in a box, take `input` of the answer, change that tile, and send it with `photo`.
  - If the answer says that the sheet cannot be used, pass on what to do. Otherwise measure it like a card, below.
- **Saved before**: start from its saved `input` in `swatch_list`, as in "Correct a mistake". Measuring the sheet again
  would undo corrections.

## Measure and save a card

1. **Find the tiles.** Look at the photo. For each painted tile, note its area and read the code beside it.
   - Areas are `[left, top, right, bottom]` as fractions from 0 to 1 of the upright photo. Cover only the
     painted surface: no edges, no writing, no neighbouring tile, no glare.
   - Check the codes with `paint_search`. A code you cannot read stays unsure: leave out `paint` and say in
     `label` where the tile is and what is readable. Do not guess a code from the colour.
2. **Agree on the reference**: one or more areas in the same photo that are neutral grey, white or black, with
   a known colour.
   - `swatch_list` returns `last_references`. Propose the same one if it is visible in this photo.
   - Otherwise ask the user once what the neutral areas are, together with your other questions. Never assume
     what they are, and never assume that empty tiles are white or unpainted.
   - If nothing is known, decide with the user: skip the photo, or use something that looks neutral with an
     estimated `colour` and `"estimated": true`.
   - Several areas far apart are better than one, because the light changes across a card.
3. **Look for a copy.** The tool recognises a photo only if it is the same file. If `swatch_list` has a photo with
   the same paints in the same places, compare them and ask the user whether it is the same picture. If so, do not
   save it again.
4. Call `swatch_measure`, and check the outlines in the first picture. If one is off its tile, correct its area and
   measure again. If it warns that most colours moved the same way, the reference probably has another colour than
   assumed: ask the user to compare a dry swatch with the corrected photo before you save.
5. **Show the three pictures**: the outlines, the same part in corrected colours, and the measured beside the catalogue
   colours (the line below says "estimated" or "chart"). Metal, wet, glowing and rough looks only show the kind of paint:
   do not read a colour from them. Add a short list: ready to save, unsure with possible paints, not measured with reasons, and the
   warnings. Ask one question: save these? Include the unsure tiles in it.
6. Call `swatch_save` with the same input, limited to the tiles the user confirmed. If the photo was saved
   before, add the `revision` that `swatch_measure` returned. Say how many paints were updated and which colours moved most.

Each photo is measured and saved on its own. With several photos, ask about all of them together.

## A mix

A measured mix teaches how strong its paints are in mixes, and later recipes with them use it. If the user says that a
mix came out differently, offer to measure it. Do not ask for mixes on your own.

- The spot must be dry and cover the ground, and the paint must not be thinned.
- Ask for the drops that were really mixed, not those of the recipe. Repeat them before saving: the program cannot
  notice exchanged drops.
- Measure it like a tile, with `mix` instead of `paint`. Its paints can be tiles of the same photo. If one is in
  `not_measured`, say that a swatch of it makes the result more exact.
- Show expected and measured side by side with the words of `difference`. If `fit` is `alone`, check the paints and the
  drops with the user first. Save only after the user confirmed.
- After saving, name the paints in `learned`. `swatch_list` with one of them says whether it is stronger or weaker in
  mixes than expected.
- "Undo that": `swatch_remove`, or if the answer of `swatch_save` has `before`, `swatch_save` with its content.

## Questions and removing

- "How well do you know 72.024?": `swatch_list` with `paint`. Say its colours, its readings with photo and date,
  and how far they are apart. An estimated colour comes from a comparable paint, named in `estimated_from`. Say that it
  is estimated, and offer a swatch.
- "Which paints should I swatch?": `swatch_list` without input. Name only those in `worth_a_swatch`, which are in recipes of open steps
  and known only from the catalogue. If there are none, say so. Never ask for swatches by yourself.
- "Remove that photo" or one reading of it: find it with `swatch_list`, then `swatch_remove`. Say what changed.
- "Undo that": send `removed` from the answer of `swatch_remove` to `swatch_restore`, unchanged.
- **Rough readings** come from an estimated reference, or from a paint that is only known roughly. Recipes use them
  only until there is a measurement with a known grey. Say so when a colour is rough.

## Correct a mistake

- **Wrong code, area or reference in a saved photo**: call `swatch_list` with `photo`. Take its `input`, change
  what was wrong, add the path as `photo` and the `revision` from the same answer, and send it to `swatch_save`.
  Always send all tiles, because saving replaces everything from that photo. If it says that the photo was changed,
  read it again and check what is new before you save. Ask for the photo if you no longer have the file.
- **A better colour for a reference paint**: `shelf_update` with `measured_colour`. All paints measured with it
  follow. Say how many changed.

## Files

Give the full path of the photo. JPEG, PNG and WebP work; ask for a JPEG export of a HEIC photo. If the program
runs on Windows and you are in WSL, convert the path with `wslpath -w` first.
