# Contract: Desktop App, Effects

Contents and states are in the [spec](../spec.md#user-experience-mandatory). Values are named as in the [foundation](../../010-design-foundation/data-model.md). No new element: small pictures are the tick card of feature 011. For "how much" it has no tick box, only the ring, because exactly one is chosen. The sheet shows both.

## Project page

Below the areas, only if at least one area is outlined and has a colour:

| When | Shown |
| :---- | :---- |
| No effects | Heading "Effects" with the button "Add effect", below the list of areas |
| Effects | The same, and a row for each with colour and name. A press opens its page. Below the recipes of the area: for each effect its name with a pencil, and for each step large colour, title, how and recipe, as steps of areas |
| Window narrower than 700 | The list of effects stands below the recipes |
| All five are there | No button |

With effects, the bar at the picture gets the choice "With effects" / "Clean". It starts with "With effects" and is not saved. It is there for a single picture and for the overview.

**"Add effect"** opens, at the top of the recipes and with "Cancel", cards for the effects that are not there yet:

| Card | Second line |
| :---- | :---- |
| Glaze | Bright colours |
| Chipped paint | Metal, plastic, wood |
| Rust | Metal |
| Mud | All but light and glass |
| Blood | All but light |

An effect that suits no area of the picture has the line "Nothing here suits" and stays usable, because a material can still change. A press opens its page with "Brush on" chosen.

## Page of an effect

Panel, from top to bottom:

| Part | Content |
| :---- | :---- |
| Heading | Name, "Remove", "Done" |
| Line | "Brush over the picture where you want it." until the first stroke. After it, only if something was skipped: "Skipped: cape (cloth)." |
| How much | Three cards: "A little", "Some", "A lot" |
| Colour | Large square for each step, with its recipe, worked out in the background while the page is open. A glaze has none before the first stroke. A press opens the choice of a colour, as for areas |
| Made of | The areas of this picture: colour, name, material or "Not said". A press opens the ten materials and "Not said" as choices in place. Areas that do not suit are dimmed and have the reason instead of a hint |

Bar at the picture: choice "Brush on" / "Erase", and the button "Undo". Pictures of the project below, as for outlines; strokes are only on the shown one.

| Situation | Behaviour |
| :---- | :---- |
| While brushing | A light trace of the brush follows the pointer. The effect appears after the stroke ends |
| The effect is being worked out | The trace stays until then. Brushing on is possible |
| Leaving with changes that are not saved | Does not ask. What was brushed is still there when the page is opened again, as on the page of an area |
| Saved by someone else meanwhile | As the page of an area |
| No shape | Help text: "The shape is guessed from light and dark." |
| It hardly differs | "Hardly differs from the colour below." at the colour |

The brush is 64 wide on the screen, four times the brush for outlines, because effects cover boots and bases. It gets smaller on the model when the window shows it larger. For highlights in places it stays 16.

| Reason | Text, at most four words |
| :---- | :---- |
| Material | Not here: cloth |
| Too dark | Not here: too dark |

## Page of an area

The group "Highlight" becomes **"Shadow and highlight"** and starts with the card of the shadow. It is drawn alone on the base, as the others.

- Shadow and highlights are switched independently. The first highlight brings the shadow with it, unless the user switched it off on this page or the area is saved with a highlight and without a shadow. An area that is saved with one colour gets it.
- With all off, the area gets one colour.
- A highlight that is on has inside its card, below its name, a quiet button with a brush and "Only in places". It turns the brush at the picture to this highlight: "Brush on" / "Erase", with "Back to the outline" beside it.
- After strokes, the second line of the card is "In places".
- Erased everywhere: "Shows nowhere".

## Texts

| Key | English | Russian |
| :---- | :---- | :---- |
| Effects | Effects | Эффекты |
| Add effect | Add effect | Добавить эффект |
| Names | Glaze, Chipped paint, Rust, Mud, Blood | Лессировка, Сколы краски, Ржавчина, Грязь, Кровь |
| How much | How much | Сколько |
| | A little, Some, A lot | Немного, Средне, Много |
| Made of | Made of | Материал |
| | Not said | Не указан |
| Materials | Metal, Plastic, Wood, Cloth, Leather, Skin, Fur, Stone, Glass, Light | Металл, Пластик, Дерево, Ткань, Кожа (материал), Кожа, Мех, Камень, Стекло, Свет |
| Reasons | Not here: cloth. Not here: too dark | Не здесь: ткань. Не здесь: слишком тёмное |
| Switch | With effects, Clean | С эффектами, Чисто |
| Brush | Brush on, Erase | Нанести, Стереть |
| Shadow and highlight | Shadow and highlight | Тень и высветление |
| Only in places | Only in places | Не везде |

**How to put it on**, in the core for the agent and in the texts of the app, at most 12 words:

| Step | English | Russian |
| :---- | :---- | :---- |
| Glaze | Thin the paint until almost clear. Brush over, more in the shade. | Сильно разбавьте краску. Проведите тонким слоем, в тени гуще. |
| Chips · dark | Dab dark spots on the edges with a piece of sponge. | Кусочком губки нанесите на грани тёмные пятнышки. |
| Chips · metal | Put smaller spots of metal inside the larger dark ones. | Внутри крупных тёмных пятен поставьте пятнышки металла поменьше. |
| Rust · dark | Thin the paint. Pull it down from hollows and joints. | Разбавьте краску. Тяните её вниз от углублений и стыков. |
| Rust · light | Add a few small spots where the rust is thickest. | Добавьте мелкие пятна там, где ржавчина гуще всего. |
| Mud | Dab thick paint on with an old brush, more in hollows. | Набивайте густую краску старой кистью, в углублениях больше. |
| Blood, gloss varnish owned | Flick drops off the brush. When dry, cover with gloss varnish. | Стряхните капли с кисти. Когда высохнут, покройте глянцевым лаком. |
| Blood, none owned | Flick drops off the brush. They dry matt without gloss varnish. | Стряхните капли с кисти. Без глянцевого лака они высохнут матовыми. |
