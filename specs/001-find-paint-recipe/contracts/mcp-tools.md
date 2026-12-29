# Contract: MCP Tools

Started with `paint-helper mcp [--data-dir <path>]` over stdio. Stdout carries only protocol messages;
logs go to stderr. Every result has readable text and structured data. Field meanings are in
[data-model.md](../data-model.md).

**Shared inputs**

- `Colour`: `"#133C7D"`, `{"rgb": [19,60,125]}` or `{"lab": [26.1,11.0,-41.5]}`.
- `PaintRef`: `{"vendor": "Vallejo", "code": "72.021"}` or `{"vendor": "Vallejo", "name": "Magic Blue"}`.
  `vendor` may be left out if the rest matches one paint only.

## `recipe_find`

Find how to mix target colours using only paints the user owns, and whether buying a paint makes more
sense.

```json
{ "targets": [
  { "name": "cloak", "colour": "#2F6F73" },
  { "name": "trim", "paint": { "vendor": "Vallejo", "code": "72.024" } }
] }
```

Each target has exactly one of `colour` or `paint`. `name` is optional.

**Result**

```json
{
  "shopping_list": {
    "needed":   [{ "paint": {}, "for": ["trim"] }],
    "optional": []
  },
  "results": [{
    "name": "cloak",
    "verdict": "near",
    "advice": "usable_mix",
    "confidence": "estimated",
    "difference": "slightly duller",
    "recommended": {
      "ingredients": [{ "paint": {}, "drops": 3, "colour_used": "chart" }],
      "predicted_hex": "#35696B",
      "delta_e": 3.1
    },
    "alternatives": [],
    "suggested": null,
    "closest": null
  }],
  "errors": [{ "name": "belt", "message": "..." }],
  "notes": ["72.099 left out: no colour value"]
}
```

- `verdict`, `recommended`, `difference`, `suggested` and `closest` are null when they do not apply.
- Every `paint` is a `ResolvedPaint`, described under `shelf_list`.
- `shopping_list` is present when there are two or more targets.
- Images (PNG): one overview when there are two or more targets, and one comparison per target
  that has a colour value. Each
  shows the target, the recipes and any suggested paint on the same shaded sphere, with a greyscale row.
- The recommended recipe is called "Best available mix" in text and images when it is out of reach.
- Text order: shopping list, then per target the advice, recipe, alternatives and notes. It ends with the
  dry-swatch reminder.
- Estimated purchase advice adds: "Based on chart or photo colours. Compare the pot or a swatch before buying."
- If every target is invalid, the call is a tool error.

## `paint_search`

Find paints in the catalogue and on the shelf by vendor, name or article code.

`{ "query": "magic blue", "limit": 20 }` → `{ "paints": [ResolvedPaint], "total": 1 }`

`limit` is optional, default 20. No match is a normal, empty result.

## `shelf_add`

Put one or more paints on the user's shelf.

```json
{ "paints": [
  { "vendor": "Vallejo", "code": "72.021" },
  { "vendor": "Vallejo", "code": "74.699",
    "details": { "name": "Grey Primer", "product_type": "primer" } }
] }
```

**Result**: one outcome per paint: `added`, `already_owned`, `ambiguous` (with `matches`), `unknown`
(with the `missing` details) or `invalid` (with a `message`, for example an unreadable colour). Recognised paints are saved even if others are not.

## `shelf_update`

Change a paint's details, measured colour or whether the user owns it.

```json
{ "paint": { "vendor": "Vallejo", "code": "72.021" },
  "owned": false,
  "measured_colour": "#1F4E9A",
  "details": { "name": "Magic Blue" } }
```

`details` can have `name`, `range`, `product_type` and `chart_colour`. Only given fields change.
`"measured_colour": null` removes it, and an empty `range` brings back the catalogue's. **Result**: `{ "before": {}, "after": {} }`.

## `shelf_list`

List the paints the user owns and whether each can be mixed. No input.

**Result**: `{ "paints": [ResolvedPaint], "mixable_count": 11 }`

`ResolvedPaint` has `vendor`, `code`, `name`, `range`, `product_type`, `owned`, `mixable`,
`chart_colour`, `measured_colour`, `colour_used` (`chart`, `measured` or `photo`), `photos` and `discontinued`.

## Errors

Business errors are tool results marked as errors, with cause and fix.

| Case | Message contains |
| :---- | :---- |
| Unreadable colour | The accepted forms with an example |
| Unknown paint | The closest matches, and how to add a paint |
| Ambiguous paint | The matches with vendor and code |
| Target paint without a colour that would need mixing | A request for a colour value |
| Invalid shelf file | File, entry and problem |
| Changed during an edit | That nothing was saved, and to try again |
| Save failed | That the previous shelf is intact |

## Parity list

| User action | Tool |
| :---- | :---- |
| Get recipes, advice and shopping list | `recipe_find` |
| Look up a paint | `paint_search` |
| Add one or many paints | `shelf_add` |
| Mark used up, set measured colour, correct details | `shelf_update` |
| See the shelf | `shelf_list` |

Adding paints from photos is the plugin skill `add-paints`. It uses `paint_search` and `shelf_add`.

There is no desktop interface in this feature.
