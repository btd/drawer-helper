# Research: Printable Swatch Sheet

Sources: [code] this repository, [test] a prototype that was run for this plan, [crate] the published crate.

## 1. How a page says what is on it

**Decision**: a QR code at the top right holds the primer and the paints in the order of their boxes. Four black discs in the corners of the page give the exact geometry. Codes are shortened, so that 32 paints fit into 149 characters.

**Why**: the page is understood on every computer without a stored list. The code alone is too small to find boxes 280 mm away, and discs alone do not say which paints they are.

**Tested** [test]: generated photos of 12 megapixels with any rotation, tilt up to 30 degrees, uneven and warm light, bent paper, noise, blur, JPEG and a striped table. 54 photos for each line:

| Paints | Page takes up | Recognised |
| :---- | :---- | :---- |
| 32 | 90 % of the height or width | 53 |
| 32 | 70 % | 50 |
| 32 | 50 % | 30 |
| 10 | 90 % | 54 |
| 10 | 70 % | 53 |
| 10 | 50 % | 50 |

- No sheet was read wrongly. Without a result, the program says so.
- In a run of 50 photos, the centres of the boxes were found within 2.2 mm. The paper was bent by up to 2.5 mm, which the discs cannot show. A box is 24 mm wide, and its inner half is measured.
- All failures but one are codes that could not be read because of the blur, which was 0.6 to 2.2 pixels. From 70 % on, this happened only with 2 pixels or more. In one photo, a disc was missed.
- It takes 0.15 s, and 0.75 s if nothing is found.

The photos are generated, so the printed page and the real camera are still to be seen (SC-007).

**Rejected**: an identifier that refers to a saved list (another computer does not know it); reading the printed names (needs text recognition); one code in each corner (they would take the place of eight boxes); a code of 242 characters with full paint codes in 30 mm (only 16 of 50 codes were readable).

## 2. Libraries

**Decision**: `rqrr` 0.12 reads the code, `qrcodegen` 1.8 makes it. `flate2` packs the page in the PDF. It is already built as a part of other libraries [code].

**Why**: both are pure Rust, so nothing changes for Windows, WSL and macOS. `rxing` can do both, but needs an exact older version of `image` [crate].

A code that is not found is looked for three more times: twice in a sharpened photo and once in a smaller one. Sharpening alone read 7 of 21 codes that failed without it [test].

## 3. The PDF

**Decision**: each page is drawn as an SVG by the existing code for images, at 300 dots per inch, and put into a PDF that the core writes itself, as one grey image for each page.

**Why**: the preview, the print and the tests have the same pixels. A part of the code is 0.88 mm, which is 10 dots. `svg2pdf` and `krilla-svg` need other versions of the drawing library than the one that is used, so it would be built twice [crate].

**Price**: text in the file cannot be selected.

## 4. Where the file goes

**Decision**: `swatch-sheets/swatch-sheet-<date>.pdf` in the data folder, with a number if the name is taken.

**Why**: the app and the agent do the same, and no dialog is needed (SC-001). "Open" shows it where it can be printed.

**Rejected**: a dialog for the place (one more step each time); the folder for downloads (its place differs between systems, and WSL has none).

## 5. Measuring

**Decision**: the sheet only gives areas and paints to the measuring that exists. For each box that is the largest upright square inside the box in the photo. Nothing in the saved format changes.

**Why**: correcting, removing, combining and "change paint" stay as they are, and old and new photos are treated alike [code]. The measuring uses the inner 60 % of an area, so about half the width of a box.

Primer places that are empty, shiny or too dark are left out. One is enough. Two or more show a slope of light, and a warning exists for strong differences [code].

**Rejected**: paper between the boxes as a second measure of the light. It would follow shadows better, but saved photos would need it too. It can be added if uneven light turns out to be a problem.

## 6. Is a box painted

**Decision**: a box is compared with the paper left and right of it. If the difference (delta E 2000, with the paper as white) is 6 or less, it looks like paper. Then:

| Paint of the box | Result |
| :---- | :---- |
| Lightness of 85 or more, or a wash, ink, varnish or effect, or its colour is not known | The user is asked |
| Any other | Empty |

**Why**: dark paint never looks like paper, so there is no need to ask. The limit of 6 is a first value, one constant. It is checked with the first real sheet.

**Result for the primer**: it has to be grey. A white one could not be told from an empty place, and for black the existing rule says that it is too dark to show the light [code].

## 7. Layout

A4 with margins that printers can reach: six columns and six rows of boxes, 24 mm each, 31.7 mm apart, 39 mm from row to row, so two lines of text fit below. The corner boxes of the grid are for the primer. Boxes without a paint are not drawn. The code is 36 mm wide, the discs 6 mm.

## Open

Nothing that changes what is built.
