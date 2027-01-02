# Contract: MCP Tools

No new tool and no new input. What is not named here stays.

## Results

| Where | Change |
| :---- | :---- |
| Every paint in a result | New: `estimated_colour`, `estimated_from`, `look`. Left out if empty, `look` if it is `flat` |
| `colour_used` | New value `estimated` |
| Text about a paint | "estimated #C4905E from Vallejo 72.756 Glorious Gold (used), chart #F4E3C5". With a measured colour, the estimate is not "(used)" |
| `swatch_measure` | `chart_delta_e` is replaced by `catalogue_delta_e`, compared with the catalogue colour. The text says "estimated" or "chart" before that colour |
| A reference with an estimated colour only | The same error as for a paint without a colour |

## Pictures

A ball that stands for one paint has its look: a suggested paint to buy, a replacement by another paint and the replaced paint if it cannot be mixed, a step of a plan that is painted with one paint, and measured swatches with their catalogue colour. Balls of mixes and wanted colours stay as they are. The line below a ball says "estimated" instead of "chart" where this applies.

## Instructions of the agent

- If a colour is estimated, say so when you name it. Offer a swatch only if the user asks how good it is.
- The looks are pictures, not colours: do not read a colour from them.

## Parity

| Outcome | App | Tool | Test |
| :---- | :---- | :---- | :---- |
| Colour and origin of a paint | Details | `paint_search`, `shelf_list` | Same for the nine Game Color metallics |
| Look of a paint | Squares | Balls in pictures | Same value, drawn by the same code |
| Maker's colour | Details | `chart_colour` in the result | Same |
| Replace an estimate | Measure a swatch | `swatch_save` | Same colour afterwards |
