# Feature Specification: Learn from Real Mixes

**Created**: 2027-01-02

**Status**: Implemented

**Input**: "Mixer is only an estimation, and in practice probably a mix will be different from the estimation. What is important is that the difference would not be drastic, or we have the ability to correct or calibrate the mixer." "Do we have a way to calibrate the mixer?" On saved recipes: "this helps to train mix skill".

## What changes

| Situation | Today | From now on |
|---|---|---|
| How much a drop counts in a mix | All paints are assumed to be equally strong. A drop of black and a drop of a weak yellow differ only by their own colour | The program learns from the user's mixes that one paint is stronger than another |
| A mix on the palette looks different from the recipe | The user adjusts it and the program never knows | The user paints a spot of it, takes a photo, and later recipes with these paints take it into account |
| The printed sheet | Boxes for single paints | Also boxes for mixes, with the drops of each paint |
| The colour of a recipe that was really mixed | Calculated | The measured one |

Nothing changes for a user who measures no mix.

### What one mix can teach

This was calculated with the owner's 37 paints that can be mixed, invented strengths and an error of the photo of 2.5 (delta E 2000). It shows what to expect, and is no proof for real paint.

| Measured | Typical error of other mixes of these paints, before → after |
|---|---|
| One mix of two paints, then other drops of the same two | 3.6 → 0.6 |
| Eight paints, each mixed once with the same white | 3.4 → 0.8 |
| Eight paints, each mixed once with the same white, but the colours of the paints are known only from the catalogue | 5.8 → 3.5 |
| Ten mixes with partners by chance | 3.4 → 1.7, but 16 % of the mixes get clearly worse |

Three conclusions, which the requirements use:

- **One mix is already useful**, for every other ratio of its paints.
- **Strength is only known in comparison.** From blue with white and red with white follows something about blue with red. From blue with white and red with yellow nothing follows about blue with red. Used only where paints are connected like this, the 16 % above fall to 1 %.
- **The colours of the single paints should be measured too**, or the error of the catalogue is taken for strength.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Measure a mix and get better recipes (Priority: P1)

The user has mixed a recipe, and it is darker than the program said. They paint a spot of it beside the grey primer, let it dry, take a photo, and say which mix it is. The program shows what it expected and what it became. After saving, recipes with these paints come closer.

**Why this priority**: This is the purpose of the feature, and it works with a single mix and without a printed sheet.

**Independent Test**: Measure one mix of two paints, and compare the predicted colours of other ratios of the same two with the real ones.

**Acceptance Scenarios**:

1. **Given** a photo with a dry spot of a mix and something neutral, **When** the user marks the spot and names the mix, **Then** the expected and the measured colour stand side by side, with the difference in words.
2. **Given** this result, **When** the user has not confirmed, **Then** nothing is saved and no recipe changes.
3. **Given** a saved mix of two paints, **When** a recipe with other drops of the same two is searched or mixed, **Then** its colour is calculated with what was learned.
4. **Given** a saved mix, **When** a recipe with exactly these proportions is shown, **Then** it has the measured colour and says so.
5. **Given** a project with open steps that use these paints, **When** the mix is saved, **Then** the steps behave as today after the colour of a paint has changed: recipes stay, and better ones are offered.
6. **Given** recipes with paints that are not connected to any measured mix, **When** they are shown, **Then** they are the same as before.

---

### User Story 2 - Mixes on the printed sheet (Priority: P1)

The user prepares a swatch sheet and adds mixes of their projects. Each has its own box, and below it stands what to mix. One photo measures paints and mixes together.

**Why this priority**: The user paints a sheet anyway. The mixes of a project are mixed for the miniature anyway.

**Independent Test**: Print a sheet with two paints and two mixes, paint it, and measure it with one photo.

**Acceptance Scenarios**:

1. **Given** open projects with recipes, **When** the user opens the page for the sheet, **Then** their mixes stand in an own group, and one is chosen already: of those not measured yet, the one with the smallest error. The user can take it out or choose others.
2. **Given** a chosen mix with a paint whose colour is not measured, **When** the sheet is made, **Then** that paint gets a box too, and the user sees why. They can take it out.
3. **Given** the printed page, **When** the user reads a box for a mix, **Then** it says the drops, name and code of each paint.
4. **Given** a photo of the painted sheet, **When** it is opened, **Then** mixes and paints are measured without a click in the photo, and shown as in story 1.
5. **Given** a box for a mix is not painted, **When** the photo is measured, **Then** it is left out like any other box.

---

### User Story 3 - The same through the agent (Priority: P1)

The user sends the photo to the agent and says "this is 2 drops of Magic Blue and 1 of Dead White".

**Why this priority**: The owner has measured all colours so far through the agent, and both sides must be able to do the same.

**Independent Test**: Measure and save the same mixes in the app and through the agent, and compare the recipes for 20 colours afterwards.

**Acceptance Scenarios**:

1. **Given** a photo and the mix in words, **When** the agent measures it, **Then** it shows the expected and the measured colour, and asks before it saves.
2. **Given** the request "make a sheet with the mixes of the knight", **When** the agent answers, **Then** the sheet has a box for each of them.
3. **Given** the same saved mixes, **When** both sides are asked for a recipe, **Then** they give the same one.

---

### User Story 4 - See and take back what was learned (Priority: P2)

The user wonders why a recipe has changed, or notices that they had counted the drops wrong.

**Independent Test**: Save a mix with wrong drops, find it, correct it, remove it, and compare the recipes with those from before.

**Acceptance Scenarios**:

1. **Given** a paint in measured mixes, **When** its page is opened, **Then** it says in one sentence how strong it is in mixes, and shows these mixes with expected and measured colour.
2. **Given** a saved mix with wrong drops or a wrong paint, **When** the user corrects it, **Then** everything that was learned from it is calculated again.
3. **Given** a saved mix, **When** the user removes it, **Then** all recipes are as if it had never been measured. Removing can be undone.
4. **Given** the measured mix cannot be explained by any believable strength, **When** it is shown before saving, **Then** the user is asked to check paints and drops.

### Edge Cases

- **A mix of three paints**: it is measured and used in the same way. It teaches less about each of them than two mixes of two.
- **The same mix was measured twice**: both count, and the result lies between them.
- **Two mixes contradict each other**: the strengths that fit both best are used. If one of them is still far off, it is named on the page of its paints.
- **The drops were exchanged**, such as 3 and 1 instead of 1 and 3: a strength explains this as well, so the program cannot notice it. The drops stand beside both colours before saving, and the agent repeats them.
- **A mix in other words**: 2 and 2 drops are the same as 1 and 1.
- **The colour of a paint is corrected later**: the strengths are calculated again, because they depend on it.
- **A paint is known only from the catalogue**: the mix can be measured. The user is told once that the result is rougher, and which paint would help.
- **The measured colour hardly depends on the strength**, such as for two nearly equal paints: the mix is saved and counts for its own recipe. The strengths stay almost as they were.
- **Metallics, washes, effects and paints of different series**: they are not mixed, so such a mix is refused with the reason, as everywhere.
- **A paint has left the shelf**: its mixes stay, and count again when it comes back.
- **More than 6 drops or 3 paints**: refused, with the limits that recipes have today.
- **The mix was thinned with water**: a thinned mix lets the ground shine through and looks lighter or darker. The text on the sheet and the agent ask for paint that covers.
- **Highlights and shadows that are mixed from the base**: they are mixes like all others.
- **A sheet from before this feature**: it is measured as before.

## User Experience *(mandatory)*

**Situation**: the user has a palette with a finished mix, a white card with a spot of grey primer, and a phone. They will not do this for every mix, only when one is off, or together with a sheet.

**Shortest path in the app**: recipe of a step → "Measure this mix" → choose the photo → press the grey, press the spot → "Save". The mix is known already, so nothing has to be named.

**Where it starts**:

| Place | What is there |
|---|---|
| Page of a step, at the recipe that is used | "Measure this mix" |
| "Mix it yourself" | The same button, for the drops that are put together |
| Page for refining, at a place in the photo | Beside the search for a paint: "A mix". It shows the mixes of the projects, and "Another mix" to put one together |
| Page for the swatch sheet | A third group: "Mixes of your projects", with one chosen already |

**What is shown after measuring**: for each mix its drops and names, and large and side by side "Expected" and "Yours". Below in words: "Darker and slightly bluer than expected." After saving: "Saved. Later recipes with Magic Blue and Dead White use it." No number for strength and no delta E is shown in the app, and there is nothing to set by hand.

**On the page of a paint**, only if it is in a measured mix: "Stronger in mixes than expected." (or "Weaker …", "As expected in mixes."), and the measured mixes, each with both colours. A mix can be removed there. Correcting its drops asks for its photo again, because photos are not copied.

**At a recipe**: the mark "Measured mix" where its colour is not calculated.

**The printed box**: the same size as the others. Below it: "2 Magic Blue 72.021 + 1 Dead White 72.001". On a sheet with mixes, the text at the top says also: "Mix the drops of a box well, and do not thin them."

| State | What is shown |
|---|---|
| All mixes are measured | The group, with none chosen |
| No mixes in the projects | The group is missing on the page for the sheet. "Another mix" stays in the page for refining |
| A paint of the mix is not measured | "The colour of Dead White is not measured yet. A swatch of it makes this more exact." Saving stays possible |
| Mix does not fit | "No strength of these paints explains this colour. Check the paints and the drops." with both colours. Saving stays possible; then only this recipe uses it |
| No neutral place, glare, wrong file | As today for swatches |
| Saved | The sentence above, with "Undo", at the place where the user came from |

**Both ways to each outcome**:

| Outcome | In the app | Through the agent |
|---|---|---|
| Measure a mix | "Measure this mix", or "A mix" in a photo | `swatch_measure`, with the drops in place of the paint |
| Save it | "Save" | `swatch_save`, after the user confirmed |
| Put mixes on a sheet | Group "Mixes of your projects" | `swatch_sheet`. Without a list it proposes the same mix as the app; with one it takes those |
| See what was learned | Page of a paint | `swatch_list` with the paint |
| See measured mixes | Page of each of their paints | `swatch_list` |
| Correct a mix | "Correct" at the mix, then choose its photo again | `swatch_save` with the corrected drops |
| Remove a mix, and undo it | As for any reading | `swatch_remove`, `swatch_restore` |
| Get recipes that use it | Everywhere | Every tool that gives recipes |

Nothing is missing on either side. The agent MUST NOT ask for mixes to be measured on its own. If the user says that a mix came out differently, it offers to measure it. In results, the agent gets the expected colour, the measured one and their delta E, and for a paint how strong it is compared with the others.

## Requirements *(mandatory)*

### Functional Requirements

**Measuring a mix**

- **FR-001**: A place in a photo MUST be able to belong to a mix: two or three known paints of one series that can be mixed, each with whole drops, at most 6 in total. Anything else MUST be refused with the reason.
- **FR-002**: A mix MUST be measured like a swatch: dry, corrected with something neutral in the same photo, and saved only after the user has confirmed.
- **FR-003**: Before saving, the expected and the measured colour MUST be shown side by side, with the difference in words.
- **FR-004**: Paints and mixes MUST be possible in the same photo.
- **FR-005**: The measured colour of a mix MUST NOT change the colour of its paints.

**Learning**

- **FR-006**: From all saved mixes of a series, the program MUST work out how strong each paint in them is compared with the others. Without a mix, every paint has the same strength as today, and all results MUST be the same as before this feature.
- **FR-007**: What was learned MUST be used for every calculated mix, in recipes, steps, replacements, colours to buy and when the user mixes on their own, but only if all paints of that mix are connected with each other through measured mixes. Otherwise the mix MUST be calculated as today.
- **FR-008**: A single mix MUST NOT lead to an extreme strength. A paint MUST count for at most four times and at least a quarter of what it counts today.
- **FR-009**: A recipe with the same proportions as a measured mix MUST have the measured colour, and MUST be marked as measured.
- **FR-010**: Strengths MUST always follow from the saved mixes and the colours of the paints. If a mix is corrected, removed or restored, or the colour of a paint changes, they MUST be calculated again. They cannot be set by hand.
- **FR-011**: If no allowed strength brings the calculated colour near the measured one, the user MUST be told before saving. Such a mix MUST count only for its own recipe.
- **FR-012**: Recipes in projects MUST stay as they are saved, with their saved colour, and better recipes are offered in the same way as after the colour of a paint has changed. One exception: in an open step, a recipe that was measured MUST show its measured colour, and how close it is MUST be judged from that. Done steps do not change.

**The sheet**

- **FR-013**: Both clients MUST be able to put mixes on a swatch sheet. The mixes in use in open steps MUST be offered, each once. One MUST be chosen already: of those not measured yet, the one whose calculated colour is nearest to the colour its step wants. If two are equally near, the one that comes first in the projects. The user MUST be able to take it out and to choose others. If all are measured, none is chosen.
- **FR-014**: With a mix, the sheet MUST also get a box for each of its paints without a measured colour. The user MUST be able to take these out. If the agent names the paints for the sheet itself, exactly those MUST be used, and the result MUST name the paints of the mixes that have no measured colour and no box.
- **FR-015**: A box for a mix MUST have the same size as all others, and the drops, name and code of each paint below it. Everything that feature 015 requires of a sheet and its photo MUST hold for it too, including that a photo is understood on another computer.

**Seeing it**

- **FR-016**: For a paint in measured mixes, both clients MUST say whether it is stronger or weaker than expected, and show these mixes with both colours.
- **FR-017**: The app MUST NOT show a number for the strength, or a delta E.

### Key Entities

- **Measured mix**: the paints with their drops, and the colour in one photo. Saved with the photo, beside the readings of single paints.
- **Strength**: how much a drop of a paint counts in a mix, compared with other paints of its series. Worked out, never entered.
- **Connected paints**: paints that are in the same measured mix, or are linked through others that are.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: With invented strengths up to three times as strong or weak, measured colours of the paints and a photo error of 2.5 (delta E 2000), one measured mix at least halves the typical error of other ratios of its two paints.
- **SC-002**: Under the same conditions, eight paints that were each mixed once with the same partner at least halve the typical error of all mixes of two of them.
- **SC-003**: In the same calculations, at most 1 in 10 mixes gets worse by more than 1.
- **SC-004**: Without a measured mix, recipes for 50 colours, all plans and the shopping list are exactly the same as before.
- **SC-005**: After a mix is removed, they are exactly as they were before it was saved.
- **SC-006**: From the recipe of a step to the saved mix, the user presses at most five times: the button, the photo, the grey, the spot, and "Save". This is for a neutral place of the same kind as in the last photo. Otherwise its kind has to be chosen first.
- **SC-007**: App and agent give the same recipes for 20 colours with the same saved mixes.
- **SC-008**: Recipes still come within the time limits of feature 001, with 100 paints and 50 measured mixes.
- **SC-009**: The owner measures two mixes of the same two paints. The second one is closer to what the program expects after the first one was saved than before.

## Assumptions

- A single strength for each paint explains most of the difference between calculation and palette. If it does not, FR-009 still gives the right colour for recipes that were measured. Real mixes will show it, and there are none yet.
- Drops of one series have about the same size, because the bottles are the same.
- The user counts drops, as recipes need it today. The order of mixing does not matter.
- Mixes of two paints teach most, and those with a common partner, such as white, most of all. The program does not ask for them. On a sheet it proposes one mix, and the user decides what is worth the time.
- The colour of a mix is measured dry and covering, as for single paints.
- Measuring, correcting and removing come from features 002 and 005, the sheet from 015, "mix it yourself" from 006 and "offered recipes" from 004.

**Not included**: learning from a recipe that the user only says was "too dark" without a photo, strengths taken from other people or from the maker, how colours change when they are thinned or glazed, different corrections for light and dark ratios of the same pair, mixing metallics, and a list of mixes that the program wants to have measured.
