# Quickstart: Highlight Techniques

Use a copy of the data, never the real folder.

## Automatic checks

```sh
export PATH="$HOME/.cargo/bin:$PATH"
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test --release -p paint-core --test performance -- --ignored paints_highlights   # SC-004
cargo test --release -p paint-desktop --test performance highlights                     # SC-004, from a press to the picture
cargo test -p paint-desktop --test screens                 # sheet with the tick card, all screens
```

| Test | Shows |
| :---- | :---- |
| Surfaces of generated shapes: ball, box, plate, cylinder, folds, fine roughness, small box | SC-003, table in [data-model.md](./data-model.md) |
| The same ball and box at zoom 1, 2 and 3 | The surface does not depend on the zoom |
| Edges and dry brush on box and grooved plate | SC-005 |
| A project file from before this feature, opened, planned again with `use_shelf` | SC-007, same steps |
| Highlights set by the agent, read by the app's state, taken back | Parity, FR-023 |

## With the owner's model

Not in the repository, so this is done by hand. Pictures from four sides, one area each for armour, cape, smoke, fighter, troopers, lightsaber, eyes. Expected: edges, layers, dry brush, edges, edges, layers, none.

## In the real app

| Step | Expected |
| :---- | :---- |
| Outline the smoke in a picture of the model, choose a colour | Dry brush is ticked and marked "Suggested"; edges are not shown |
| Press "Show the others", then edges | Both are ticked; the large picture shows light lines over the grain |
| Save | Steps: shadow, base, dry brush, edges, each with how to do it |
| Outline an eye | "One colour is enough for such a small area." |
| Outline an area in a plain render | All three, layers ticked |
| Choose white as colour | The cards say what will not show |
| Look at the overview and at "Black and white" | The highlights are there and can be told apart |
| Agent: "only edges on the armour" | The app shows the same |
| Agent: "how would the cape look dry brushed?" | One image with three small pictures |
| Open an old project, buy a paint, "Update these steps" | The same steps as before |
