# Data Model: Several Ways to a Colour, and Replacing a Paint

Files of today stay valid as they are. An older program will refuse a file with a new field; that is accepted.

## `shelf.json`

```json
{ "version": 1,
  "kinds_off": ["speedpaint", "airbrush"],
  "paints": [
    { "vendor": "Vallejo", "code": "72.043", "owned": false, "unavailable": true },
    { "vendor": "The Army Painter", "code": "WP3001", "owned": true } ] }
```

| Field | Meaning |
| :---- | :---- |
| `kinds_off` | New, optional. Types of paint that are not used. Missing: speedpaint and airbrush. `[]`: all are used |
| `paints[].unavailable` | New, optional. The user cannot get it. Allowed for owned and other paints. Stays when `owned` changes |

**Type of a paint**: matte, satin, metallic, wash, ink, primer, varnish, effect, **speedpaint** (was `contrast`), airbrush, fluorescent, other.

## `project.json`

| Field | Meaning |
| :---- | :---- |
| `steps[].suggested_by_user` | New, optional, `true` only with `suggested` and advice `buy`. The user took this paint instead of another one. Planning again keeps it, as it keeps a recipe the user chose. An earlier choice of a recipe ends: its `from` is `tool` again, so that the step waits for the paint |

## `data/catalogue/army-painter.json`

New, same fields as `vallejo.json`. 216 paints, vendor "The Army Painter", codes WP3001 to WP3216 without the "P" of the shop, ranges "Warpaints Fanatic", "Warpaints Fanatic Metallic", "Warpaints Fanatic Wash" and "Warpaints Fanatic Effects".

A code with "P" at its end is found too.

## In the core, not saved

**Series**: maker and range. None without a range; such a paint is never mixed.

**Known paint**, two new facts: `in_use` (its kind is not off) and `unavailable`.

| A paint is | Recipes | Advice to buy, replacement | Search |
| :---- | :---- | :---- | :---- |
| of a kind that is off | no | no | left out, counted |
| unavailable and owned | yes | no | yes |
| unavailable, not owned | no | no | yes |
| of another series than the one to buy | with its own series only | only as "pure" replacement | yes |

**Replacement** of a paint

| Field | Meaning |
| :---- | :---- |
| `steps` | Open steps that need the paint, with project. Empty: the colour of the paint itself |
| `ways` | In this order, each only if for every step it is within 5, or not further from the wanted colour than what is planned with the paint: `mix`, `same_series`, `other_series` |

**Way**: for `mix` a recipe for each step, otherwise one paint to buy. Steps that the paint does not come near, often the shadow, use the own mix if that is near; otherwise the paint is not offered. The paint that leaves the fewest steps to be mixed is taken, then the one with the smallest largest difference. Each way has the step where it differs most, and the difference in words; for a paint only the steps that use it count.

For a metallic, wash, ink, varnish, primer or effect: no `mix`; the others are the closest paint of the same type from the same maker, and from the other maker. Without a colour there is nothing to compare, so only a paint of the same type and name is offered.

**Rules**

- An owned paint that is close enough is a `mix` with one paint.
- A way never uses the paint itself, an unavailable or discontinued one, or a kind that is off.
- Taking a way changes every open step of the chosen projects that needs the paint. Done steps stay.
- A paint that is used as it is, such as a metallic, is also replaced in the input of its area or effect. Planning again then keeps the new one. No mark is needed.
- After taking, the paint is no longer on the list for these steps, also not as optional.
- Each project is one change with its own undo. If one was changed by someone else meanwhile, it is left out and named.
