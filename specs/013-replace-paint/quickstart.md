# Quickstart: Several Ways to a Colour, and Replacing a Paint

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
| Shelf with all paints of both makers, 1,000 random colours, no recipe with two series. Same for hand mixes in the app and in both tools | SC-002 |
| A shelf like the owner's: recommended recipes as saved before the change | SC-003 |
| Each of the 216 is found by name and code, added and removed | SC-004 |
| 235 colours: at least 40 % have two different recipes, and each pair keeps the rule | SC-006 |
| The same colours: nothing of a kind that is off is named | SC-007 |
| Each of the 38 paints taken away: at least one way within 5 | [research](./research.md#3-what-is-close-enough-for-a-replacement) |
| Replacements for a project with 20 open steps, in less than 0.5 s | SC-001 |
| A shelf file of today reads the same | FR-013 |
| Each row of the [parity table](./contracts/mcp-tools.md#parity) | FR-011 |

Instead of 1,000 colours on the full shelf, one test shows that the search forms no mix of two series at all. Random colours run on a smaller shelf, so that the tests stay fast.

## In the real app

| Step | Expected |
| :---- | :---- |
| Open a colour of a project | Up to four recipes with different main paints |
| Take Moon Yellow off the shelf, open the shopping list | It is there for the steps that need it |
| "Can't get it" | Tiles, wanted colour beside each |
| Press "Warpaints Fanatic, pure" | Warped Yellow or another is on the list instead. "Undo" brings Moon Yellow back |
| Add that paint to the shelf | The step uses it |
| Mix by hand with Magic Blue | Only Game Color can be added |
| Search "green" | No airbrush paints, one line with their number |
| Switch airbrush on | They are found |

## Through the agent

| Say | Expected |
| :---- | :---- |
| "Moon Yellow is sold out everywhere" | Marked, image, own mix first if there is one |
| "Take the Warpaints one" | Saved, list changed, seen in the open app |
| "Mix Matt White from Warpaints into my Magic Blue" | It says why not |
| "I don't use inks" | Switched off |
