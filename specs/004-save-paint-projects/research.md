# Research: Save Paint Plans as Projects

Sources: **[code]** read in this repository, **[measured]** in earlier features, **[choice]** a design decision.

## 1. Files

**Decision**: one folder per project in `<data-dir>/projects/`, with `project.json` and a folder `pictures/`.

- The folder is named after the project's first name and its creation date, such as `knight-2026-12-29`, with `-2` and so
  on if taken. Letters and digits of any alphabet stay, everything else becomes `-`. It never changes: the name inside the
  file counts. The date also avoids names that Windows reserves, such as `con`.
- A picture copy is named after the start of its content hash and its format, such as `9f2c1a77b0e4d3c5.jpg`.

**Rationale**: a damaged file affects one project only (FR-023), and a folder can be copied or deleted by hand. Renaming
folders can fail on Windows while a program has a file open, so it is avoided.

**Rejected**: one file for all projects (one mistake blocks all); pictures inside the JSON (not readable); links to the
originals (against FR-004).

## 2. Safe saving

**Decision**: every change is saved under the existing lock of the data folder, with the existing "write a new file, then
replace" code in `file.rs` **[code]**. Order:

1. Read the project, measure and plan. No lock yet: planning can take 10 s, and others wait at most 5 s for the lock **[code]**.
2. Take the lock and check the revision again, or for a new project that the name is still free.
3. Copy new pictures.
4. Replace `project.json`. Only now does the change exist.
5. Delete copies that are no longer used.

A new project starts to exist with its `project.json`. Deleting removes `project.json` first, then the copies it named, then
the folder if it is empty. Files that the program did not put there stay and are named in the result.

**Result**: an interruption leaves at most an unused copy or a folder without `project.json`. Both are ignored, and unused
copies are removed with the next change of the project (SC-006).

`DataFile` puts the lock in the folder of its own file **[code]**. It gets the data folder as a separate value.

## 3. Changes from two conversations

**Decision**: a `revision`, the start of the SHA-256 of `project.json`. Every result that shows one project returns it, and every
change needs it. If it does not match, nothing is changed, and the error says to open the project again.

**Rationale**: it also notices edits by hand, unlike a counter inside the file. It protects against changing the wrong project
when a name matches loosely.

**Rejected**: last change wins (against FR-022); a lock during a conversation (conversations have no clear end).

## 4. What is saved

**Decision**: the input of each area and its result. Colours are saved as CIELAB with four decimals, paints as vendor, code and
name. On opening, the program looks paints up on the current shelf and rebuilds the plan in the form that the existing text and
picture code takes **[code]**: `PaintPlan` with `TargetResult` per step.

**Rationale**: recipes stay as saved (FR-008), while "owned" is always current. The input is needed to measure and plan
again.

**Rejected**: saving only the input and planning again on opening. Any new paint, reading or program version would
change recipes.

**A paint that was bought**: a step that waited for a paint uses it unmixed as soon as it is owned (FR-017). This is worked out on
opening. Marking such a step as done writes that recipe into the
file: the paint unmixed with `from` = `tool`, its prediction and error, `advice` = `use_owned` and no `suggested`. The former recipe becomes an
alternative. A recipe that the user chose always wins over a bought paint.

## 5. Changing a plan

**Decision**: the agent sends only what changes, and the program merges it into the saved input of the area: given fields replace,
`null` removes, missing fields stay (JSON Merge Patch, RFC 7396). Giving `paint` removes `colours`, and the other way round.

Then the whole input is planned with the existing code, and the results are combined:

| Area | Result |
| :---- | :---- |
| Not changed | Its saved steps, recipes and size. Only its share is new |
| Changed or added, or all with open steps when updating to the shelf | New steps |

**Shares**: an area that only moves to another picture keeps its saved share. So does an area whose picture cannot be read; this stops
the change only if that area itself has to be measured again. Areas outside the picture that section 7 compares keep theirs too. These
shares count as given for this calculation. An area whose picture cannot be read still counts when that picture is chosen.

**Another picture**: outlines belong to one picture, so an area that moves to another picture needs new ones.

In a newly planned area:

- **Done steps stay exactly as saved**, even if the new plan would not have them.
- A recipe the user chose stays if the `original_colour` of its step is the same as before (delta E00 below 0.5). Otherwise the new
  recipe is used, and the change is named.

So done steps can only be lost by removing their area or replacing the whole project. Both need `lose_done`.

**Limit**: open steps are planned without regard to the paints of done steps in the same area. They may use one paint more than
needed. An area that is not changed is not measured again either: if a belt is added on top of the cloak, the cloak keeps the colours
measured with the belt in it. The agent can send the cloak again to measure it without the belt.

**Rejected**: resending the complete input, as in feature 003. With outlines it is long, and a forgotten area would be deleted.

## 6. Own recipes and alternatives

**Decision**: one way for both: the user's recipe as paints with drops. If it equals an offered recipe, it is that one;
otherwise it is the user's own. Drops are reduced to lowest terms. The former recipe becomes an alternative. A step with
a chosen recipe no longer waits for a paint to buy: its suggested paint becomes optional. Own recipes follow
constitution II and III: owned, mixable paints, at most 3 paints and 6 drops.

**Rationale**: an index such as "alternative 2" can point to another recipe after the shelf changed.

## 7. Several pictures

**Decision**: a request has either `picture`, as before, or `pictures`, each with a label. An area names the label of its
picture. Overlaps count only within one picture. There is one area picture per picture.

**Shares**: pixels are compared only within one picture. If outlined areas without a given share come from several pictures, the
picture with most of them is used, the first one if equal. The others are treated like areas without outlines today: they get the
average share, are marked `share_estimated` and never count as small **[code]**. The skill tells the agent to give shares when there are several
pictures.

**Rejected**: paths in every area (a saved project has no use for the original path); scaling pictures to each other (needs
common points, and the agent can estimate shares well enough).

**One picture**: the calculation is the same as before, and the existing tests of feature 003 stay unchanged (FR-032).

**The same file under two labels**: it is kept once, under its first or already saved label. Areas that name the other label use it, and the
result says so.

**Removing a picture that areas are measured in**: refused, with the areas named. Without it they could not be planned again. The
user first takes these areas from another picture or gives them a colour.

## 8. Shelf changes

For every open step on opening:

| Change | When |
| :---- | :---- |
| `paint_missing` | A paint of the recipe is not owned any more |
| `paint_bought` | The suggested paint is owned now |
| `colour_moved` | The saved drops, mixed with today's colours, are at least delta E00 2 from the saved prediction |

2 is a starting value and a named constant: slightly more than the 1.5 that counts as a clearly better recipe, and far above rounding.

## 9. Combined shopping list

**Decision**: collect what is saved per open step, look at today's shelf, and list each paint once:

- **needed**: for steps that are not optional, the suggested paint if the advice is to buy and the user chose no recipe, and
  missing paints of the recipe otherwise
- **optional**: all other suggested or missing paints

**Rejected**: searching again for the fewest paints across projects. It could contradict the paints named in each project.

## 10. Showing a project

- **Plan picture**: the existing one, with "done" and a tick at done steps.
- **Next step**: the same two pictures for its area alone. No new drawing code.
- **Added picture**: upright, at most 1,600 pixels on the longer side, as JPEG.

## 11. Speed

Reading and measuring a 12-megapixel photo with both pictures took 0.12 s in feature 002, and a complete plan of 8 areas with
pictures 0.65 s in feature 003 **[measured]**. Opening needs no search for recipes, so 5 s for three pictures and 2 s for reading 50
small files (SC-004) are far away. Changing a plan takes as long as planning, up to 10 s.

No new dependency is needed.
