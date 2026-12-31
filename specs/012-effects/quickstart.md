# Quickstart: Effects

Use a copy of the data, never the real folder.

## Automatic checks

```sh
export PATH="$HOME/.cargo/bin:$PATH"
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test --release -p paint-core --test performance -- --ignored effects     # each effect, whole picture and one stroke
cargo test --release -p paint-desktop --test performance effects                # SC-002, from the end of a stroke to the picture
cargo test -p paint-desktop --test screens                                      # sheet and all screens
```

| Test | Shows |
| :---- | :---- |
| All 50 pairs of effect and material, no material, metallic base | SC-003 |
| Chips and rust on a generated box, grooved plate and ball | SC-004 |
| A second stroke beside the first; every pixel below the first is the same | FR-006 |
| Recipes with a shelf like the owner's: matte paints, four metallics, no weathering paint | SC-006, table in [research.md](./research.md#4-which-recipe-an-effect-starts-with) |
| The same with an empty shelf, and with one without metallics | Rules for buying, no metal step |
| Project files from before this feature: read, written again, same content and version 1 | SC-007 |
| Each row of the [parity table](./contracts/mcp-tools.md#parity), through a client in process and the state of the app | FR-020 |

## In the real app, with the owner's model

| Step | Expected |
| :---- | :---- |
| Open a project without effects | One line "Effects" with "Add effect". Picture as before |
| Add effect, Mud, one stroke over the boots | Mud on the boots after two presses and one stroke (SC-001) |
| Choose "A little", then "A lot" | Same strokes, less and more |
| Erase half, then "Undo" | Half gone, then back |
| Rust over armour and cape, cape is cloth | Only the armour. "Skipped: cape (cloth)." |
| Say that the cape is metal, then cloth again | Rust comes and goes |
| Glaze over a black area | "Not here: too dark" |
| Chips on armour, say metal | A second step with Silver as it is |
| Done, look at the project page | Glaze, chips, rust, mud, blood in this order, each with recipe and how |
| "Clean" | The model as before |
| Undo | The whole visit is taken back |
| Page of an area: erase edges on one half, save | Gone there only. Same recipe |
| Switch shadow on and off on an area with one colour | Steps follow |
| Outline and effects in a plain render | Works, less exact, the help text says so |

## Through the agent

| Say | Expected |
| :---- | :---- |
| "Make the boots muddy and let the fighter rust a bit" | Two effects, the picture, no questions about materials |
| "How would it look with effects?" | One image of the choices |
| "Rust on the cape" | Why not. Nothing changed |
| "Plan this miniature" | No effects, and none offered |
