# Research: Learn from Real Mixes

Numbers marked [data] are from a simulation with the owner's 37 mixable paints, the real mixing model and invented strengths (spread ×1.6, limited to ¼ to 4). The photo error is delta E 2000 of 2.5. There are no real mixes yet, so these numbers say how the method behaves, not how real paint does.

## 1. What strength changes in the model

**Decision**: a drop of a paint counts as `T` drops. The concentration in the mixing model becomes `drops² · T² · luminance`. `T` is 1 for every paint without a measured mix.

**Rationale** [code]: research 001 §3 kept this place for it. With `T = 1` the calculation has the same bits as today, so SC-004 follows from the formula.

**Alternatives**: a correction of the resulting colour for each pair teaches nothing about other partners. A full model with two values for each wavelength needs a spectrometer.

## 2. How strengths are found

**Decision**: for each group of connected paints, search the `ln T` with the smallest sum of

- `(delta E between calculated and measured colour / 3)²` for each mix, and
- `(ln T / 0.7)²` for each paint.

Each paint is moved up and down in steps from 0.4, halved until 0.005, within ¼ to 4. Paints and mixes are taken in a fixed order, so the same file always gives the same result.

**Rationale**: the second part keeps one mix from causing an extreme value, and makes the answer unique: one mix only tells the ratio of two strengths. Results are in the spec ("What one mix can teach") [data].

**Alternatives**: a loss that forgives outliers was tried with one wrong mix among eight. Typical error 1.0 with both, worst tenth 4.4 and 4.3 [data]. It brings nothing.

## 3. Only connected paints

**Decision**: paints are connected if a measured mix has both, directly or through others. Strengths are used only if all paints of a recipe are in one group.

**Rationale** [data]: after ten mixes with partners by chance, 16 to 19 % of other mixes get worse by more than 1 without this rule, and at most 1 % with it.

## 4. When a mix cannot be explained

**Decision**: a mix is searched alone, without the second part of §2. If the nearest colour is still more than **8** away, the user is told, and the mix counts only for its own recipe. It then connects nothing.

| Mix of two paints [data] | Right, more than 8 away | Wrong paint, more than 8 away |
| :---- | ---: | ---: |
| Colours of the paints measured | 2 % | 63 % |
| Colours only from the catalogue | 11 % | 68 % |

With a limit of 5 a third of the right mixes with catalogue colours would be refused.

**What this does not find**: exchanged drops, such as 3:1 written for 1:3. A strength explains them as well as the right ones: 1.2 away in both cases [data]. Only the user can notice it, from the two colours and the drops shown before saving. Among eight other mixes, the wrong one stands out in 6 of 150 cases. So the drops are always shown large beside the colours.

**Also**: a mix that is explained alone but is more than 8 away after all mixes were used together is named on the page of its paints.

## 5. What "Expected" means

| Where | Expected is |
| :---- | :---- |
| Before saving | The calculation with everything known, including paints measured in the same photo, but without the mixes of this photo. So opening a saved photo again shows the same |
| On the page of a paint | The calculation with equal strengths. It fits the sentence "Stronger in mixes than expected" |

**Alternative**: one meaning for both needs a search for each shown mix, and the sentence on the page would not fit the colours after several mixes.

## 6. Stronger, weaker, as expected

**Decision**: `T` from 0.87 to 1.15 is "as expected".

**Rationale** [data]: with equal true strengths, the photo error alone gives up to ×1.13 in 95 % of cases.

## 7. How it reaches every calculation

**Decision**: what was learned is part of each paint in the list that all functions get (`ResolvedPaint`). It has the strength, the group and the measured mixes with this paint. The mixer gets colour and learned data of a paint, instead of only the colour.

**Rationale** [code]: recipes, plans, replacements, paints to buy, own mixes and saved projects all start from this list: about 40 calls in both clients. None of them changes. A forgotten one is not possible, because a paint has no other way into the mixer. The comparison of saved projects with today (feature 004) sees the new colours by itself and makes its offers.

**Exception** [code]: an opened project shows the colour that is saved with a recipe, and makes an offer only if it moved by 2 or more. So for open steps with a measured recipe, the measured colour and its distance replace the saved ones when the project is shown (FR-009, FR-012). Nothing is written.

**Alternative**: a mixer that is built with the swatches and given to each call. Every call has to change, and one with the plain mixer would give other results without an error.

## 8. Recipes that were measured

**Decision**: the mixer looks first whether the same paints in the same proportions were measured, and then answers with that colour. Several measurements are combined as those of a paint: the median, rough ones only if there are no others. Whether a recipe is "measured" is asked from its paints, so it is not saved in projects.

**Effect**: the search for recipes can prefer a measured one, because it is compared with its real colour.

## 9. Saving

**Decision**: a photo in `swatches.json` gets a second list `mixes`, with the uncorrected values of the photo. Strengths are never saved.

**Rationale**: a better colour of the reference corrects mixes as it does paints today. Correcting and removing work with the same code.

**Undo of saving** [code]: today, saving a photo cannot be undone. Saving now returns what was saved from the photo before, if anything. Undoing puts that back, or removes the photo, but only if its revision is still the one that was saved.

## 10. The sheet

**Decision**: a page with mixes has a code of version 2, which begins with the mixes as numbers in the list of paints. A page without mixes keeps version 1.

**Size**: 32 mixes of three paints have 633 letters, which is a code of 81 modules on 36 mm. In 24 generated photos of 12 megapixels, a code with 142 letters was always read, one with 228 letters 23 times, and one with 313 letters 16 times. A page with mixes therefore has at most 230 letters. Ten paints and ten mixes need about 200.

**Text below a box**: one line for each paint, such as "2 Magic Blue 72.021", made smaller to fit. Of the mixable paints, half need at most 20 letters and 95 % at most 27. A longer name gets a second line. The maker is left out, as all paints of a mix are of one series.

## 11. Speed

Search of all strengths [data]: 1.6 ms for 50 mixes among 100 paints, 5.9 ms for 200. It runs whenever the paints are read, and nothing is kept between calls. In the search for recipes, a mix costs one comparison more.
