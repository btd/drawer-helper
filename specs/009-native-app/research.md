# Research: Native App

**[tried]**: tried on this Mac. **[code]**: read in GPUI 0.3.0 or gpui-component 1.2.0. **[docs]**: Microsoft's documentation. **[choice]**: a decision without a measurement. **[open]**: only a Windows computer can show it.

## 1. No console window, and still an agent

- **Decision**: the program stays a console program. Its manifest gets `consoleAllocationPolicy` = `detached`, so that Windows opens no console when it is started from Explorer. It still writes to a terminal it was started from
  [[docs](https://learn.microsoft.com/en-us/windows/console/console-allocation-policy)]. Needs Windows 11 24H2; older ones open a console, and the program closes it, as today.
- **How**: GPUI puts its own manifest into the program, and its feature for this cannot be switched off through `gpui-kit` **[code]**. A program can have only one. So `manifest.py` changes it in the finished `.exe`: without comments and
  line breaks there is room for the setting (1261 of 1393 bytes), and the result is still read as a manifest **[tried]**.
- **Not documented**: what happens when another program starts ours with pipes, as an agent does **[open]**.
- **Alternatives**: a window program loses the terminal, and its behaviour from WSL is uncertain. A second small program that starts the first breaks "one executable". A copy of GPUI with another manifest must be kept up to date.

## 2. Icon

- **Decision**: drawn by `icon.py`, which needs only Python and a Mac's `iconutil`, and kept in the repository. On Windows it is resource 1, the one that GPUI loads for the window **[code]**.
- It can be linked beside GPUI's manifest without a conflict **[tried]**.

## 3. Packages

- **Mac**: a script makes the `.app` and signs it for this Mac only. Nothing is put into Applications by itself.
- **Windows**: a folder with the program and `install.cmd`, which copies it to `%LOCALAPPDATA%\Programs\Paint Helper` and adds the Start menu entry. No administrator rights.
- **Alternatives**: a real installer (NSIS, WiX, MSIX) is a new tool, and MSIX needs a certificate. Worth it only if others use the app.
- The program keeps no own ID for the taskbar. Windows then takes it from the path, so the window, the Start menu entry and the projects at the icon belong together **[code]**, **[open]**.

## 4. Projects at the icon

- **Decision**: GPUI's menu for the Dock, which it also shows as tasks in the Windows taskbar. There Windows starts the program with `--dock-action <number>` **[code]**.
- **Consequence**: only a number arrives. If the agent changed the order in the meantime, it would mean another project. So the list that was shown is remembered, see [data-model.md](./data-model.md).
- **Alternative**: GPUI's list of recent folders has an English title and the icon of Explorer **[code]**.
- One window per start, as today. Finding a running window and handing over to it is a feature of its own **[choice]**.

- The icon belongs to the program, the remembered list to a data folder. On Windows, where the list stays after closing, the app therefore does not change it when it runs with `--data-dir`. A Mac shows the list only while the app runs.

## 5. Bar

- **Decision**: our bar is 52 points high and takes over the title bar. GPUI offers the parts: areas for dragging and for the three buttons, which Windows then handles itself, with its window layouts **[code]**.
- **Windows**: only the name in the bar moves the window. Buttons inside such an area would lose their clicks to the system **[code]**.
- **Mac**: every free place in the bar moves it.
- **Alternative**: the `TitleBar` of the library is fixed at 34 points with buttons of 34 points, less than our 36 **[code]**.
- **Closing on a Mac**: GPUI is not asked before "Quit" in the Dock's menu or logging out **[code]**, so the app cannot ask there either.
- **Linux**: the system's bar stays. Whether the window or the system draws it differs from desktop to desktop.

## 6. Dropping

- **Decision**: one function says from the place and the files what they are used for. The message before and the action after the drop both ask it, so they cannot differ (SC-004).
- A folder or `.stl` files are a model. Everything else is tried as a picture, so that the usual message explains what is wrong with it.
- Whether a path is a folder is asked once when the files enter, not at each move.

## 7. Pasting

- **Decision**: a picture from the clipboard is written into a temporary folder that lives as long as the app, and then takes the way of a file. The project gets its own copy, as always. The folder is removed in the app's own handler for quitting, because a Mac ends the program without cleaning up values **[code]**.
- The clipboard of Windows often has only a bitmap, that of a Mac a TIFF **[code]**. The core reads JPEG, PNG and WebP. The app writes these as they are, which is quick and keeps their colours, and converts the others to PNG. The core does not change.
- The same picture gives the same file, so it is recognised as there already.
- **Text fields**: the library's field takes "Paste" for itself and ignores pictures **[code]**. The app looks first: with text the field gets it, otherwise the picture is used. This matters in "New project", where the name has the focus.

## 8. Right-click menus

- **Left out**: removing an area. Its button is only inside the area, so the list would need a new way.
- **Decision**: the library's `NativeMenu` shows the system's own menu from actions **[code]**. Two lists, three entries, no new ability: small enough to include as the last step.

## 9. Left out

| Feature of the library | Why |
| :---- | :---- |
| Dragging pictures out, quick preview | Only on a Mac **[code]** |
| System notifications | Nothing takes long enough |
| Keeping the computer awake | On Windows it does not keep the screen on **[code]** |
| Voice input | Another feature, with its own questions |

## 10. Checking the real window

- **Decision**: the library's `driver` can press, type and take pictures in the running app. It is tried on the Mac as an optional part of test builds, never of a release: with it, other programs could control the app **[code]**.
- **Result**: it works, with `cargo build -p paint-helper --features paint-desktop/driver` and `GPUI_KIT_DRIVER=stdin`. It cannot press in the menus of the system, the Dock or Finder, or drag files in from them.
