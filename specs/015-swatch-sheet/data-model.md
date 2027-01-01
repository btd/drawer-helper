# Data Model: Printable Swatch Sheet

No saved file of the application changes. A measured sheet is saved in `swatches.json` as any other photo.

## SwatchSheet

What is printed.

| Field | Rule |
| :---- | :---- |
| `primer` | An owned paint. Its colour is known, neutral, lightness below 85 and not too dark for a reference |
| `paints` | 1 or more owned paints, without the primer, each once, in the order given. 32 on each page |
| `note` | The text at the top. The app gives it in its language, the agent in the language of the user |

Default of `primer`: the paint reference of the last saved photo, if it fits the rule. Otherwise the only owned paint of type primer that fits it. Otherwise the user chooses.

Default of `paints`: `worth_a_swatch` of feature 014, in its order.

## SheetCode

The text in the code of a page.

```text
PH1:VALLEJO:74.601:72.019+051+001:THE ARMY PAINTER:WP3001P
```

| Part | Rule |
| :---- | :---- |
| `PH1` | Kind and version. Another version is reported as made by a newer program |
| Maker and codes | In turn, separated by `:`. Codes of one maker are separated by `+`. The first code is the primer, the others are the boxes row by row from the left, without the corners |
| Short code | A code that is shorter than the one before replaces the end of it: `72.019+051` is 72.019 and 72.051. A code that is really shorter starts with `*` |
| Letters | Capital. Makers and codes are compared without case, as today. `%`, `:`, `+` and `*` inside of a name are written as `%` and two hexadecimal digits for each byte |

Writing and reading again gives the same paints, for every owned list. An unreadable text that starts with `PH1` is a damaged code, never a guess.

## FoundSheet

What is found in a photo. Not saved.

| Field | Meaning |
| :---- | :---- |
| `primer` | The paint, and the areas of up to four painted places |
| `boxes` | For each: paint, area, and `state` |

`state`: `painted`, `empty`, `unsure` (the user is asked).

A known paint is measured and saved, also if it is not on the shelf. An unknown one stays in `boxes`: it is shown with its code and not saved.

## SheetProblem

| Problem | When |
| :---- | :---- |
| `NoSheet` | No code of this program in the photo, and no discs of a page |
| `CornerMissing` | A code, but not all four discs |
| `SeveralSheets` | More than one readable code of this program. If only one is readable, that sheet is measured |
| `NewerSheet` | As above |
| `Unreadable` | A damaged code, or no readable code but four discs that fit the corners of a page |
| `NoPrimer` | No primer place can be used |
