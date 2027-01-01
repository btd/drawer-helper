# Feature Specification: When No Paint Comes Close

**Created**: 2027-01-01

**Status**: Draft

**Input**: On a very dark blue shadow with three suggested mixes: "Don't you think all mixes are wrong? And it really should suggest to buy paint?" "To be honest Night Blue looks closer to the eye." "We have the whole catalogue, cannot we guess something suitable from it and suggest to buy?" And on measured colours: "From my own Night Blue I clearly see that the catalogue colour is different to my paint. At which point is it required to make a swatch? I do not really want to spend time on a swatch of every paint I have." Later the same day: "Can we recommend to buy a paint to make a mix, not only as the plain colour itself?"

## What changes

| Situation | Today | From now on |
|---|---|---|
| No owned paint or mix comes close | "As close as your paints get", and no paint to buy unless one is a good match | It says plainly that nothing owned is close, and names the closest paint to buy of each maker if that gets closer. One of the user's series can also be meant for a mix with an owned paint |
| What to take from the shelf then | The mixes with the smallest calculated difference | Up to three owned ways that fail differently: closest overall, closest in darkness, most vivid. The eye decides |
| Comparing colours that are far apart | The same measure as for close colours, which misjudges strong blue | A measure that suits large differences. Close colours are compared as today |
| A shadow that is worked out from a base colour | As vivid as the base, only darker. Often no paint is like that | Gets less vivid as it gets darker |
| A colour known only from the catalogue | Looks as certain as a measured one | Is marked at the paint |
| Which paints need a swatch | No answer | The few that matter for the current projects are named, and never the rest |

## User Scenarios & Testing *(mandatory)*

### User Story 1 - "Nothing I own is close" (Priority: P1)

The user opens a step whose colour their paints cannot reach. The screen says so and shows what they could buy, beside the wanted colour.

**Why this priority**: This is the request. Today the screen shows wrong mixes as if they were answers.

**Independent Test**: Open the dark blue shadow of the owner's project with the owner's shelf.

**Acceptance Scenarios**:

1. **Given** a colour that no owned paint or mix comes close to, **When** the user opens it, **Then** it says that nothing they own is close, before any recipe.
2. **Given** the same colour, **When** a paint that is not owned gets closer, **Then** the closest one of the user's series and the closest one of the other maker are shown, each beside the wanted colour, marked as not owned and with its difference in words.
3. **Given** the user presses one of them, **When** they look at the project, **Then** the step waits for that paint, pure or in the mix that was shown, and the paint is on the shopping list. Once it is owned, the step uses it that way.
4. **Given** no paint to buy gets closer than the owned ones, **When** the user looks, **Then** it says so and nothing is offered for purchase.
5. **Given** a colour that an owned mix matches well, **When** the user opens it, **Then** nothing of this is shown.
6. **Given** a paint of the user's series gets clearly closer when it is mixed with an owned one, **When** the paints to buy are shown, **Then** the mix is shown with its drops, and it is clear which of the two paints is not owned.

---

### User Story 2 - Choose a compromise by eye (Priority: P1)

The user does not want to buy. They see up to three ways from their shelf that are wrong in different directions, and take the one that looks right to them.

**Why this priority**: The owner found Night Blue closer than the two paints that the calculation put before it. In a dark shadow, darkness can matter more than hue.

**Independent Test**: Open the same shadow, and check that Night Blue is offered and named as the closest in darkness.

**Acceptance Scenarios**:

1. **Given** nothing owned is close, **When** the user looks at their paints, **Then** they see up to three tiles of one size, named "Closest overall", "Closest in darkness" (for light colours "Closest in brightness") and "Most vivid".
2. **Given** one way is best in two of these, **When** the tiles are shown, **Then** it appears once with both names.
3. **Given** the tiles, **When** the user presses one, **Then** the step uses it, and it stays so when other steps change.

---

### User Story 3 - Shadows that paint can reach (Priority: P2)

The user lets the program work out the shadow of a colour. The result is a colour that exists as paint more often.

**Why this priority**: The shadow in question was worked out, not picked. With a fitting shadow the problem often does not come up.

**Independent Test**: Work out the shadows for many base colours with the owner's shelf, before and after, and count those with something close.

**Acceptance Scenarios**:

1. **Given** a vivid base colour, **When** its shadow is worked out, **Then** it is darker and less vivid, with the same hue.
2. **Given** a grey or dull base, **When** its shadow is worked out, **Then** it looks as it does today.
3. **Given** a shadow that the user picked from the picture or typed, **When** the plan is worked out, **Then** that colour is kept as it is.

---

### User Story 4 - Know which colours are only from the catalogue (Priority: P2)

The user sees at a paint whether its colour was measured from their own pot. For a project, they see the few paints for which a swatch is worth the time.

**Why this priority**: A catalogue colour can be visibly off. The owner does not want to paint a swatch of everything.

**Independent Test**: Open the owner's project and read which paints are named.

**Acceptance Scenarios**:

1. **Given** a paint without a measured colour, **When** it is shown in a recipe or on the shelf, **Then** it is marked "Catalogue colour".
2. **Given** projects whose recipes use owned paints without a measured colour, **When** the user looks at the shelf, **Then** one line names those paints, and nothing else asks for swatches.
3. **Given** all paints in use are measured, **When** the user looks, **Then** the line is not there.

---

### User Story 5 - The same through the agent (Priority: P2)

The user asks the agent for the colour. It answers with the same message, the same paints and the same names.

**Independent Test**: Ask for the shadow through the agent and compare with the app.

**Acceptance Scenarios**:

1. **Given** a colour that nothing owned is close to, **When** the agent answers, **Then** it says so first, and its picture shows the paints to buy and the compromises beside the wanted colour.
2. **Given** the question "which paints should I swatch?", **When** the agent answers, **Then** it names the same paints as the app.

### Edge Cases

- **Empty shelf, or no paint that can be mixed**: only the paints to buy are shown.
- **The closest paint to buy is marked as "Can't get it"**: the next one of that maker is shown.
- **The other maker has nothing closer**: one tile to buy is shown.
- **The paint to buy is clearly better but still not close**: it is offered as "closer", and its difference is told. It is never called a match.
- **The user takes a paint to buy for one step**: the other steps of the area keep their recipes. No recipe mixes two series.
- **Metallic colours**: they are used as they are today. This feature is about colours that are mixed.
- **Steps that are done**: they keep their colour and recipe, also if the shadow would be worked out differently now.
- **Saved shadows that were worked out and are not done**: they change when the plan of the area is worked out again, not before.
- **A rough measured colour**: it counts as measured, and keeps its present mark "Rough colour".
- **A mix with a paint to buy, and the owned paint leaves the shelf**: the mix is dropped and the step is planned again, as for every recipe. What changed is told.
- **The paint of such a mix is bought and its measured colour is different**: the mix stays, and its colour and difference follow, as for every recipe.
- **A paint to buy is a good match, while nothing owned is close**: it is called a match, and stands first among the paints to buy. The sentence about the owned paints stays.
- **"Can't get it" for a colour that nothing else owned is close to**: the mix that is offered instead is the closest overall.
- **The page for an own mix**: for such a colour it shows the same sentence and the same ways.
- **A paint to buy has only a catalogue colour**: it is marked like every other one.

## User Experience *(mandatory)*

**Situation**: the user is at the desk with the paints in front of them, and presses a colour of the plan.

**The step**, when nothing owned is close, starts with one sentence: "Nothing you own is close to this." Two groups follow, each with tiles of one size. Every tile is split into the wanted colour and the
offered one, large, with maker, range, name, code and the difference in words.

1. "From your paints": up to three tiles with their names, the one in use is marked.
2. "To buy": up to two tiles. The paint to buy is marked "Not owned". In a mix, both paints stand below each other with their drops, as in every recipe.

A press on a tile takes it. When something owned is close, the step looks as it does today.

**The catalogue mark** is a small text beside the code, where "Rough colour" stands. It does not change the colour square.

**The shelf** gets one line: "Worth a swatch for your projects: Night Blue, Black, Dead White". The button "Refine colours with a photo", which exists, stands beside it.

| State | What is shown |
|---|---|
| Nothing owned is close, a paint to buy is closer | The sentence, the owned ways, the paints to buy |
| Nothing owned is close, and no paint to buy is closer | The sentence, the owned ways, "No paint you can buy gets closer." |
| Taken | What changed, with "Undo" |
| Every paint in use is measured | No line on the shelf |

**Both ways to each outcome**:

| Outcome | In the app | Through the agent |
|---|---|---|
| See that nothing is close, what to buy and the compromises | Press the colour | Ask for a recipe or open the project, with an image |
| Take one of them | Press the tile | Choose it for the step |
| See whether a colour is measured | At the paint | In every answer that names a paint |
| See which paints are worth a swatch | The line on the shelf | Ask for it |

Nothing is missing on either side.

## Requirements *(mandatory)*

### Functional Requirements

**Nothing is close**

- **FR-001**: A colour MUST count as not reached when no recipe from owned paints comes within the limit that exists for a usable mix. Both clients MUST say so before they show a recipe, also after the user chose one of the owned ways.
- **FR-002**: For such a colour, both clients MUST name the closest paint to buy of the user's series, and the closest of Warpaints Fanatic (or of Game Color, if the user's series is Warpaints), each only if it is closer than every owned way that is shown, pure or in its mix (FR-003). How much closer MUST be one named value, set in the plan.
- **FR-003**: A paint to buy of the other maker MUST be used pure. One of the user's series MUST be offered pure or, if that is clearly closer, in a mix with exactly one owned paint of the same series, with whole drops. It MUST be shown as not owned, and MUST NOT be called a match unless it is within the limit of FR-001. Paints marked as not available and kinds that are switched off MUST NOT be named.
- **FR-004**: When an owned recipe is within the limit, the advice to buy MUST stay as it is today.

**Compromises**

- **FR-005**: For such a colour, both clients MUST offer up to three owned ways: the closest overall, the closest in darkness and the most vivid. Each MUST still have about the wanted hue, so that no other colour family is offered. Only if no owned recipe has that hue, the closest one without this rule MUST be shown, alone. A way that wins twice MUST be shown once.
- **FR-006**: The closest overall MUST be the recommended one. The choice of the user MUST be kept as every other chosen recipe.

**Comparing**

- **FR-007**: Colours that are far apart MUST be compared with a measure that suits large differences and blue. The ranking of colours within the limit of FR-001 MUST NOT change. The plan chooses the measure by a test with the owner's project.

**Shadows**

- **FR-008**: A shadow that the program works out MUST keep the hue of the base and MUST lose vividness as it gets darker. Its darkness MUST stay as today.
- **FR-009**: Colours that the user or the agent gives MUST NOT be changed.

**Measured and not measured**

- **FR-010**: Wherever a paint is shown or returned, it MUST be visible whether its colour is measured or from the catalogue.
- **FR-011**: The program MUST name the paints that are worth a swatch: owned paints without a measured colour that are used in recipes of steps that are not done, in projects that are not finished. Those used in most steps come first. It MUST NOT name any other, and MUST NOT ask for swatches anywhere else.

**Agent**

- **FR-012**: Everything in the table "Both ways to each outcome" MUST work through the agent. Its instructions MUST tell it to say first that nothing is close, and not to rank paints to buy that are about equally close, because their colours come from a catalogue.

### Rules of earlier features that this one replaces

| Rule | Until now | From now on |
|---|---|---|
| 001, advice to buy when nothing is close | Only a paint that matches well | Also a paint that is only closer, and said so |
| 003, FR-023: the shadow that is worked out | Same vividness as the base | Less vivid |
| 013, FR-005: the rules on when to advise a purchase stay | All of them | Those for colours that owned paints reach |

The constitution does not change. Principle II asks already to name a paint when the shelf cannot reach a colour.

### Key Entities

- **Compromise**: an owned way to a colour that nothing is close to, with what it is best in.
- **Paint to buy**: a paint that is not owned, pure or in a mix with one owned paint, with its difference in words.
- **Worth a swatch**: a list of paints, worked out each time and not saved.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: For the dark blue shadow of the owner's project, kept as it is, the user sees at least one paint to buy, and Night Blue among their own, without a further press.
- **SC-002**: For all test colours that the owner's shelf reaches, recommended recipes and advice to buy stay the same as before.
- **SC-003**: Of the shadows worked out for the matte Game Color paints, more have something close on the owner's shelf than before: at least 90 of 110, where it is 72 today.
- **SC-004**: For the owner's project of today, exactly Night Blue, Black and Dead White are named as worth a swatch.
- **SC-005**: A step that nothing is close to opens within half a second.
- **SC-006**: The app and the agent give the same paints with the same names for 100 colours that are not reached.
- **SC-007**: The owner looks at five such colours and says that one of the offered ways is the one they would take.

## Assumptions

- The shadow in question is Lab 6.8 / 27.1 / -37.1, worked out from a base of 21.8 / 27.1 / -37.1. The closest owned paint is 12.9 away (delta E 2000), where 5 is the limit for a usable mix. Triumphant Navy of Warpaints Fanatic is 11.9 away and Imperial Blue of Game Color 12.5. Nothing in the two series is close, so a better shadow helps more than a purchase.
- With a measure for larger differences (Oklab), the same two paints to buy lead more clearly: 12.3 and 14.3, and the best owned one is at 15.6.
- Of 38 owned paints that can be mixed, 18 are measured. Measured and catalogue colours differ by 7.5 (median) and by 17.6 at most. Part of it can come from the lamp, as each was measured from one photo. Catalogue colours are therefore good for finding candidates, and not for naming a winner between two that are about equal.
- With the new rule, the shadow of the owner's project becomes less vivid, and Night Blue is the closest owned paint. No paint to buy is clearly closer then. The suggestion to buy in SC-001 is for the shadow as it is saved today.
- What is called vivid here is the chroma of a colour.

**Not included**: a printed sheet for swatches with the names already on it (feature 015), the look and the catalogue colours of metallics and effects (feature 016), correcting the estimate of a mix from a real one (feature 017), buying two paints to mix them, a mix of a paint to buy with two owned ones, makers other than these two, and prices.
