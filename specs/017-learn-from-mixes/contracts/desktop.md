# Contract: Desktop App

States are in the [spec](../spec.md#user-experience-mandatory). Only elements and values of the [foundation](../../010-design-foundation/data-model.md) are used.

## Where a mix is measured from

| Place | Part |
| :---- | :---- |
| Step, at the recipe in use, if it has two or more paints | Quiet button "Measure this mix" |
| "Mix it yourself", in a step and for any colour | The same, with two or more paints |

Both open the page for refining with this mix, as "Refine with a photo" does for one paint. The title is the mix. After the neutral place, one press in the photo measures it. Back, and saving, lead to where the user came from. The sentence after saving is shown there, with "Undo".

## Page for refining

| Part | Shown |
| :---- | :---- |
| "What is this?" at a pressed place | Two named choices: "A paint" and "A mix". "A paint" is chosen, as today |
| "A mix" | The mixes of the projects as tiles: colour, and drops with names. All of one size. Below "Another mix": the parts are put together with the same controls as in "Mix it yourself" |
| List, a mix | Drops and names. Below, touching each other and wide: "Expected" and "Yours". Below in words: "Darker and bluer than expected." |
| Notes at a mix | The two sentences of the spec: a paint is not measured yet, or no strength explains it |
| Photo of a sheet | Mixes are there as paints are. "Is this painted?" and "Not painted" name them by their drops |
| Saved | "Saved. Later recipes with Magic Blue and Dead White use it." with "Undo" |

## Page for the sheet

Third group "Mixes of your projects", after the other two. Tiles as above. One is chosen already. Its paints without a measured colour are chosen too, with "For the mix" at their card. The preview shows all. A mix that is measured already says so.

If the user takes such a paint out, it stays out while the mix is chosen.

The text on a sheet has the sentence about mixing only if the sheet has mixes.

## Page of a paint

After "Your measurements", only if the paint is in a measured mix:

| Part | Shown |
| :---- | :---- |
| Heading | "In mixes" |
| Sentence | One of three, without a number |
| Each mix | Drops and names, "Expected" and "Yours", file and date, buttons "Correct" and "Remove". Only the name of a photo is saved, so "Correct" opens "Refine colours", which asks for that photo again and says to press the mix in it |
| A mix that does not fit | "Does not fit your other mixes. Check the drops." or "Counts only for this recipe." |

## At recipes

The mark "Measured mix" at every recipe card and at the recipe in use, in the style of the other marks.

## Changed sentence

The offer after a changed colour says today "The colours of your paints have changed, so this mix now comes out different." It becomes "The program knows more about your paints now: this mix comes out different." It is right for both reasons.

## Texts

| English | Russian |
| :---- | :---- |
| Measure this mix | Измерить эту смесь |
| What is this? | Что здесь? |
| A paint | Краска |
| A mix | Смесь |
| Another mix | Другая смесь |
| Expected | Ожидалось |
| Yours | Ваш цвет |
| { difference } than expected. | По сравнению с ожидаемым: { difference }. |
| As expected. | Как и ожидалось. |
| The colour of { paint } is not measured yet. A swatch of it makes this more exact. | Цвет { paint } ещё не измерен. С её выкраской результат будет точнее. |
| No strength of these paints explains this colour. Check the paints and the drops. | Такой цвет из этих красок не получается. Проверьте краски и число капель. |
| Saved. Later recipes with { paints } use it. | Сохранено. Это учтётся в рецептах с { paints }. |
| Mixes of your projects | Смеси из ваших проектов |
| For the mix | Для смеси |
| Measured already | Уже измерена |
| In mixes | В смесях |
| Stronger in mixes than expected. | В смесях сильнее, чем ожидалось. |
| Weaker in mixes than expected. | В смесях слабее, чем ожидалось. |
| As expected in mixes. | В смесях ведёт себя как ожидалось. |
| Does not fit your other mixes. Check the drops. | Не сходится с другими смесями. Проверьте число капель. |
| Counts only for this recipe. | Учитывается только в этом рецепте. |
| Measured mix | Измеренная смесь |
| The program knows more about your paints now: this mix comes out different. | Программа точнее знает ваши краски: эта смесь получится другой. |
| Mix the drops of a box well, and do not thin them. | Капли для клетки хорошо перемешайте и не разбавляйте. |
