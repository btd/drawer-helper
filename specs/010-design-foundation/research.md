# Research: Design Foundation

Measured in the app and in its source on 2026-12-31. The real project is a copy of the owner's: 11 upright pictures, most of 3112 × 3888.

## 1. How values stay in one place

**Decision**: all values are constants in `look/foundation.rs`, named by role. Pages use GPUI's own methods with these constants, for example `.gap(GROUP)`. A test reads
the source of everything outside `look/` and fails on `rgb(`, six-digit colour numbers, `px(` with a number, `.rounded…`, `.border…`, `.text_size`, `.font_weight`,
`.opacity`, `.shadow…` and distances with a number in the name such as `.gap_3`.

**Rationale**: 20 files outside `look.rs` set such values today. GPUI offers its methods on every element, so the compiler cannot forbid them. The short forms
like `gap_3` have their number in the name, so changing the foundation would not reach them (SC-006).

**Alternatives**: own types that hide GPUI's methods: every arrangement would need a wrapper. The theme of gpui-kit: it has colours and one radius, but no distances, text
styles or sizes.

**Exceptions**, as in FR-001: `drawing.rs` and `turning.rs` for marks painted on a picture, and the red of the close button in `chrome.rs`. The test names them.

## 2. The kit's own parts

**Decision**: `prepare` sets the colours of gpui-kit's theme from the foundation after `Theme::change`, for text cursor, selected text, menus, tooltips and scroll bars.

**Rationale**: these parts are drawn by the kit and keep its own greys today.

## 3. The bar on the picture

**Decision**: the picture's space fills the whole panel. The picture is fitted into `space × zoom` without the room of the bar at its lower end. The bar's height is measured
when it is drawn, because it can have two lines. The bar takes all presses that hit it.

**Rationale**: shown whole, the picture ends above the bar. Enlarged, it goes on behind the bar, and its last part can still be scrolled free. One formula covers
both, so nothing jumps when the zoom changes. Unit tests in `drawing.rs` cover it. At zoom 4 the picture is up to a third larger than four times, because the room does not
grow; that is not noticed.

**Alternatives**: the bar below the picture instead of on it: enlarged pictures lose the strip. The bar over the picture without room: it hides the base of a
miniature, which is what the owner agreed to avoid.

**While painting**, tools, undo and zoom need the bar, so the views move to the side panel. Narrow windows do this already.

## 4. Room for the picture

Window 1440 × 900, height of an upright picture in points:

| | Eleven pictures | Two pictures |
| :---- | ---: | ---: |
| Today, measured | 570 | 677 |
| New, measured | 655 | 655 |

New: 900 − 52 top bar − 36 bottom line − 96 previews with their scroll bar − 8 gap − 52 for the bar. This holds only if the picture reaches the edges of its panel and its name does not take a
line of its own. Therefore the name stands in the top bar.

**Decision**: SC-004 names the project with eleven pictures: 655 / 570 gives 32 % more area. With two pictures the height is 3 % less.

**Alternatives**: previews in a column at the left, which gives more height but takes width from wide pictures and is a second list beside the areas.

## 5. Previews

**Decision**: when a picture is decoded for its large form, the small form is made from it too and both are sent. Previews are 64 × 64, filled by the middle of the
picture.

**Rationale**: an open project already loads all its pictures in the large form, one after the other and the shown one first. Decoding each a second time would double that work.
A fixed size means that nothing moves while they arrive: a picture's sides are not stored in the project. Cut this way, the 11 real pictures
can be told apart: front, back, sides, and the one with the loose parts.

**The small form grows** from 360 to 800 points on its longer side: a card of 200 points needs 400 on a sharp screen, and a wide picture of 360 has only about 200.

**The row** scrolls sideways, follows the keyboard, and shows a bar only when there is more than fits. "Overview" has an icon, "Add picture" a plus.

## 6. Colours without frames

**Decision**: a colour knows the surface it lies on. Below 1.5:1 it gets the thin edge. A pair gets one edge around both halves when one of them needs it.

**Correction to the spec**: the edge was `#7a7a7a`. On a selected row (`#454545`) that has only 2.2:1, below the 3:1 of FR-007. `#929292` has at least 3.08:1 on every surface.
The other values hold: quiet text on a selected row has 4.62:1, the accent 4.24:1.

**"No colour"** stays a crossed-out field, on the colour "field" with an edge.

## 7. Focus and selection at the same time

**Decision**: the focus is a ring of 3 points at the outside of every control, as now. The ring of the chosen picture lies 2 points further in, around the picture. Both
are visible together with a gap between them.

**Rationale**: both have the accent colour. With the gap, a chosen preview without focus and one with focus differ in shape.

## 8. The sheet

**Decision**: a page in `tests/sheet/`, drawn by the same camera as the screens, saved as `target/screens/sheet-*.png`. Each element has one function that gives its colours for
a state. The app uses it for the pointer, the press and the focus; the sheet asks for each state directly.

**Rationale**: drawn with the real elements, the sheet cannot differ from the app. Moving a pointer over 16 elements for a picture each would give 60 pictures instead of one.

## 9. Checks on the screenshots

| Check today | New |
| :---- | :---- |
| A colour has a grey, a light and a dark frame | A colour has 1.5:1 to what is around it, or an edge with 3:1 |
| The frame of a control has 3:1 or cannot be seen | A control has no frame |
| Text 4.5:1, controls 36 points, nothing cut off | The same, for the sheet too |
| – | What is selected differs from its neighbours in a black-and-white picture |

## 10. Icons without text

**Decision**: gpui-kit's tooltip shows the name under the pointer. The function for such a button needs a name, and gives it to the tooltip and to screen readers. The app has no
tooltips today.
