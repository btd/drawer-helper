# Implementation Plan: Native App

**Branch**: `009-native-app` | **Date**: 2026-12-30 | **Spec**: [spec.md](./spec.md)

## Summary

Two scripts turn the one program into a Mac app and a Windows package. The window draws its own bar and leaves the rest to GPUI: menus, icon menus, dropped files and the clipboard are already in it. Dropped and pasted
files go through one function that decides by place what they are used for, and from there into the same code as files from a dialog.

An icon starts the program without a word after its name, which opens the window. An agent starts the same program as `paint-helper mcp`, which never opens one. See
[how the program starts](./contracts/desktop.md#how-the-program-starts).

## Technical Context

**Language/Version**: Rust 1.101.0 (edition 2024); Python 3 and shell for the packages

**Primary Dependencies**: no new ones. `embed-resource` 3.0.12, which GPUI already builds with, is also used by `paint-helper` to add the icon on Windows. `image` gets the features `bmp` and `tiff` in the desktop
crate, for pasted pictures; the GPUI build has them already

**Storage**: `desktop.json` gets one optional field. See [data-model.md](./data-model.md)

**Testing**: `cargo test` without a window, for both kinds of window buttons; screenshots of both; the real window on the Mac; the owner on Windows

**Target Platform**: Windows 10 and 11, macOS. Linux as before

**Project Type**: desktop library, one executable, packaging scripts

**Performance Goals**: the message appears in the first frame after files enter the window; a pasted 4K picture is accepted within 1 s, and the window does not wait for it

**Constraints**: offline; one program for app and agent; it stays a console program, so that the agent's access does not change; no paid certificate

**Scale/Scope**: 3 new modules in the desktop crate, about 35 texts in 2 languages, 2 packages

No unknowns remain that change what is built; see [research.md](./research.md). What only a Windows computer can show is in [quickstart.md](./quickstart.md#on-windows).

## Constitution Check

*Checked before research and again after design.*

| Principle | Before | After | How |
| :---- | :---: | :---: | :---- |
| I. Show, Don't Ask to Imagine | ✅ | ✅ | More room for the picture. No new choices of colour |
| II. The Real Shelf Is the Boundary | ✅ | ✅ | Unchanged |
| III. Whole-Drop Recipes | ✅ | ✅ | Unchanged |
| IV. One Core, Thin Clients | ✅ | ✅ | One executable with two modes stays. No domain logic is added; the core is not changed |
| V. Local Files Are the Source of Truth | ✅ | ✅ | One readable field in `desktop.json`. Pasted pictures become ordinary pictures of a project |
| VI. Honest Predictions | ✅ | ✅ | Unchanged |
| VII. The App and the Agent Can Do the Same | ✅ | ✅ | No new ability: each line of the [parity list](./spec.md#parity) has its tool already |
| VIII. Every Feature Has Designed UX | ✅ | ✅ | In the spec and the [contract](./contracts/desktop.md). Dropping always has a button beside it, so nothing needs dragging |

**To be confirmed by the project owner**: the new field in [data-model.md](./data-model.md).

## Project Structure

### Documentation (this feature)

```text
specs/009-native-app/
├── spec.md
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/desktop.md
└── tasks.md              # created by /speckit-tasks
```

### Source Code (repository root)

```text
packaging/                    # new
├── icon.py, icon.icns, icon.ico
├── mac.sh, Info.plist        # builds target/package/Paint Helper.app
├── windows.sh, manifest.py   # builds target/package/windows/
└── install.cmd               # part of the Windows package
crates/
├── paint-helper/
│   ├── build.rs, app.rc      # new: icon and version of the .exe
│   └── src/main.rs           # --dock-action
└── desktop/
    ├── src/chrome.rs         # new: bar that is also the title bar
    ├── src/menus.rs          # new: menu bar, projects at the icon, right-click menus
    ├── src/dropping.rs       # new: dropped and pasted files
    ├── src/work.rs           # a pasted picture becomes a file
    ├── src/memory.rs         # `recent`
    ├── src/lib.rs, src/views/ (mod, settings, projects, project)
    ├── texts/en.ftl, ru.ftl
    └── tests/                # native.rs, dropping.rs; memory, languages, screens
```

**Structure Decision**: the crates stay as they are. A first version of `icon.py`, `chrome.rs`, `menus.rs` and `dropping.rs` was written before this plan. It compiles, is not tested, and is checked against the plan task by task.

## Delivery Steps

1. **Packages (US1)**: icon, Mac app, Windows package. From here on, each step can be tried as a real app.
2. **Dropping (US2)**, then **pasting (US5)**, which uses the same function.
3. **Merged bar (US3)**.
4. **Menus and recent projects (US4)**, and **show in folder (US6)**.
5. **Right-click menus (US7)**: left out if they need more than the two lists and the actions that exist.
6. Texts, screenshots, README, both release builds.

## Risks

| Risk | Effect | Response |
| :---- | :---- | :---- |
| The Windows window was never started on Windows | Faults there show only when the owner tries it | Its buttons are drawn and tested on the Mac too; a short list for the owner; the bar can be switched back to the system's in one place |
| Microsoft does not document how `detached` behaves when another program starts ours with pipes | The agent could lose its access on Windows or WSL | First point of the owner's list. If it fails, the package is built without the setting, and only the short flash comes back |
| Windows warns about an unknown publisher | One more click at the first start | Said in the README |
| The program is in use by an agent during an update | The file cannot be overwritten | The installer renames the old file, which Windows allows, and removes it the next time |
