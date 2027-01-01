# Contract: Desktop App

States are in the [spec](../spec.md#user-experience-mandatory). Values are named as in the [foundation](../../010-design-foundation/data-model.md). No new element. One new value in the foundation: `DIMMED`.

## "Can't get it"

A switch with text, at every paint that is not owned: in the shopping list, at the paint on the page of a step, and on the page of the paint.

| When | Shown |
| :---- | :---- |
| Pressed | The paint is marked, and the tiles open below it. If steps need it in several projects: "For 3 steps in 2 projects" |
| Tiles | "Mix it", "Another Game Color" (the name of the series), "Warpaints Fanatic, pure". Equal size, side by side, below each other when narrow. Large halves "Wanted" and "Instead", below them paints as everywhere, and the difference in words. The colours are on top. A paint to buy has "Not owned". If it does not fit all steps: "The other steps are mixed from your paints." |
| Several steps | The tile shows the one with the largest difference and its name |
| A tile is pressed | Steps and list change. Line "Instead of Moon Yellow: Warped Yellow." with "Undo". The paint stays marked after "Undo" |
| No tile | "Nothing you can get comes close." |
| Opened again later | A marked paint has the button "What to take instead", which opens its tiles |
| Switched off | The mark is gone, the tiles close. What was taken stays |
| Page of a paint that no step needs | The tiles are not pressable. They stand in the place of "Mix or buy?" and are always shown |

In the list of all projects, a tile changes all of them, and "Undo" takes all back. In the list of one project, only that one.

## Recipes of a step

As today, up to four cards. The closest is first, as today, and the one in use is marked. Choosing another does not move them.

## Own mix

| When | Shown |
| :---- | :---- |
| The mix has a paint | Only paints of its series can be chosen. Above them: "Only Game Color, because series are not mixed." |
| The only paint is taken out | All series again |
| A paint without a range is in it | No other can be added. "Set its range to mix it." |

## Shelf

- Below the search one row: "Kinds I use", then the types as choices that flow like text. Those in use are marked. More than one can be.
- After a search that left something out, below the results: "12 more in kinds you don't use". A press shows them for this search.
- An owned paint of a kind that is off is in its group, dimmed, with "Not used".
- The choice of a paint elsewhere (area, step, effect, refine) leaves the same paints out, with the same line.

## Texts

| English | Russian |
| :---- | :---- |
| Can't get it | Нет в продаже |
| What to take instead | Что взять взамен |
| Mix it | Смешать |
| Another { series } | Другая из { series } |
| { series }, pure | { series }, без смешивания |
| The other steps are mixed from your paints. | Остальные шаги смешиваются из ваших красок. |
| Instead | Взамен |
| Instead of { paint }: { paints } | Вместо { paint }: { paints } |
| For { steps } steps in { projects } projects | Для { steps } шагов в { projects } проектах (with plural forms) |
| Nothing you can get comes close. | Ничего близкого достать нельзя. |
| Kinds I use | Какими пользуюсь |
| { count } more in kinds you don't use | Ещё { count } среди тех, которыми вы не пользуетесь |
| Not used | Не используется |
| Only { series }, because series are not mixed. | Только { series }: разные серии не смешиваются. |
| Set its range to mix it. | Укажите серию, чтобы смешивать. |
| speedpaint | спидпейнт |
