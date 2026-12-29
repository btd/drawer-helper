# Contract: MCP Tool for Planning

Added to the tools of features [001](../../001-find-paint-recipe/contracts/mcp-tools.md) and
[002](../../002-measure-swatch-colours/contracts/mcp-tools.md). Field rules are in [data-model.md](../data-model.md).

## `reference_plan`

Measure areas of a reference picture and plan recipes for them from the user's paints. Saves nothing.

```json
{
  "picture": "/Users/me/knight.png",
  "areas": [
    { "name": "cloak", "surface": "textured",
      "outlines": [[[0.21, 0.30], [0.44, 0.28], [0.47, 0.81], [0.18, 0.84]]] },
    { "name": "armour", "paint": { "vendor": "Vallejo", "code": "72.054" },
      "outlines": [[[0.40, 0.25], [0.60, 0.25], [0.58, 0.55], [0.42, 0.55]]] },
    { "name": "belt", "share": 0.03, "colours": { "base": "#5A3B28" }, "steps": ["base", "highlight"] }
  ]
}
```

**Result**

```json
{
  "areas": [{
    "name": "cloak", "surface": "textured", "share": 0.62, "size": "normal",
    "steps": [{
      "step": "shadow", "source": "measured", "optional": false,
      "original_colour": "#5C17A1", "aim": "#533A67", "less_vivid": true, "original_delta_e": 15.1,
      "verdict": "near", "advice": "usable_mix", "recommended": {}, "alternatives": [], "suggested": null
    }],
    "paints": [], "warnings": []
  }],
  "not_planned": [{ "name": "gem", "message": "…" }],
  "shopping_list": { "needed": [], "optional": [{ "paint": {}, "for": ["cloak shadow"] }] },
  "take_from_shelf": { "needed": [], "optional": [] },
  "alike": [["cloak", "boots", "gloves"]]
}
```

- **Images**: the area picture (JPEG), then the plan picture (PNG).
- **Text order**: shopping list; paints to take from the shelf; per area its size and surface, then its steps in painting
  order with recipe, error and "optional", "worked out" or "less vivid than the picture"; areas hard to tell apart; areas not
  planned; that light is part of the measured colours; the dry-swatch reminder.
- An optional paint is described as "closer to the picture", or "for an optional step", never as needed.
- To correct a plan, send the complete corrected request.
- If no area can be planned, the call is a tool error with the reasons.

## Errors

| Case | Message contains |
| :---- | :---- |
| Picture not found, unreadable or in another format | As for photos in feature 002 |
| No areas, or a name missing or used twice | An example of a correct area |
| Area without outlines, base colour or paint | What to add |
| Outline invalid or too few pixels of its own | Which area, and the correct form or which areas cover it |
| `colours` together with `paint`, or `steps` with a paint that cannot be mixed | Which one to remove |
| Shares above 1, or nothing left for an area with outlines | The sum, and which areas have no share |
| Paint unknown or ambiguous, colour unreadable | As in feature 001 |

A problem with one area puts it in `not_planned`. Problems with the picture, the names or the shares stop the call.

## Parity list

| User action | Tool |
| :---- | :---- |
| Plan a miniature | `reference_plan` |
| Correct the plan | `reference_plan` again |
| Find a metallic or other special paint | `shelf_list`, `paint_search` |

The plugin skill `plan-miniature` guides the agent through all of this. There is no desktop interface in this feature.
