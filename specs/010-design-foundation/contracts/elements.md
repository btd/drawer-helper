# Contract: Elements and Screens

Colours, sizes and distances are named as in the [data model](../data-model.md).

## States

| Element | Rest | Pointer on it | Pressed | Selected |
| :---- | :---- | :---- | :---- | :---- |
| Main button | `TEXT`, dark text | `QUIET` | `QUIET` | – |
| Normal button | `CONTROL` | `HOVER` | `SELECTED` | – |
| Quiet button | no fill | `HOVER` | `SELECTED` | – |
| Choice in its track (`FIELD`) | no fill, quiet text | `HOVER` | `SELECTED` | `SELECTED`, normal text |
| On or off | empty box | `HOVER` behind it | `SELECTED` | ticked box |
| Text field | `FIELD` | the same | the same | – |
| Row | no fill, quiet text | `HOVER` | `SELECTED` | `SELECTED`, normal text |
| Plus and minus, 44 high | `CONTROL` | `HOVER` | `SELECTED` | – |
| Preview, colour to press, card | what it shows; a card inside a panel is `CONTROL` | `HOVER` around it | `SELECTED` around it | accent ring |

A mark such as "Not owned" is `SELECTED`, so it can be seen on panels and on cards. It cannot be pressed.

Focus: accent ring of 3 points outside, for all. Screen readers hear name, role and selected, as now.

## Tiles

Tiles with a picture or a colour that stand together in a row or grid have one width and one height, that of the largest. What belongs to a tile, such as its button, lies inside it. Choices with text only are as wide as their words and wrap like text.

## Bar on the picture

| Screen | Choices | Buttons beside them |
| :---- | :---- | :---- |
| Project | Painted, Original, Black and white, Plan in black and white | – |
| Outlining | Add, Take away, Draw | Undo, Close shape, Larger, Smaller, each only when it is possible |
| Choosing a colour in a picture, refining | – | Larger, Smaller |
| Turning a model | The sides: Front, Back, Left and so on | The arrows, Larger, Smaller, Show all |

The choices have no visible name in front; screen readers hear it. The bar wraps when it does not fit. Presses on it do not reach the picture.

## Screens

| Screen | Arrangement in a wide window |
| :---- | :---- |
| All | Top bar on the ground; panels with `GROUP` between them; line at the bottom on the ground with the note about colours and the language |
| Projects | "New project", then cards: picture 200 high, name below |
| Project | Areas (narrow panel); picture with its bar, previews below; recipe (wide panel) |
| Outlining, refining, step with a picture, turning a model | Picture with its bar, previews where there are several; wide panel |
| Shelf, choosing a paint | Paints as cards; wide panel with the chosen paint |
| Step, mixing, any colour | Colours and recipe in panels |
| New project, shopping list, settings | One panel |

In a narrow window the panels lie below each other, in the same order as today.

## Areas

- The main button is "Add area" with a plus. The sentence below it is there only while the project has no areas.
- Each area is a row with its colour, 44 × 44, and its name.

## Previews

- Order: Overview, the pictures, Add picture. "Overview" is missing while there are no areas, as today.
- A picture that is still loading is a plain field. One that is damaged shows an icon and can be chosen, which then tells the problem.
- There is no text under a preview. The name of the current one stands in the top bar.

## Pair of colours

- Left the mix or the chart colour, right the wanted or the own colour, without a gap, names below in small text.
- When both are the same, one field with one colour.
- Large on a recipe and on a paint, medium in lists.
