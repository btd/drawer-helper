# Data Model: Look of Metallics and Effects

No file of the shelf, of projects or of swatches changes.

## CataloguePaint

In `data/catalogue/*.json` and in own lists in the data folder. All fields from before stay.

| Field | Rule |
| :---- | :---- |
| `chart_colour` | As before: the colour of the maker |
| `estimated_colour` | Optional colour. Used instead of `chart_colour` |
| `estimated_from` | Optional text: what the estimate is based on, such as "Vallejo 72.752 Silver". Only together with `estimated_colour`; alone it is an error that names the paint. Tinny Tin 72.060 has none, because its estimate is the colour that the owner confirmed |
| `look` | Optional: `metal`, `wet`, `glow`, `rough` or `flat` |

## ResolvedPaint

| Field | Rule |
| :---- | :---- |
| `estimated_colour`, `estimated_from` | From the catalogue. Empty if the user gave the paint an own chart colour |
| `look` | That of the catalogue, otherwise `metal` for type metallic and `flat` for all others. If the user changed the type of the paint, the default of the new type |
| `colour_used` | New value `estimated`. Order: measured by hand, photos, estimated, chart |

The colour of the paint follows the same order. The **catalogue colour** is the estimate, or without one the chart. Measured colours are compared with it.

A step that is painted with a metallic shows its measured colour, otherwise its estimate, otherwise the colour in the picture. The chart of a metallic is never used there, as before.

## Replacements

A metallic counts as near to another one up to a difference of 8 (CIEDE2000) instead of 5 as for other paints. With 5, Glorious Gold has no replacement of either maker; the nearest gold of Vallejo is 6.0 away.

## Look

| Value | Drawn as |
| :---- | :---- |
| `metal` | Diagonal band: dark, then bright, then the own colour. Brighter on dark colours |
| `wet` | One small highlight and a dot, at the upper left |
| `glow` | Nearly white in the middle, darker in the corners |
| `rough` | Light and dark grains, always in the same places |
| `flat` | One colour |

Rules: at least half of the area has exactly the own colour. The same look, colour and size give the same pixels. Sizes of the parts follow the shorter side, so a wide field is not stretched. Without a colour, the look is drawn in neutral grey and crossed out as today.

## Bare metal

Colour `#A7ACB0`. An owned metallic in use counts as bare metal if its chroma is below 10 and its b* is at most 5. Of several, the nearest one is taken.
