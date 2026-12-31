# Quickstart: Design Foundation

Use a copy of the data, never the real folder.

## Automatic checks

```sh
export PATH="$HOME/.cargo/bin:$PATH"
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test -p paint-desktop --test foundation   # contrast, and no own values in pages
cargo test -p paint-desktop --test screens      # sheet and all screens in target/screens
```

## The sheet

Open `target/screens/sheet-*.png`. Every role and all elements of the [spec](./spec.md#elements) are on it, with their states. The owner says what feels wrong. Change a value
in `look/foundation.rs`, run `SCREENS_LANGUAGE=sheet cargo test -p paint-desktop --test screens`, which draws only the sheet, and see it change everywhere on the sheet.

## All screens

With a data folder as argument, the screenshots show its projects. `SCREENS_LANGUAGE=en` draws one language only.

```sh
cargo test -p paint-desktop --test screens -- <copy of the data>
```

| Look at | Expected |
| :---- | :---- |
| `project-en-1440.png` of the project with eleven pictures | One row of previews; the picture is at least 624 points high (SC-004) |
| The same in black and white | It can be told what is selected, what is a button and what is a choice |
| A black, a white and a grey paint on the shelf | Their shapes are visible |
| `project-ru-480.png` | The bar wraps, nothing is cut off |

## In the real app

| Step | Expected |
| :---- | :---- |
| Open a project, find the back of the miniature by the previews | No name has to be read |
| Go through the previews with Tab | The row follows; the chosen one and the one with the focus can be told apart |
| "Add area", brush, "Undo", enlarge twice, scroll to the lower end | The bar has the tools; the base of the miniature can be scrolled free of the bar |
| Press a tool while a part of the picture is behind the bar | Nothing is painted |
| Save | The recipe shows mix and wanted colour next to each other |
| Rest the pointer on a preview | Its name appears |
| Do the same with an agent: plan an area and read its recipe | As before |
