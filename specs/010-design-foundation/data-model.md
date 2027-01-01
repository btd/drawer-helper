# Data Model: Design Foundation

No file and no field of the user's data changes. This is the list of names in `look/foundation.rs`. Meaning and values are in the [spec](./spec.md#foundation); a value
that is given here only is marked with *.

## Colours

`GROUND`, `PANEL`, `CONTROL`, `HOVER`, `SELECTED`, `FIELD`, `OVER_ALL`, `TEXT`, `QUIET`, `ACCENT`, `EDGE`, `LINE`

A `Surface` is what something lies on: ground, panel, control, hover, selected, field or over all. A colour uses it to decide about its edge.

## Text

`Style`: `Large`, `Heading`, `Normal`, `Small`, each with size, line and weight.

## Distances

`TIGHT` 4, `GROUP` 8, `INSIDE` 12, `AROUND` 16, `APART` 24

## Sizes

| Name | Value |
| :---- | :---- |
| `PRESS`, `FACE`, `RING` | 36, 30, 3* |
| `RING_GAP`, `THIN` | 2*, 1* |
| `ROW` | 56 |
| `DIMMED` | 0.7, of something that is there, but not used |
| `ICON` | 16 |
| `COLOUR_LARGE`, `COLOUR_MEDIUM`, `COLOUR_SMALL`, `DOT` | 120, 80, 44, 20 |
| `CARD_PICTURE`, `PREVIEW` | 200, 64 |
| `THUMBNAIL`, `PICTURE_LOW` | 120*, 420* |
| `SIGN` | 44* |
| `SIDE_NARROW`, `SIDE_WIDE` | 220, 400 |
| `COLUMN`, `CARD`, `NAME`, `DROPS` | 640, 280, 180, 56 |
| `TALL_FIELD` | 120 |
| `WIDE`, `MIDDLE`, `SMALLEST` | 1100, 700, 480 |

A page may use a multiple of these, such as two cards. Widths of today that are near one of them take its value.

## Corners

`CORNER_SMALL` 4, `CORNER` 8, `CORNER_LARGE` 12

## State of an element

`Rest`, `Hovered`, `Pressed`, `Focused`. `Selected` is separate, because it goes together with each of them.
