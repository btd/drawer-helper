# Quickstart: Validate Swatch Measuring

Tool inputs and outputs are in [contracts/mcp-tools.md](contracts/mcp-tools.md). Setup is the same as in
[feature 001](../001-find-paint-recipe/quickstart.md#setup).

## 1. Automated checks

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo test --release -p paint-core --test performance -- --ignored
```

Expected: all pass. The last command covers SC-003.

## 2. Walk through with an agent

Use a copy of the shelf in a separate `--data-dir`, and the example card.

| Say | Expect |
| :---- | :---- |
| "Measure these", with the example card | The agent asks once what the grey tiles are, then shows 18 tiles, their colours and the check picture. Nothing is saved |
| "Yes, save them" | 18 paints updated, with the largest changes named |
| "How do I mix #2F6F73?" | The recipe says "photo colour" for measured paints |
| The same photo again | The agent says it was saved before; no reading is added |
| "72.024 was wrong, it is 72.025", for a tile saved under a wrong code | The photo is saved again; the wrong paint loses the reading |
| "How well do you know 72.025?" | Its reading, photo, date and chart colour |
| "The primer is really #B4B4B6" | How many other paints changed |
| "Remove that photo" | All paints go back to their chart colour |

## 3. Windows and WSL

Repeat the first two rows on Windows. In WSL with the Windows program, give a photo from the Linux file system:
the agent converts the path with `wslpath -w`.
