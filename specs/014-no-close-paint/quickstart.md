# Quickstart: When No Paint Comes Close

Use a copy of the data, never the real folder.

## Automatic checks

```sh
export PATH="$HOME/.cargo/bin:$PATH"
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test --release -p paint-core --test performance -- --ignored
cargo test -p paint-desktop --test screens
```

| Test | Shows |
| :---- | :---- |
| A shelf with the measured colours of the owner and the saved shadow: Royal Purple, Night Blue, Hexed Lichen, with these names. To buy: Triumphant Navy and Imperial Blue | SC-001 |
| `#00FF40`: Bile Green with Jade Green to buy. Taken, then Bile Green is added to the shelf: the step uses the mix | FR-003 |
| Colours that are reached: recipes and advice as before the change | SC-002 |
| Shadows of 110 paints: at least 90 within 5. Hue and lightness as specified | SC-003, FR-008 |
| A project with open, done and finished parts: only the paints in use without a measured colour | SC-004 |
| A project with 20 colours that are not reached opens in less than 0.5 s | SC-005 |
| 100 colours that are not reached: app state and tool give the same paints and names | SC-006 |
| Every limit in the [data model](./data-model.md#rules), just inside and just outside | FR-002, FR-005 |
| Given colours are not changed | FR-009 |
| Each row of the [parity table](./contracts/mcp-tools.md#parity) | FR-012 |

## In the real app, with a copy of the owner's project

| Step | Expected |
| :---- | :---- |
| Open the shadow of "Area" before planning again | The sentence, own ways with names, two paints to buy |
| Press Imperial Blue | It is on the shopping list. "Undo" takes it back |
| Change the base colour a little | The shadow is less vivid. Night Blue is recommended |
| Open the base | Hexed Lichen, "No paint you can buy gets closer." |
| Open the shelf | The line names Night Blue, Black and Dead White |
| Open Night Blue | "Catalogue colour" |

## Through the agent

| Say | Expected |
| :---- | :---- |
| "Find a recipe for #130747" | "Nothing owned is close" first, picture, two paints to buy |
| "Take Imperial Blue for the shadow" | Saved, seen in the open app |
| "Which paints should I swatch?" | The same three |

## By the owner

Look at five such colours, and say which way you would take (SC-007).
