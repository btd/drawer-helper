# Data Model: Find a Paint Recipe

## Colour

A value stored in the form it was given (FR-003).

| Form | Example | Rules |
| :---- | :---- | :---- |
| hex | `"#133C7D"` | 3 or 6 digits, `#` optional on input |
| rgb | `{"rgb": [19, 60, 125]}` | sRGB, whole numbers 0 to 255 |
| lab | `{"lab": [26.1, 11.0, -41.5]}` | CIELAB, D65; L from 0 to 100 |

All comparisons use CIELAB calculated on demand, at full precision. A colour outside sRGB is marked as
approximate when drawn.

## Catalogue paint (read-only, all `data/catalogue/*.json`)

The files are put into the program when it is built, without naming them in the code. All `catalogue/*.json` of the data folder are added when the paints are read. Of a paint in several lists the last one counts: first the built-in ones, then the user's in the order of their names.

| Field | Notes |
| :---- | :---- |
| `vendor`, `code` | Identity, for example `Vallejo` + `72.021` |
| `name`, `range` | Name is searchable, not unique |
| `product_type` | See mapping below |
| `chart_colour` | Optional; missing where the colour source has none |
| `discontinued` | Still usable if owned; never suggested for purchase |

**Product type mapping.** Only `matte` and `satin` can be mixed.

| Source | Product type |
| :---- | :---- |
| Game Color, Model Color, Panzer Aces, Squidmar Color, other brush-on "acrylic" | `matte` |
| Game Air, Model Air, Mecha Color, Premium Airbrush | `airbrush` |
| Any fluorescent range | `fluorescent` |
| metallic, wash, ink, primer, varnish, effect | same name |
| speedpaint | `contrast` |
| other | `other` |

Airbrush paints are thinner, so equal drops do not hold equal pigment. Fluorescents emit light, which
the mixing model does not cover. They stay searchable and can be owned, and matching one gives "use it" or
"buy it".

## Shelf (`<data-dir>/shelf.json`)

```json
{
  "version": 1,
  "paints": [
    {
      "vendor": "Vallejo",
      "code": "72.021",
      "owned": true,
      "measured_colour": "#1F4E9A"
    },
    {
      "vendor": "Vallejo",
      "code": "74.699",
      "owned": true,
      "details": { "name": "Grey Primer", "product_type": "primer" }
    }
  ]
}
```

| Field | Rules |
| :---- | :---- |
| `version` | Required, on the file itself. Must be 1; any other value is an error |
| `vendor`, `code` | Required; unique together. Vendor compares without case |
| `owned` | Required. `false` keeps the entry and its measured colour |
| `measured_colour` | Optional. Never changes the chart colour (FR-015) |
| `details` | `name`, `range`, `product_type`, `chart_colour`. Name and type are required for a paint outside the catalogue; for a catalogue paint it holds only corrected fields |

Unknown fields and invalid values are errors naming the file and the entry.

**Resolved paint** = catalogue paint + `details` + `owned` + `measured_colour`. Its *effective colour* is
the measured colour if set, otherwise the chart colour.

**Ownership**: not on shelf → owned → used up → owned again. Entries are never deleted.

## Recipe

| Field | Rules |
| :---- | :---- |
| `ingredients` | 1 to 3 different owned, mixable paints, each with whole `drops` |
| total drops | At most 6, lowest terms; a single paint is 1 drop |
| `predicted` | Colour from `PigmentMixer` |
| `delta_e` | CIEDE2000 from the target |

**Choosing** (margin = 1.5):

1. Find the closest recipe for 1, 2 and 3 paints. Ties: fewer drops, then lowest codes.
2. Drop the 3-paint recipe unless it beats the better of the other two by at least the margin.
3. Recommend the simplest remaining recipe that has the same verdict as the closest remaining one and that
   no more complex remaining recipe beats by at least the margin.
4. The others are alternatives, unless they have more paints without being closer.

## Target result

| Field | Values |
| :---- | :---- |
| `verdict` | `close` (≤ 2), `near` (≤ 5), `out_of_reach` (> 5 or no recipe), from the recommended recipe. Empty for a target paint that cannot be mixed |
| `advice` | `mix`, `usable_mix`, `buy`, `not_reachable`, `use_owned`, `discontinued` |
| `confidence` | `measured` or `estimated` |
| `difference` | Words for lightness, colourfulness and hue, when there is a recipe and it is not `close` |
| `suggested` | Paint to buy, with `delta_e`. The paint on the shopping list, if that is a stand-in |
| `closest` | Only with a stand-in: the closest candidate, with `delta_e` |

A purchase candidate is unowned, matte or satin, not discontinued and has a colour.

| Situation | Advice |
| :---- | :---- |
| Target paint cannot be mixed, owned | `use_owned` |
| Target paint cannot be mixed, not owned | `buy`, or `discontinued` if it is no longer sold |
| `close` | `mix` |
| `near` | `usable_mix`; candidate named if closer by the margin |
| `out_of_reach`, candidate ≤ 5 and closer by the margin | `buy` |
| `out_of_reach`, otherwise | `not_reachable` |

An empty or unmixable shelf counts as out of reach with no recipe, and any candidate counts as closer by
the margin. The text starts with how to add paints. A target without a colour value gets no image.

## Shopping list

- **Needed**: covers every target with advice `buy`. A candidate covers a target if its error is at most
  5, at least the margin better than the best mix, and within the margin of that target's closest
  candidate. Choose the fewest paints, then the lowest total error, then lowest codes. Unowned paints
  requested directly that cannot be mixed are always needed, unless discontinued.
- **Optional**: candidates named under `usable_mix`, except for targets a needed paint covers equally
  well (by the same rule, compared with the mix).
- Each paint appears once with all its targets.
- A target covered by a stand-in gets it as `suggested`, and its own closest candidate as `closest`.
