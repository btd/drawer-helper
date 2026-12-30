# Quickstart: Pictures from 3D Models

Use a separate data folder, never the real shelf. The files of a model are only read.

## Prepare

```sh
export PATH="$HOME/.cargo/bin:$PATH"
D=$(mktemp -d); cp ~/.paint-helper/shelf.json ~/.paint-helper/swatches.json "$D"/
cargo build --release
export PAINT_HELPER_MODEL="/full/path/to/the/test/model/STL"   # the owner's Vader model; tests that need it are skipped without it
```

## Automatic checks

```sh
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test --release -p paint-core --test shape -- --include-ignored          # SC-010, SC-011
cargo test --release -p paint-core --test performance -- --include-ignored --test-threads 1   # SC-002, SC-003; nothing else running
cargo test -p paint-helper --test parity                                      # SC-005, SC-006, SC-008
cargo test -p paint-helper --no-default-features
```

## By hand in the app

`target/release/paint-helper --data-dir "$D"`

| Step | Expected |
| :---- | :---- |
| "New project", name, "From a 3D model", the `STL` folder | The whole diorama, standing, within 3 seconds |
| Hide the advertisement | The diorama fills the view |
| Drag, arrows, "Back", "Top" | It follows without delay and becomes sharp when it rests |
| Hide the cape, "Back", "Take picture"; "Front", "Take picture"; "Done" | Two pictures, named "Back" and "Front" |
| Press the dome of a trooper; brush along the belt | One stroke each. The outline follows the grooves |
| Name it without a colour | The app asks for one and offers no picture of the model |
| Choose a paint, "Show recipes" | Shadow, base and highlight for that paint |
| Move the model folder away, "Add area" in the same picture | The brush still follows the shape. "From a 3D model" asks for the folder |
| The folder with supports | Shown as it is, with the hint that these may be print files |
| All of it with the keyboard | The same results |

## With an agent

| Say | Expected |
| :---- | :---- |
| "Show me this model from behind without the cape" | `model_view`, nothing saved |
| "Start a project with the front and the back" | The same pictures as in the app |
| "Outline the belt in the front picture, in black" | `places` with `preview`, then the same outline as with the brush |

## Open for the owner

One miniature planned with a side that no supplied render shows (SC-012), and the check on Windows.
