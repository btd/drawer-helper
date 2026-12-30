# Data Model: Native App

No change to the shelf, projects or measurements.

## `desktop.json`

| Field | Type | Rule |
| :---- | :---- | :---- |
| `version` | number | stays 1 |
| `language`, `project`, `window` | | unchanged |
| `recent` | list of folder names of projects, optional | At most 8, in the order in which the system shows them. Left out if empty |

```json
{ "version": 1, "project": "knight-2026-12-30", "recent": ["knight-2026-12-30", "dragon-2026-11-02"] }
```

- Written when the list that the system shows changes. Other values stay, as with every change of this file.
- `--dock-action <n>` opens `recent[n]`, counted from 0. A number that is not there is ignored. A project that is gone gives today's message.
- On Windows only written with the usual data folder, because the icon always starts with that one.
- An older program reports the file as damaged and starts with its defaults, because it does not know the field. At its next change it replaces the file, so the language, the last project and the window size are lost. No paints or projects are affected. The README says already to rebuild everywhere after an update.

## Pasted pictures

`<temporary folder>/<number>/Pasted picture.png`, or `.jpg` and `.webp`, in the language of the app. The app removes the folder itself when it quits; after a crash it stays until the system clears it. A project copies what it uses.

## Installed files

| System | Program | Entry |
| :---- | :---- | :---- |
| Windows | `%LOCALAPPDATA%\Programs\Paint Helper\paint-helper.exe` | Start menu, "Paint Helper" |
| Mac | `Paint Helper.app/Contents/MacOS/paint-helper` | Applications, moved there by the user |

An agent on Windows or WSL can use the installed program, added with `claude mcp add` as `README.md` says. The plugin always starts `target/release/paint-helper`.
