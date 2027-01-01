# Contract: MCP Tools

24 tools, none new. What is not named here stays.

## Changed

| Tool | Change |
| :---- | :---- |
| `recipe_find`, `reference_plan`, `project_open`, `project_replan` | For a colour with verdict `out_of_reach`: `best_in` and `difference` in words at each recipe, and `closer` with up to two paints to buy, each with code, `owned: false`, its `recipe` if it is for a mix, where its colour is from and `difference` in words. The text starts with "Nothing owned is close." |
| Their pictures | Such a colour has a row (for a plan or a project in a picture of its own, without done steps): wanted colour beside each way and each paint to buy, with the names. Paints to buy are marked "not owned" |
| `project_update` | New input `buy: [{ "area" or "effect", "step", "paint", "with" }]`. The step waits for this paint, and it is on the shopping list. `with`, optional: `{ "drops": 2, "paint": …, "paint_drops": 1 }`, the drops of the paint to buy, and one owned paint of the same series with its drops. Without it, the paint is used pure. Error for a paint that is owned, marked as unavailable, of a kind that is off, without a colour or not for mixing. Error for a step that is done or uses a paint as it is |
| `swatch_list` | `worth_a_swatch`: paints with the projects that use them. With a sentence, if there are any |

A way from the shelf is chosen with `recipes`, as today. `project_undo` takes both back.

**Advice** `not_reachable` stays as a value. Its text is no longer "Neither your paints nor a paint to buy come near", but one of:

- "Nothing owned is close. Closer, but no match: Vallejo 72.020 Imperial Blue (chart colour, not owned) or The Army Painter WP3019 Triumphant Navy (chart colour, not owned)."
- "Nothing owned is close. Closer, but no match: 2 drops Vallejo 72.122 Bile Green (chart colour, not owned) + 1 drop Vallejo 72.026 Jade Green (photo colour)."
- "Nothing owned is close, and no paint to buy gets closer."

With advice `buy`, which means that a paint to buy is within 5: "Nothing owned is close. Buy a match: Vallejo 72.020 Imperial Blue (chart colour, not owned)." Then those that are only closer, as above. For a paint that the user took, "Waits for" and the paint or its mix.

## Instructions of the agent

In the server and in the skills `plan-miniature`, `paint-project` and `measure-swatches`:

- If nothing owned is close, say so first and show the picture. Let the user choose by eye. Do not argue with numbers.
- A paint in `closer` is no match. Do not say which of two is better if they are about equal: their colours are from a catalogue.
- Do not ask for swatches. If the user asks which are worth it, name only those in `worth_a_swatch`.

## Parity

| Outcome | App | Tool | Test |
| :---- | :---- | :---- | :---- |
| Nothing is close, what to buy, compromises | Press the colour | `recipe_find`, `project_open` | Same paints and names for 100 colours |
| Take an own way | Press the tile | `project_update` with `recipes` | As before |
| Take a paint to buy | Press the tile | `project_update` with `buy` | Set in one, read in the other |
| Measured or from the catalogue | At the paint | Every paint in an answer | Same |
| Worth a swatch | Line on the shelf | `swatch_list` | Same paints |
