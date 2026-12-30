# Quickstart: Plan and Change Projects in the App

Use a separate data folder, never the real shelf.

## Prepare

```sh
export PATH="$HOME/.cargo/bin:$PATH"
D=$(mktemp -d); cp ~/.paint-helper/shelf.json ~/.paint-helper/swatches.json "$D"/
cargo build --release
```

## Automatic checks

```sh
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test --release -p paint-core --test outline -- --include-ignored      # SC-003, SC-004
cargo test --release -p paint-core --test performance -- --include-ignored
cargo test -p paint-helper --test parity                                    # SC-006, SC-008
cargo test -p paint-helper --no-default-features
```

## By hand in the app

`target/release/paint-helper --data-dir "$D"`

| Step | Expected |
| :---- | :---- |
| "New project", name, a render, "Create project" | The picture waits for the first stroke |
| Brush over a part, name it, "Show recipes" | Recipes from dark to light, within a minute of the start (SC-001) |
| "Add area" in a grey render, then add a picture found on the internet and point at a colour in it | The outline stays; the recipes are for that colour |
| "Add area" with single clicks only; another one with the keyboard only | The same result as with the brush (SC-011) |
| "Edit area", "Take away", "Save" | Only this area changes |
| "Mark as done", "Remove area", "Undo" | The area is back, still done |
| Press the colour of a step, "I mixed my own", plus, "Use this mix" | The mix is the recipe; the former one can be chosen again |
| Add a paint on the shelf that fits a step | Before and after. "Keep as they are" does not come back after a restart |
| "Shopping list", "Copy list" | Text with manufacturer, code and name |
| "Mix a colour" with a code | Recipes, without any project |

## With an agent

Start it with the same data folder while the app is open.

| Say | Expected |
| :---- | :---- |
| "Open the knight and add the boots" | The area appears in the app within 2 seconds |
| "What would 3 drops of 72.015 and 1 of white give for the cloak base?" | `mix_try`, nothing saved, same colour as in the app |
| "Use the red at this place of the picture I found for the cloak" | The same colour as pointing there in the app |
| "Take that back" after a change | `project_undo`; the app shows the former state |
| "Start a project with this picture, areas later" | A project without areas, ready to outline in the app |

## Open for the owner

One miniature planned and painted without an agent (SC-010), and the check on Windows.
