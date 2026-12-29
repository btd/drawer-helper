# Research: Desktop Painting Desk

Sources: **[measured]** tried on this Mac on 2026-12-29, **[code]** read in this repository or in the source of a library, **[docs]** documentation,
**[choice]** a design decision.

## 1. GUI framework

**Decision**: egui with eframe 0.38.1, OpenGL renderer (`glow`).

What decides is that the user builds on a Mac and in WSL and runs on Windows, and that SC-007, SC-008, SC-011 and SC-012 need automatic checks of
what is on screen.

| | egui 0.38.1 | GPUI 0.3.0 with gpui-kit 1.2.0 |
| :---- | :---- | :---- |
| Mac | builds **[measured]** | builds, with `runtime_shaders`, because no Metal compiler is installed **[measured]** |
| Windows, optimised, from the Mac | builds in 30 s, 19 MB **[measured]** | fails: "Release builds for Windows compile shaders with fxc.exe, which only runs on Windows" **[measured]** |
| Windows, debug, from the Mac | builds **[measured]** | builds, 703 MB **[measured]** |
| Operating and photographing without a window | works: click by name, keyboard, picture, and it reports controls without a name **[measured]** | functions exist **[code]**, not tried |
| Russian | drawn correctly **[measured]** | not tried |
| Look | plain by default, own drawing needed | closest to Zed |
| Stability | versions with breaking changes, last 2026-12-14 **[docs]** | "pre-1.0 … releases can include breaking API changes" **[docs]** |

**Rejected**: GPUI, because a released Windows program needs a Windows machine for the shaders, and none is available. It stays the best alternative
if the look of egui does not satisfy: only `lib.rs`, `look.rs` and `views/` would be replaced. The handoff notes suggest GPUI; they are ideas, not a decision.
Slint was not tried: it has its own markup language and translation system, and gave no reason to prefer it. Web views (Tauri) need a
web runtime on each system.

OpenGL instead of `wgpu` **[choice]**: fewer dependencies, and this app draws only text, rectangles, lines and pictures.

## 2. One executable

**Decision**: `paint-helper` opens the app, `paint-helper mcp` serves the agent, `--data-dir` works for both. A Cargo feature `desktop`, on by default,
contains the GUI.

- `mcp` never calls the GUI crate, so it needs no screen (FR-004).
- **Linux**: the static build (musl) is made with `--no-default-features`. Windows and graphics libraries are loaded at run time on Linux, which a static program
  cannot do reliably **[choice]**, not tried. In WSL, `cargo build --release` makes the normal Linux program with the app.
- **Windows**: the program stays a console program, because agents start it with pipes and `--help` must print. When it was started by a double-click,
  the app closes its console first. A console may flash up for a moment.

## 3. Words apart from meaning

**Decision**: the core returns values such as `Difference { parts: [(Slightly, Darker)] }` or `Problem::TooSmall { … }`. Each has its English text in the core
(`Display`), which the agent keeps getting. The app maps each value to a key of its language file.

**Rationale**: today, texts are made inside the core as `String` **[code]** (`colour.rs`, `measure.rs`, `photo.rs`, `shelf.rs`, `project.rs`), so they
cannot be translated. A `match` over all values makes the compiler report a forgotten one.

**Scope**: only what the app can show: differences, advice, plan and tile warnings, picture and measuring problems, missing details, damaged files, conflicts and
failed saving. Problems with calls that only an agent can make stay texts.

**Technical detail**: what a JSON parser or the operating system reports has no fixed set of texts. The app says in its language what is wrong, in which file and what
to do, and shows the detail unchanged below. The spec names this exception (FR-053).

**Language files**: Fluent (`.ftl`), built into the program. One, few and many were right for 1, 2, 5, 11, 21 and 22 in Russian **[measured]**.
Isolation marks are switched off. A test compares keys and variables of all languages; at run time a missing key falls back to English. Dates and decimal signs
are patterns in the language file.

**Rejected**: gettext (needs separate tools), own format (plural rules would have to be written).

## 4. Noticing changes made elsewhere

**Decision**: every second, a background thread compares size and time of `shelf.json`, `swatches.json` and all `project.json`. After a difference, it
reads again.

**Rationale**: about 50 small lookups per second. File notifications fail on network folders and for Windows files seen from WSL, and need extra care when files are
replaced, as this program does **[docs]** (`notify` 9.0.1).

## 5. A window that never waits

**Decision**: one background thread does everything that reads, saves or calculates, in order. A second one decodes pictures. Results arrive as messages and
wake the window.

- Recipes come first: `Project::view` works without pictures **[code]**, so they are shown before any picture is decoded (SC-001).
- Pictures are reduced to at most 2048 pixels on the longer side for display. Measuring always uses the original.
- Projects in the list get their pictures one after the other.

## 6. Rough readings

**Decision**: a reading is rough if a neutral area of its photo has `estimated: true`, or is a paint whose own colour is known only from rough
readings. The colour of a paint is the median of its readings that are not rough; only if there are none, of the rough ones.

White paper counts as estimated, as in the sketch: papers differ, and most contain brighteners.

**Today** all readings count the same **[code]** (`swatches.rs`). No file changes: `estimated` is already saved. None of the user's 18 saved
colours is rough, so their recipes stay the same **[measured]**. A chart colour as reference is not rough, but keeps
its existing warning.

## 7. Most colours moved in the same direction

**Decision**: compare each measured colour with its chart colour. Warn if, for lighter/darker, redder/greener or yellower/bluer:

| Named value | Value |
| :---- | :---- |
| `DRIFT_MIN_PAINTS` | 5 |
| `DRIFT_MOVED` | 2.0 (CIELAB units) |
| `DRIFT_SHARE` | 0.7 of the paints moved at least that far in the same direction |
| `DRIFT_MEAN` | 5.0 average shift in that direction |

**Checked [measured]** with the 18 saved colours of the user and with random errors (3000 runs each):

| Paints | Warns although errors are random | Warns for random selections of the real card |
| :---- | :---- | :---- |
| 5 | 14 % | 63 % |
| 8 | 5 % | 60 % |
| 12 | 1 % | 54 % |
| 18 | below 1 % | yes (whole card: bluer) |

**Rejected**: comparing angles between shifts: missed the real card (67 % within 60°) and warned more often by chance. A share of 0.8: missed the real
card. The text is a hint, so a false one costs a look at the grey tile.

## 8. Clicking in a photo

**Decision**: a click measures a square with 4 % of the shorter side of the photo around it, moved inwards at the edge. The core works it out, so both clients can use
it. The value comes from the sketch, where 18 tiles of the user's card were 0.4 to 1.1 from the real program.

A click inside an existing square selects it. With the keyboard, arrows move a cross by 1 %, Page Up/Down and Home/End by 10 %, Enter measures.

The corrected photo is worked out per pixel on the reduced picture with the same `Light` as the readings.

## 9. Taking a removal back

**Decision**: removing readings returns what was removed, and a new function puts exactly that back. The agent gets it as `swatch_restore`.

**Rationale**: FR-037 needs undo. Saving again needs the photo, which may no longer exist. Principle VII requires the same for the agent.

**Rejected**: hiding the removal until the app closes: other clients would still see the reading, and FR-056 says that shown changes are saved.

## 10. Saving a photo that was changed elsewhere

**Decision**: the app gives the saved state it started from. If the photo has another one by now, nothing is saved, and the app offers to load it; the user's own new
tiles stay on screen. The agent's `swatch_save` keeps replacing everything, as its description says.

## 11. Look

- **Font**: Noto Sans, already in `data/fonts` **[code]**, with Latin and Cyrillic. System fonts fill in other characters in names and notes.
- **Sizes**: names of areas, steps and paints, and drops, are 26 points or larger. Capital letters are then about 18 points high: 5 mm on a 24 inch screen
  with 1920 × 1080 pixels, or 17 arc minutes at 1 metre. 16 is a usual minimum for reading. Everything else is at least 16 points.
- **Animations**: none. egui does not read the system's setting for reduced motion **[code]**.
- **Contrast**: greys are named values. A test calculates all pairs that FR-042 names, and another reads them from pictures of the screens.
