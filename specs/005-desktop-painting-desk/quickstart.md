# Quickstart: Desktop Painting Desk

## 1. Automated checks

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo clippy -p paint-helper --no-default-features -- -D warnings
cargo test
cargo test -p paint-helper --no-default-features
cargo test --release -p paint-core -p paint-desktop --test performance -- --include-ignored
cargo build --release
cargo build --release -p paint-helper --target x86_64-pc-windows-gnu            # with app: needs crates/desktop/shaders
cargo build --release -p paint-helper --target x86_64-pc-windows-gnu --no-default-features
cargo build --release -p paint-helper --target x86_64-unknown-linux-musl --no-default-features
```

Expected: all pass. The performance tests cover SC-001 and SC-004. The tests save a picture of every screen in both languages and the test language to
`target/screens/`.

## 2. Walk through

Use a copy of the data folder: `cp -R ~/.paint-helper /tmp/desk && target/release/paint-helper --data-dir /tmp/desk`. Connect an agent to the same folder.

| Do | Expect |
| :---- | :---- |
| Start without projects | How to plan one with the agent, and the shelf |
| Save a project with the agent | It appears within 2 seconds |
| Open it, choose an area in the list, then on the picture | Only its recipes, dark to light; its picture with the outline |
| Show another picture | The recipes stay |
| Let the agent mark a step as done | "Done" appears; the place stays |
| Close and start again | The same project |
| Shelf: type a code that is not owned, Enter, the next code | Both are on the shelf, also for the agent |
| Remove a paint, "Undo" | It is back |
| Open a paint that is not owned | The mix and the advice that `recipe_find` gives |
| Refine with a photo of a swatch card: grey, 18 tiles, save | Within 5 minutes. The same colours as with the agent |
| Choose the same photo again, change one tile, save | The others are kept |
| Remove a measurement, "Undo" | It is back |
| Change the language to Russian, restart | Everything is Russian, except names, codes and notes |
| Repeat the first ten rows with the keyboard alone | All work, with visible focus |
| Read a recipe from 1 metre | Without leaning in |

Afterwards, project files are changed only by the agent.

## 3. Later, on Windows

Start `paint-helper.exe` by double-click and from WSL, repeat the walk through, and connect an agent with `paint-helper.exe mcp`.
