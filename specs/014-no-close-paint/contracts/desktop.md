# Contract: Desktop App

States are in the [spec](../spec.md#user-experience-mandatory). Values are named as in the [foundation](../../010-design-foundation/data-model.md). No new element and no new value.

## A colour that is not reached

On the page of a step, on the page of a single colour outside of projects, and on the page for an own mix, when the wanted colour is not reached.

| Part | Shown |
| :---- | :---- |
| First line | "Nothing you own is close to this." Instead of "As close as your paints get: …" |
| "From your paints", which is the title above own recipes for every colour now | The cards of today, with the name of the way in front of the paints: "Closest overall", "Closest in darkness", "Most vivid". For a wanted colour with a lightness of 50 or more: "Closest in brightness". A card with two names has both. The difference in words is below the paints. The one in use is marked |
| "To buy" | Cards of the same size: wanted colour beside the paint, name, code, maker and range, "Not owned", difference in words. For a mix: both paints with their drops, as in a recipe, and only the one to buy has "Not owned" |
| No card to buy | "No paint you can buy gets closer." |
| A card to buy is pressed | The step waits for the paint. The card is marked "On your list". Line with what changed and "Undo". "Can't get it" is at the paint, as today |
| Outside of projects | The cards are not pressable |

All cards of both groups have one height. A colour that is less vivid than in the picture, but reached, is shown as today.

## At a paint

"Catalogue colour" beside the code, where "Rough colour" stands today. Never both. In every place that shows a paint with its maker, except in the list of colours to refine, which shows both colours anyway.

## Shelf

Directly below the row with "Refine colours with a photo", one line: "Worth a swatch for your projects: Night Blue, Black and Dead White". At most six names, then "and 3 more". Without such paints there is no line.

## Texts

| English | Russian |
| :---- | :---- |
| Nothing you own is close to this. | Среди ваших красок нет ничего близкого. |
| From your paints | Из ваших красок |
| To buy | Купить |
| Closest overall | Ближе всего в целом |
| Closest in darkness | Ближе всего по темноте |
| Closest in brightness | Ближе всего по светлоте |
| Most vivid | Самая насыщенная |
| No paint you can buy gets closer. | Ни одна краска в продаже не будет ближе. |
| On your list | В списке покупок |
| Catalogue colour | Цвет из каталога |
| Worth a swatch for your projects: { paints } | Для ваших проектов стоит сделать выкраску: { paints } |
| { count } more | ещё { count } |
