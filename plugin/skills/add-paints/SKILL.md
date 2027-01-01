---
name: add-paints
description: Add miniature paints to the user's shelf from photos of paint pots. Use when the user sends photos of paints they own, or says "add these" or "these are my paints" with a picture of pots. Not for pictures of a miniature to paint or of painted swatch cards.
---

# Add paints from photos

Save nothing before the user confirms the list.

1. Look at every photo. For each pot, read the vendor, the article code (for example 72.021) and the name.
   Do not guess a code from the colour of the paint, and do not fill gaps from memory.
2. Check each pot with `paint_search`. Search by code, or by name if the code is not readable.
   - **Recognised**: one paint matches, and everything readable on the label agrees with it.
   - **Unsure**: the label is unreadable or cut off, code and name disagree, several paints match, or
     none does.
   The result also shows whether the user already owns the paint.
3. Answer with one numbered list, in this order:
   - recognised paints: vendor, code, name
   - paints already on the shelf
   - unsure ones: where the pot is in the photo, what is readable, and the possible matches

   Say how many pots you saw in total, so that the user notices a missing one. Then ask once for
   confirmation and for the unsure ones. If nothing is readable, ask for a closer photo or the codes.
4. After the answer, call `shelf_add` once with the confirmed paints, by vendor and code. Leave out paints
   that are still unsure.
5. Say what was added, and what was not and why.

**A paint that is not in the catalogue** needs `details` with name and product type. A matte or satin paint
also needs a colour. Ask the user for it, and do not take it from the photo: light and camera change it.

**Types the user does not use**: `paint_search` leaves them out and says how many. If a pot is not found, search again with
`all_kinds: true`. Such a paint can go on the shelf, but recipes leave it out; say so. `shelf_kinds` changes what is used, if the
user wants that.

**Different makers**: paints of different makers or series are never mixed, so do not suggest it. Each series gets recipes of its
own.

**The same pot twice**: photos can overlap. List each paint once.
