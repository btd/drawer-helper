# Research: Pictures from 3D Models

**[measured]**: tried with [prototype/model.rs](./prototype/model.rs) on the owner's test model, on an Apple M5 Pro with 15 cores. **[code]**: read in this repository or in GPUI. **[choice]**: a decision
without a measurement.

## 1. Drawing the model

- **Decision**: the core draws the model itself, on the processor, on all cores. No graphics card and no new crate.
- **Why**: the agent needs the same picture without a display (FR-022). GPUI has no way to draw own 3D content; it shows finished pictures **[code]**. And it is fast enough:

  | 3.99 million triangles, one view | 700 px | 1400 px | 2400 px |
  | :---- | ----: | ----: | ----: |
  | 1 thread | 83 ms | 142 ms | 268 ms |
  | 4 threads | 48 ms | 88 ms | 179 ms |
  | 15 threads | 20 ms | 34 ms | 67 ms |

  Reading the 22 different files took 65 ms **[measured]**.
- **While turning**: at most 700 pixels on the longer side, on every computer. The full size follows when the model rests. With 4 threads the slowest of 8 turns took 31 ms, and in the app 27 ms from pressing to the picture on screen; with one thread only 111 ms.
- **Same result everywhere**: where two surfaces lie at the same depth, the one that comes first in the files wins, so the number of threads does not matter.
- **Light**: fixed to the viewer, from the upper left. Surfaces that face the wrong way are drawn like the others, so holes in a part do not look like gaps.
- **Smooth edges**: the saved picture is drawn at twice its size and reduced **[choice]**. Its longer side has 2400 pixels.
- **Enlarged views** keep the proportions of the view at zoom 1, so the window does not matter and app and agent get the same picture **[choice]**.
- **Alternatives**: `wgpu` would be faster on large models, but needs a graphics card for the agent too, gives slightly different pictures on each, and is a large dependency.

## 2. Reading STL

- **Decision**: own reader, about 100 lines. Binary if the size fits the number of triangles in the header, otherwise text.
- **Why**: some binary files begin with the word `solid`, so the first word does not decide. The two forms are simple and will not change.
- **Limits**: 10 million triangles and 1 GB for all files together, counted from the sizes before reading. Text files are counted by size only.
- **Same content**: compared by SHA-256, which the core has. In the test folder three files are the same advertisement **[measured]**.

## 3. Which way is up

- **Decision**: of the six directions, the one that has the largest flat ground: surfaces that face down and lie on the lowest plane. If none has any, up is Z, as is usual for printing.
- **Measured**: test model 5584 mm² for +Y, at most 99 mm² for every other direction. That is right; Z would have been wrong.
- **Front**: with Z or −Z up, the side that −Y points to; otherwise the side that Z points to. Right for the test model. For others the user corrects it with one press.

- **Files for printing**: recognised when, for more than half of all pairs of parts, the boxes around both begin at the same height (z, within 0.5 % of the smaller part) and share more than half of the smaller box. Without the height, a belt or a button inside the box of a body would count too. In the test model: 210 of 231 pairs in the files with supports, 18 of 231 in the
  others **[measured]**. A model with fewer than three parts gets no hint.

## 4. A brush that follows the shape

- **Decision**: a second kind of `Canvas` in `outline.rs`, made from the shape in place of colours. Marks, taking away, undo, drawing and outlines stay the same code.
- **How it works**:
  1. For each pixel: how strongly the shape bends there. Grooves count in full, outer edges a third, a step in depth in full.
  2. The picture is split along these bends into pieces with closed borders. Each border has a mean strength.
  3. A stroke chooses whole pieces, those that it means: its line comes at least half as near to the middle of the piece as is possible, or half of the line lies in it, or the brush covers half of it. Other
     pieces that it touches stay as they are.
  4. From these it goes on to neighbours. Crossing a border costs by the cube of its strength: (strength / 0.30)³ · 8, up to 8 for adding and 4 for taking away. So a soft fold is crossed and a groove is not.
  5. A piece that was meant once changes only with a stroke that means it again.
- **Why pieces, not only bends**: a groove with a small gap would let the outline run through it. Borders of pieces are closed.
- **Changed after the trial**: the trial grew from pixel to pixel, and started in pieces with 8 % of the stroke. Then a careless stroke took a neighbour, and taking it away cut it in half, because the nearer stroke
  won. With that, 13 of 15 details reached 85 % with careful strokes, but only 8 with careless ones **[measured]**.
- **Measured** with three parts of the test model, 15 details, traced with 15 to 70 corners each before the brush was written, at most 3 strokes each (`crates/core/tests/shape.rs`):

  | Detail | Careful strokes | Overlap | Careless strokes | Overlap |
  | :---- | ----: | ----: | ----: | ----: |
  | Lens, small lens | 1 | 97, 95 % | 2 | 96, 95 % |
  | Goggles without lenses | 1 | 95 % | 3 | 95 % |
  | Helmet rim, dome | 1 | 94, 99 % | 2 | 94, 98 % |
  | Filter | 2 | 98 % | 3 | 98 % |
  | Raised glove | 3 | 99 % | 3 | 99 % |
  | Sleeve, boot | 2 | 98 % | 2, 3 | 98 % |
  | Knee pad | 3 | 98 % | 3 | 98 % |
  | Knee strap, gaiter | 1 | 96, 97 % | 2 | 96, 97 % |
  | Belt buckle | 1 | 91 % | 2 | 91 % |
  | **Belt** | 3 | **77 %** | 3 | **47 %** |
  | **Chest panel** | 2 | **72 %** | 3 | **79 %** |

  SC-010 holds: 13 of 15 with both kinds. Careless means that the first stroke runs over a neighbour.
- **The two that miss it**: the traced belt includes its dark underside, which no stroke hit in the middle; the front of the belt follows its edges in the picture. On the panel each button is a piece of its own, and the
  strokes did not cross all of them. So a thing with many buttons needs more strokes, or a wider brush.
- **Limit**: a piece cannot be divided with the brush. For a border of colour without a groove there is "Draw".
- **Size and time**: 1400 pixels for pictures of models; in the trial the glove and the helmet rim were better than with 900. Preparing takes 70 to 170 ms, a stroke with its outline at most 28 ms **[measured]**.
- **Alternatives**: following the light and shadow of the grey picture with the present brush: it follows lighting, not details. Choosing a whole file: rejected by the owner.

## 5. What is kept for a picture

- **Decision**: with each picture, a second file with the shape as seen there: direction of the surface and depth for each pixel, at 1400 pixels, as PNG. At most 7.8 MB before
  compression.
- **Why**: outlining must work after the model files are gone (FR-017). Drawing again from the files would need them.
- **The model itself is not copied**: 223 MB for the test model. Each picture remembers folder, files, hidden parts, up, front and view. "Open the model again" uses the newest such picture. So the
  project needs no list of models, and nothing is saved for a model without a picture.
- **Paths**: the same folder has different names in Windows and in WSL. If it is not found, the app asks for it, and the next picture remembers the new place.

## 6. Colours of areas in pictures of models

- **Decision**: in such a picture an outline gives the share of the area, never a colour. Without a base colour or a paint the area is refused.
- **Why it fits**: with a given base colour, the core already works out shadow and highlight from it and ignores the picture **[code: `choose_steps` in `plan.rs`]**. Two places must change: only the
  shadow given, and the colour "as seen in the picture", which would be grey.

## 7. Outlines for the agent

- **Decision**: an area may be given by `places` in place of `outlines`: strokes on the detail and strokes beside it. The core turns them into outlines with the code of the brush. Only outlines are saved.
- **In all pictures**, not only those of models: it is the same code, and an exception would need an explanation.
- **To see it first**: `reference_plan`, and `project_replan` with `preview`, already return the picture with its outlines.

## 8. The window

- Choosing files and choosing a folder are two buttons, because Windows and Linux have no dialog for both.
- Each new view replaces the picture on screen, and the old one is released with `drop_image`, as the app already does **[code: `lib.rs`]**.
- Reading and drawing run in a thread of their own. If several turns wait, only the last is drawn.

## Not examined

- **Speed on the owner's Windows computer.** Drawing at 700 pixels while turning leaves room.
- **Other models.** Only one was at hand. A model with parts that are not in their place is shown as it is.
