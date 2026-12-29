# Quickstart: Plan Paints from a Reference Picture

## 1. Automated checks

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo test --release -p paint-core --test performance -- --ignored
cargo build --release
```

Expected: all pass. The fourth command covers SC-003. The last one updates the program that the plugin starts.

## 2. Walk through with an agent

Use a copy of the shelf in a separate `--data-dir` and a picture of a miniature with cloth, metal
and small details. A computer-made picture is enough; no real render is needed.

| Say | Expect |
| :---- | :---- |
| "I want to paint this", with the picture | Both pictures, a shopping list, and shadow, base and highlight per area in this order. The agent asks only about metal or which miniature |
| Look at the area picture | Every outline lies on its area; the names are readable |
| "The armour is flat" | Its base stays, and its shadow and highlight become optional |
| "The belt has a clear texture" | The belt has a base and a highlight |
| "Make the cloak the colour of 72.024" | The cloak changes, the other areas keep their colours and offered recipes |
| "Leave out the stand" | The area is gone, and the shopping list fits |
| "What do I have to buy?" | Paints that only come closer to the picture are called optional |

Afterwards, `shelf.json` and `swatches.json` in the test folder are unchanged.
