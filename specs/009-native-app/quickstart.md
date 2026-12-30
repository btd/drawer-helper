# Quickstart: Native App

Use a separate data folder for tests, never the real shelf.

## Automatic checks

```sh
export PATH="$HOME/.cargo/bin:$PATH"
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test -p paint-helper --no-default-features
cargo test -p paint-desktop --test screens    # pictures in target/screens, with both kinds of window buttons
```

## Packages

```sh
packaging/mac.sh        # target/package/Paint Helper.app
packaging/windows.sh    # target/package/windows, needs mingw-w64
```

`windows.sh` fails if the icon, the version or the console setting is missing in the finished program.

## On the Mac

| Step | Expected |
| :---- | :---- |
| Open `Paint Helper.app` | Icon in the Dock, menu bar, one bar with the round buttons in it |
| Move the window by the bar, double-click it, full screen and back, close with the red button | As in other apps. In full screen the bar uses the room of the round buttons |
| Drag a render over the projects, the shelf, a project | The message fits the place |
| Drop the render on the projects | New project with it, asks for a name |
| Drop a folder "STL" on the projects | The name is that of the folder above |
| Copy a picture in the browser, paste it in "New project" with the cursor in the name | The picture is added |
| Copy text, paste it in the name | The text is in the name |
| Right-click the Dock icon, choose a project | It opens |
| Change the language to Russian | The menu bar is Russian |
| With the app open on a project, let an agent use the `paint-helper mcp` inside the `.app` to add a picture to it | The app shows the picture |
| Edit a project, "Show in folder" | Finder shows `project.json` and `pictures` |

## On Windows

Only the owner can do this. In this order:

| Step | Expected |
| :---- | :---- |
| Run `install.cmd` | "Paint Helper" is in the Start menu |
| Add the installed program with `claude mcp add`, as `README.md` says, in WSL and on Windows, start Claude, ask for the shelf | The agent answers. If not: tell which one failed |
| Start it from the Start menu | Icon, one bar, no console (Windows 11 24H2 or later) |
| Drag the bar by the name; minimise, maximise, close | As in other apps. Close is red under the mouse |
| Press the buttons in the bar, such as "Shelf" | They work, and the window does not move |
| Drop a render and a model folder | As on the Mac |
| Copy a picture in the browser, paste it | As on the Mac |
| Right-click the taskbar icon, choose a project | It opens, in a second window if the app was open |
| Run `install.cmd` again while an agent is running | It says that it is installed |
