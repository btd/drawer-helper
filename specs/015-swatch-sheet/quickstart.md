# Quickstart: Printable Swatch Sheet

How to check the feature. Formats are in the [data model](./data-model.md), calls in the [contract](./contracts/mcp-tools.md). Use a copy of the data folder with `--data-dir`.

## Automatic

```sh
cargo test -p paint-core --test sheet
cargo test -p paint-helper --test parity
cargo test -p paint-desktop
```

`sheet` makes pages, turns them into photos with known colours, light and camera, and measures them. 12 photos in each run, all 50 of SC-003 and SC-004 with `-- --ignored`.

| Check | Expected |
| :---- | :---- |
| Codes of all paints in the catalogue, in any order | The same paints after reading |
| 50 photos | At least 48 recognised, no wrong paint, 95 % of the colours within 2 |
| One disc covered, two sheets, no code, unreadable code | Its problem, no areas |
| Empty boxes of dark and of light paints | Empty, and asked |
| 12 megapixels | Within 5 s |

## In the app

1. Open the shelf and press "Swatch sheet". Night Blue, Black and Dead White are chosen.
2. Add Moon Yellow. It is on the page at once.
3. Press "Save as PDF", then "Open". The page is A4 and has four boxes for paints and four for the primer.
4. Drop a generated photo of it on the shelf. All colours are there without a press. "Is this painted?" is asked for an empty Dead White.
5. Press "Save". Undo and the page of a paint work as before.
6. The same in Russian.

## With the agent

1. "Make me a swatch sheet." It names the three paints, shows the page and says where the file is.
2. Send the photo. It measures without areas, asks about Dead White and waits for a yes.

## By the owner

Print a sheet at the usual size of the printer, paint it, take one photo with the phone, and open it. All painted boxes have the right paint (SC-007).
