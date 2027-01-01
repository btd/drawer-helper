# Contract: Desktop App

States are in the [spec](../spec.md#user-experience-mandatory). Values are named as in the [foundation](../../010-design-foundation/data-model.md). No new element and no new value.

## Shelf

Button "Swatch sheet" directly after "Refine colours with a photo", with the icon of a printer.

## Page "Swatch sheet"

| Part | Shown |
| :---- | :---- |
| Left | Group "Worth a swatch", then "Other paints": first those with a catalogue colour, then the others, without the types that the user switched off. Cards as on the shelf, all of one size. A card is pressed to choose it or to take it out, and the chosen ones are marked as everywhere |
| Above the groups | "Primer for the light" with the grey paints that fit, as named choices. With only one, its card |
| Right | The page. With several pages, small ones below it, which are pressed to see them large |
| Main button | "Save as PDF" |
| Saved | "Saved as swatch-sheet-2027-01-01.pdf" with "Open" and "Show in folder" |

In a narrow window the page is above the list. The choice stays until the app is closed. Escape goes back to the shelf.

Without a grey primer: "You need a grey primer on your shelf. It shows the light in the photo." with "Add a paint".

## Page for refining

A photo is searched for a sheet when it is opened, here and when it is dropped on the shelf. If saved readings of the same file exist, they are shown as today, and the sheet is not used.

| Part | Shown |
| :---- | :---- |
| Line at the top | "This is your swatch sheet." |
| Photo | The places as if the user had pressed them |
| List | As today: both colours side by side, and a button that removes the place |
| "Is this painted?" | Above the list, for each box that may be empty: the part of the photo, the name, and the button "Yes". Without an answer it is left out |
| A box that was left out, or that counts as empty | Pressing it in the photo measures it with its paint, without asking for a name |
| Left out | "Not painted: Black and Dead White" in one line |
| Not measured | As today, with the reason |
| "Save" | As today. Can be pressed at once |

If a corner or the primer is missing, its sentence is shown above the page for refining as it is today. If the discs of a page are there but its code is not readable: "The sheet cannot be read. …". Any other photo has no message.

When only one paint is refined, which starts from the page of a paint, only its box is taken from the sheet.

## Texts

| English | Russian |
| :---- | :---- |
| Swatch sheet | Лист для выкрасок |
| Worth a swatch | Стоит сделать выкраску |
| Other paints | Другие краски |
| Primer for the light | Грунт для проверки света |
| Save as PDF | Сохранить PDF |
| Saved as { file } | Сохранено: { file } |
| Open | Открыть |
| Paint each box so that no paper shows through. Let it dry. Take a photo of the whole page in even light. | Закрасьте каждую клетку, чтобы бумага не просвечивала. Дайте высохнуть. Сфотографируйте весь лист при ровном свете. |
| This is your swatch sheet. | Это ваш лист с выкрасками. |
| Is this painted? | Здесь есть краска? |
| Yes | Да |
| Not painted: { paints } | Не закрашено: { paints } |
| One corner of the sheet is not in the photo. Take it again with the whole page. | Один угол листа не попал в кадр. Сфотографируйте лист целиком. |
| There are two sheets in the photo. Take one photo of each. | На фото два листа. Сфотографируйте каждый отдельно. |
| No primer on the sheet. Press something neutral in the photo. | На листе нет грунта. Нажмите на что-нибудь нейтральное на фото. |
| The sheet cannot be read. Take a closer photo in focus. | Лист не читается. Сделайте чёткое фото поближе. |
| You need a grey primer on your shelf. It shows the light in the photo. | На полке нужен серый грунт. По нему программа определяет свет на фото. |
