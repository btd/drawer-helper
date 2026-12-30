# Contract: Desktop App

Places, contents and states are in the [spec](../spec.md#ux-design), their arrangement in [ux-sketch.html](../ux-sketch.html). This page fixes what
both leave open.

## Command line

| Call | Effect |
| :---- | :---- |
| `paint-helper` | Opens the app |
| `paint-helper mcp` | Serves the agent, as before |
| `--data-dir <folder>` | Before or after `mcp`: another data folder. Default: `.paint-helper` in the home folder |
| `paint-helper` in a build without app | Error: this build has no app, use `mcp` |
| `paint-helper` without a screen | Error with the cause; `mcp` works |

## Keys

| Key | Effect |
| :---- | :---- |
| Tab, Shift+Tab | Next, previous control, in reading order |
| Enter, Space | Press |
| Arrows | In the list of areas: previous, next. In a photo: move the cross by 1 % |
| Page Up/Down, Home/End | In a photo: move the cross by 10 % |
| Ctrl+F, on a Mac Cmd+F | To the search of the shelf, from any place |
| Enter in the search | Adds the paint if exactly one is not owned |
| Escape | Clears the search; closes an opened paint; while refining, closes the opened place or question first, then goes back to the shelf, with the question about unsaved measurements |

## Sizes

| Element | Points |
| :---- | :---- |
| Colour in recipes and on the page of a paint | 120 or higher |
| Colour in lists and comparisons | 80 or higher |
| Area above its recipes, step, drops, paints of a recipe | Text of 18 |
| Names in the list of areas and of paints in lists, name of the place, other headings | Text of 16 |
| All other text | 14 |
| Control | 36 × 36 or larger, with the ring for the focus |

**Width of the window**: from 1100 points, areas, picture and recipes are side by side. Below, the picture moves under the recipes. Below 700, the list of areas
moves above them. Smallest window: 480 × 480.

## Languages

`texts/<language>.ftl`, with English as the reference. A new language needs its file and one line in the list of languages. The choice of
languages is at the right end of the bar at the bottom of every page. It shows the codes, such as "EN" and "RU"; screen readers hear the own names.

Rules checked by tests: same keys and variables as English; every plural has the forms its language needs; no text in the code of the views;
the artificial test language (every text marked, 40 % longer) leaves no English text on any screen except those in FR-053.

## Refining

| Neutral area | Sent to the core as |
| :---- | :---- |
| A known paint | That paint |
| White paper | Colour `#F0F0F0`, estimated |
| Something that looks grey | Colour `#808080`, estimated |

The choice used last comes from the photo saved last. Several areas can be given, each with its own choice.

A code is accepted if its last digits fit exactly one owned paint, or else exactly one paint of the catalogue. At least two digits are needed.
