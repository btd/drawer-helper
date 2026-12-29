# Quickstart: Save Paint Plans as Projects

## 1. Automated checks

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo test --release -p paint-core --test performance -- --ignored
cargo build --release
```

Expected: all pass. The fourth command covers SC-004. The last one updates the program that the plugin starts.

## 2. Walk through with an agent

Use a copy of the shelf in a separate `--data-dir`, and a front and a back view of one miniature. Computer-made pictures are enough.

| Say | Expect |
| :---- | :---- |
| "I want to paint this", with both pictures | One plan. Each area names its picture. Two area pictures and the plan picture |
| "Save this as Knight" | Saved, with areas, steps and paints to buy in a few lines |
| Delete the original pictures. New conversation: "Open the knight" | The same recipes and all pictures |
| "The cloak shadow is done" | Marked, and the next step is named |
| New conversation: "What's next on the knight?" | The cloak base with its recipe |
| "I used 2 drops of 72.015 and 1 of 72.021 for it" | The recipe is recorded as the user's own, with predicted colour |
| "The armour is flat" | Only the armour changes; the cloak shadow stays done |
| Take a paint of the plan off the shelf. "Open the knight" | The affected steps are named, and the recipes are unchanged |
| "Update it" | The changes are shown first, and saved after a yes |
| "Add this photo of my model", with a picture | Added with a label; the plan is unchanged |
| "What do I need for all my projects?" | One list with the project, area and step of each paint |
| "Delete the knight" | The agent asks first. Afterwards the folder is gone |

Afterwards, `swatches.json` is unchanged, and `shelf.json` differs only by the paint taken off.
