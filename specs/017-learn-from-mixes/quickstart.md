# Quickstart: Learn from Real Mixes

Use a copy of the data folder with `--data-dir`, never the real one. Formats are in the [data model](./data-model.md), calls in the [contract](./contracts/mcp-tools.md).

## Automatic

```sh
cargo test -p paint-core --test learning
cargo test -p paint-core --test sheet
cargo test -p paint-helper --test parity
cargo test -p paint-desktop
cargo test --release -p paint-core --test performance
```

| Check | Expected |
| :---- | :---- |
| One mix, other ratios of the same pair, invented strengths up to ×3 | Typical error at most half (SC-001) |
| Eight paints, each with the same partner | At most half (SC-002), at most 1 in 10 worse by more than 1 (SC-003) |
| 50 recipes, all plans and the shopping list without mixes | The same bytes as before this feature (SC-004) |
| A mix saved and removed | The same as before saving (SC-005) |
| 20 colours in the app and through the agent | Same recipes (SC-007) |
| 100 paints, 50 mixes | Within the limits of feature 001 (SC-008) |
| Photo of a page with 32 mixes of three paints | All boxes right |

## In the app

1. Open a step with a mix and press "Measure this mix". Choose a generated photo, press the grey, press the spot, press "Save". That is five presses (SC-006).
2. The recipe has the mark "Measured mix". Another ratio of the two paints has a new colour. In the project, open steps offer better recipes, and none has changed by itself.
3. Open one of the paints. "Stronger in mixes than expected." and the mix with both colours.
4. Remove it there. Everything is as before. "Undo" brings it back.
5. Open "Swatch sheet". One mix is chosen, with its paints that are not measured. Save the PDF, open a generated photo of it, save.
6. Measure a mix with a wrong paint. The warning is shown, and saving is possible.
7. The same in Russian.

## With the agent

1. "This is 2 drops of Magic Blue and 1 of Dead White", with the photo. It repeats the drops, shows both colours, and waits for a yes.
2. "Make a sheet with the mixes of the knight."
3. "How strong is Magic Blue?" "Remove that mix."

## By the owner

Measure one mix of two paints and save it. Then measure a second one with other drops of the same two. "Expected" and "Yours" are closer than they were at the first one (SC-009).
