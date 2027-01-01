# Data Model: When No Paint Comes Close

## `project.json`

The compromises are `recipe` and `alternatives`, and a paint that was taken is `suggested` with `suggested_by_user`, as today.

| Field | Meaning |
| :---- | :---- |
| `steps[].suggested_mix` | New, optional, only with `suggested_by_user`. Ingredients with drops: the suggested paint and one owned paint of its series. Once the suggested paint is owned, this is the recipe of the step. Missing: it is used pure |

## In the core, not saved

**Result for a colour**, one new field

| Field | Meaning |
| :---- | :---- |
| `closer` | At most two paints to buy, each with its recipe: pure, or for the series of the user with one owned paint, that of the user's series first. Only if the verdict is `out_of_reach`. Empty: none gets closer |

`suggested` stays as it is: a paint that is a good match or that the user took. Only it is on the shopping list. A paint in `suggested` is in `closer` too, if it is the closest of its series.

**Best in**: `overall`, `darkness`, `vividness`. Worked out for the recipes of a colour that is not reached, from their colours. A recipe can have several. One that the user mixed may have none.

**Worth a swatch**: owned paints, those used in most steps first, then by code.

## Rules

| Value | Setting |
| :---- | :---- |
| Not reached | No owned recipe within 5 (delta E 2000), as today |
| Large difference | Oklab with a and b doubled, times 100 |
| Hue of a compromise | At most 30° off, if both have a chroma of at least 6 |
| Another paint | Brings at least 4 |
| Second and third way | At most 1.25 times as far as the first |
| Closer in darkness, in vividness | By at least 2, by at least 3 |
| Paint to buy, pure or in its mix | At least 1 closer than every way |
| Mix instead of the pure paint | At least 2 closer, 2 paints, at most 6 drops |
| Shadow | Lightness L' = L - 15, chroma times (L' + 16) / (L + 16) |

- The search for less vivid versions of a worked-out or measured colour comes first, as today. Only what is not reached then gets compromises.
- The first way is the recommended one. Areas do not share paints through a compromise: it stays as it was found, as today for a poor match.
- Done steps and recipes that the user chose stay.
- A paint to buy has to be one that can be got, of a kind in use, with a colour.
