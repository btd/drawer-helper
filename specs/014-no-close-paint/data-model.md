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

`suggested` stays as it is: a paint that is a good match or that the user took. Only it is on the shopping list. If the verdict is `out_of_reach`, a paint in `suggested` is the one of its series in `closer`, pure or in its `suggested_mix`, and stands in the place of its series, so that nothing moves when it is taken.

**Best in**: `overall`, `darkness`, `vividness`. Worked out for the recipes of a colour that is not reached, from their colours. A recipe has two if it is both the closest in darkness and the most vivid. If no recipe is clearly better than the closest overall, that one has only this name. One that the user mixed may have none.

**Worth a swatch**: owned paints, those used in most steps first, then by code.

## Rules

| Value | Setting |
| :---- | :---- |
| Not reached | No owned recipe within 5 (delta E 2000), as today |
| Large difference | Oklab with a and b doubled, times 100 |
| Hue of a compromise | At most 30° off, with a chroma of at least 6. A wanted colour with a chroma below 6 is a grey and has no such limit |
| No recipe with the hue | The closest without the hue rule, alone |
| Another paint | Brings at least 4 |
| Second and third way | At most 1.25 times as far as the first |
| Closer in darkness, in vividness | By at least 2, by at least 3 |
| Paint to buy, pure or in its mix | At least 1 closer than every way |
| Mix instead of the pure paint | At least 2 closer, 2 paints, at most 6 drops |
| Shadow | Lightness L' = L - 15, chroma times (L' + 16) / (L + 16) |

- The search for less vivid versions of a worked-out or measured colour comes first, as today. Only what is not reached then gets compromises.
- The first way is the recommended one. Areas do not share paints through a compromise: it stays as it was found, as today for a poor match.
- Done steps and recipes that the user chose stay. A chosen recipe that is not within 5 keeps the advice `not_reachable`.
- A way that the user takes ends the waiting for a paint, unless that paint is a match.
- If the owned paint of `suggested_mix` is not owned any more, the mix is dropped and the step is planned again.
- Steps that differ only in `suggested_mix` are different.
- "Can't get it" offers the closest overall way for such a colour. The page for an own mix shows the same ways as the page of a colour.
- A paint to buy has to be one that can be got, of a kind in use, with a colour.
