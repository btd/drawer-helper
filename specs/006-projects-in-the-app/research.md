# Research: Plan and Change Projects in the App

Sources: **[measured]** tried on this Mac on 2026-12-29, **[code]** read in this repository or in the source of a library, **[choice]** a design decision,
**[user]** said by the owner.

## 1. From strokes to an outline

**Decision**: the marked place grows into its neighbourhood as long as the colour stays similar and no edge is crossed. A stroke counts as a whole: it has up to 6 typical
colours. Lightness counts little for coloured parts, so shadows and highlights belong to the part. "Take away" grows in the same way and wins where it is
closer. Pixels under the brush are certain.

**Measured** on three renders of a figure with 7 parts each (distinct colours, similar browns, greys), whose true edges are known. A simulated user marks the
largest mistake with each stroke. "Near" compares the tones read from the outline with those of the exact outline:

| Way | Overlap after 5 strokes | Tones near (delta E00 up to 5), 1 / 2 / 3 / 5 strokes | Slowest stroke |
| :---- | :---: | :---: | :---: |
| Every point of a stroke grows alone, wide limit (first prototype) | 0.85 | 82 / 82 / 71 / 87 % | 1391 ms |
| **Stroke as a whole, limit 8, "Take away" half as far** | **0.86** | **76 / 91 / 91 / 96 %** | **25–31 ms** |
| The same, limit 6 | 0.87 | 71 / 67 / 87 / 98 % | 15 ms |
| The same, limit 10 | 0.86 | 73 / 80 / 93 / 89 % | 34 ms |

**Complete recipes** with the owner's 38 mixable paints, for 45 steps **[measured]**:

| | Same (below 2) | Near (up to 5) | Step missing |
| :---- | :---: | :---: | :---: |
| First prototype, 5 strokes | 62 % | 80 % | 1 |
| Chosen way, 3 strokes | 69 % | 87 % | 2 |
| Chosen way, 5 strokes | 69 % | 89 % | 0 |

The first draft of SC-003 asked for "none looks different" in 80 % of cases. That is not reached: a small shift of the wanted colour can lead to another whole-drop
recipe. SC-003 now asks for near in 85 % and no missing step. The owner sees the recipe at once and corrects by eye **[user]**.

On the owner's photo the chosen way no longer took stones into the grass or background into the ear, and needed more strokes to fill hair and rock. Strokes took
up to 3 ms **[measured]**.

| Named value | Value |
| :---- | :---- |
| `CANVAS` | 900 pixels on the longer side; strokes work on this copy, recipes on the original |
| `REACH` | 8.0 |
| `TAKE_AWAY` | 0.5 of `REACH` |
| `STROKE_COLOURS` | 6 |

**On a commercial model's pictures** (2026-12-29, one stroke each on 24 parts of three renders, judged by eye) **[measured]**: with `REACH` 8 nearly every outline stays
inside its part, but large parts such as smoke, a helmet or a body are filled only in part, so they need more strokes. The one clear spill is grey cape onto grey skirt. With
14 or 20, more is filled, but a grey light sabre runs into the background and grey parts run into each other. So 8 stays. Strokes took up to 6 ms.

Such a set has three kinds of pictures **[user]**: grey renders from all sides, one with a false colour for each printed part, and painted ones, here only from the front, with
coloured light. For two figures the owner had to guess the colours. The colours of the first two kinds mean nothing, so an outline there needs a colour from another picture or a
paint (section 3).

The remaining factors are in the [prototype](prototype/outline.rs) (rough test code, first of its variants) and move into `outline.rs` of the core. The test renders move into the tests, so that a change of a value is checked.

**Rejected**: a trained segmentation model (a download of many megabytes, a runtime for three systems); the first prototype (slow, and "Take away" removed good parts);
only drawing by hand (many exact clicks for a cloak).

## 2. From pixels to saved outlines

**Decision**: the edge of the pixels is followed and simplified, with a deviation of at most 1.5 canvas pixels. Islands and holes below 0.5 % of the area are dropped.

**Holes**: outlines of one area are joined, so a second outline cannot cut a hole **[code]** (`each_pixel` in `reference.rs`). A hole is therefore connected to the outer
edge by a cut without width; one outline is filled by the even-odd rule, which leaves such a hole out **[code]**. The cut is not drawn: app and core skip an
edge that also runs backwards.

**Correcting a saved outline**: its pixels are the start, and new strokes work on them. Strokes are not saved.

## 3. Colour from another picture

**Decision**: pointing reads the typical colour of a small square, as in feature 005 (`area_around`), without correction for light. It is given to the area as `colours.base`.
This works today together with outlines in another picture **[code]**, so no file changes.

- **Base**: shadow and highlight that are not given are worked out from it **[code]**. So they follow a new base, and the app shows all three.
- **Shadow or highlight**: only this step changes.
- **Found pictures**: the owner and an agent looked for pictures on the internet and picked colours in them **[user]**. So a picture can be added where the colour is chosen.
- **For the agent**: outlining a small area with `reference_plan` groups the pixels into tones, which is another calculation than `area_around` **[code]**. So the tools take a picture and a
  point and use the same function as the app.
- **A paint** gives its colour to the step. A paint that cannot be mixed is given to the area as `paint` and becomes its only step **[code]**.

## 4. A project without areas

**Decision**: allowed in the file, in `project_save` and `project_replan`. A project without areas needs at least one picture when it is created. The file version
stays 1.

**Today** `project.json` without areas is an error, `project_save` requires areas and `project_replan` refuses to remove the last one **[code]**.

**Rejected**: keeping an unsaved draft in the app: it is lost with the app, and an agent cannot see it (FR-002, FR-004).

## 5. Taking back a change

**Decision**: before a project is saved, its former content goes into `undo.json` beside it, with the revision that the change leads to. Undoing puts the former content
back exactly, and stores the undone state in turn, so that undoing twice restores the change.

- One step back, for app and agent: new tool `project_undo`.
- The caller gives the revision it knows. If the project has another one, or `undo.json` belongs to another revision, for example after a change by hand, nothing
  happens and the reason is told.
- The app offers "Undo" only for its own last change. After a change by the agent the revision differs, and the button goes away.
- Copies of pictures that only the former content uses are kept until the next change. Today they are deleted at once **[code]**.
- `undo.json` is written before `project.json`. If the program stops between them, its revision does not fit and it is ignored.

**Rejected**: calculating a reverse change for each kind (many cases, and removed areas would be planned anew); a long history (not asked for, and pictures would pile up).

## 6. The colour of a mix

**Decision**: a function `try_mix` in the core and the tool `mix_try`. It takes drops as they are: 2:2 stays 2:2, because one more drop leads to 3:2 and not to 2:1. Only saving
reduces them.

**App**: calls the function directly in the window, because it reads no files and does no search. All other requests go to background threads as before.

## 7. When the shelf changed

**Decision**: the app runs what the agent runs: `replan` with `use_shelf`, without saving, after opening a project and after each change of the shelf. The steps that change are
the offer.

- **Keep as they are**: each such step remembers what it was offered (`declined`). The same offer is not shown again, another one is. The agent does the same with
  `keep: true`, and sees `declined` in the preview.
- `project_open` keeps naming paints that are missing or measured differently, also after "keep", because it is a fact about the step.
- **Why not only compare the shelf**: every new paint would bring back the same question.
- It runs in its own thread, so that marking a step does not wait for it. A result for an older state is dropped.

## 8. Speed

| What | Time **[measured]** |
| :---- | :---- |
| Plan 1 / 4 / 8 areas (3 / 12 / 24 steps) with the owner's shelf, photo of 1506 × 2000 | 62 / 84 / 110 ms |
| Open that photo | 3–9 ms |
| Open a project with 3 pictures of 12 megapixels and draw its images | 410 ms |
| Plan 6 areas with 100 mixable paints | 4.6 s |

Adding an area plans all areas again **[code]**, which is fast enough with this shelf. With 100 paints it would miss SC-004. The owner has 38, so nothing is
changed now.

## 9. Working at the same time

**Decision**: the app applies each change to the newest state on disk. It compares only what the change touches: the area as it was when the user opened it, or
the step. If that is unchanged, the change is saved. Otherwise nothing is saved, the new state is shown, and what the user entered stays.

**Rejected**: refusing after any other change, as for the agent. The agent can repeat a call; the user would have to outline again.

## 10. Drawing in the window

- GPUI reports the pressed button while the mouse moves, and can write to the clipboard **[code]**.
- **Enlarging**: 1, 2 and 4 times, with buttons, keys, or the wheel with Ctrl or Cmd. The enlarged picture has scroll bars, and the wheel moves it. The brush keeps its size on
  screen, so it is finer in the picture.
- **Without dragging**: a click marks a round spot, and further clicks add to it. With the keyboard, the cross of feature 005 is used.
- **Outlines** are worked out in their own thread. Strokes made meanwhile wait in order.
- **Black and white**: lightness L* as grey, once for the picture, and once for the picture with each area filled with the lightness of its planned base. The sentence below names
  areas that are too alike, from the existing `alike`.
