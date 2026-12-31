# Contract: Desktop App, Highlights

Contents and states are in the [spec](../spec.md#user-experience-mandatory). Values are named as in the [foundation](../../010-design-foundation/data-model.md).

## New element: tick card

A small picture to switch on or off. It joins the sheet of all elements.

| Part | Look |
| :---- | :---- |
| Picture | Square, 112, three beside each other in the wide panel; they wrap in a narrow one |
| Tick box | On the picture, upper left, on a `PANEL` ground so that it can be seen on every colour |
| Name | Below, normal text |
| Second line | Small, quiet: "Suggested", or "Will not show on this colour" |

| Rest | Pointer on it | Pressed | On |
| :---- | :---- | :---- | :---- |
| `CONTROL`, empty box | `HOVER` around it | `SELECTED` around it | ticked box and accent ring |

The whole card is the target. Tab reaches each, Space and Enter switch it. Screen readers hear a check box with name, state and second line. A card whose picture is not ready is a plain field with its name, and can be switched.

## Page of an area

Order: name and "Save", colour, **"Highlight"**, name field, "Remove area". "Surface" and "Colours" are gone. The group is there for new areas too.

| When | Line under "Highlight" | Cards | Button |
| :---- | :---- | :---- | :---- |
| No outline | Brush over the part first. | – | – |
| No colour | Choose a colour first. | – | – |
| Suggestion not ready | Measuring… | – | – |
| Offered ones | You can combine them. | offered | "Show the others", if any |
| All off | This area gets one colour. | offered | as above |
| Small, not textured | One colour is enough for such a small area. | – | "Show highlights" |
| Special paint | This paint shines by itself. | – | "Show highlights" |

- After "Show the others" or "Show highlights" all three stay visible until the page is left. A highlight that is on is always visible.
- The first press turns the suggestion into the user's choice.
- The large picture and the cards follow each press, each new colour and each new outline. The old ones stay until the new ones are ready.
- Help text of the group: "The picture shows a direction, not the exact brush strokes." In pictures without a shape, or whose shape is lost, also: "It is guessed from light and dark."

## Project page

| Step | Title | How |
| :---- | :---- | :---- |
| `shadow` | Shadow | Cover the whole area. |
| `base` | Base | Over the shadow. Leave the hollows dark. |
| `base`, no shadow before it | Base | Cover the whole area. |
| `highlight` | Highlight · layers | Thin coats where light falls, each on a smaller place. |
| `dry_brush` | Highlight · dry brush | Wipe the brush almost dry, then brush lightly over raised parts. |
| `edges` | Highlight · edges | Draw a thin line along the edges. |

Russian:

| Step | Title | How |
| :---- | :---- | :---- |
| `shadow` | Тень | Покройте всю область. |
| `base` | Основа | Поверх тени. Углубления оставьте тёмными. |
| `base`, no shadow before it | Основа | Покройте всю область. |
| `highlight` | Высветление · слои | Тонкими слоями там, куда падает свет, каждый меньше прежнего. |
| `dry_brush` | Высветление · сухая кисть | Вытрите кисть почти досуха и легко проведите по выступам. |
| `edges` | Высветление · грани | Проведите тонкую линию по граням. |

A step that was left out because it does not show is named in one line: "Would not show on this colour: Highlight · edges." Other missing steps are not mentioned. Highlights are added on the page of the area.

The bars with an area's colours, in the overview and in the list of areas, show up to five; the base takes the most room.
