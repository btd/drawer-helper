# Research: Desktop Painting Desk

Sources: **[measured]** tried on this Mac on 2026-12-29, **[code]** read in this repository or in the source of a library, **[docs]** documentation,
**[choice]** a design decision.

## 1. GUI framework

**Decision**: GPUI 0.3.0 with gpui-kit 1.2.0, chosen by the user on 2026-12-29 as the more promising and better supported one.

| | GPUI 0.3.0 with gpui-kit 1.2.0 | egui 0.38.1 |
| :---- | :---- | :---- |
| Mac | builds. Needs `font-kit` and `runtime_shaders`, because no Metal compiler is installed **[measured]** | builds **[measured]** |
| Windows from the Mac | builds only with finished shader files, see section 2 **[measured]** | builds, 19 MB **[measured]** |
| Clicking, keyboard, typing, pictures without a window | works **[measured]** | works **[measured]** |
| Russian | drawn correctly; typing works **[measured]**. The built-in texts of the kit have 132 Russian ones of 172 **[code]** | drawn correctly **[measured]** |
| Look | a first test screen is close to the wanted one **[measured]** | plain by default |
| File dialog, screen readers, switch for reduced motion | included **[code]** | file dialog extra, no switch **[code]** |
| Stability | "pre-1.0 … releases can include breaking API changes"; gpui-kit follows semantic versions since 1.0 **[docs]** | breaking changes in most versions **[docs]** |

**Rejected**: egui, the first proposal, because it builds for Windows without further steps. Its look needs more own work. Slint and web views were not tried.

From gpui-kit only text fields, buttons and scrolling are used, with own colours. Its test support finds controls by name. If one of its Russian texts is missing on
a screen of the app, the app sets its own.

## 2. One executable

**Decision**: `paint-helper` opens the app, `paint-helper mcp` serves the agent, `--data-dir` works for both. A Cargo feature `desktop`, on by default,
contains the GUI.

- `mcp` never calls the GUI crate, so it needs no screen (FR-004).
- **Linux**: the static build (musl) is made with `--no-default-features`. Windows and graphics libraries are loaded at run time on Linux, which a static program
  cannot do reliably **[choice]**, not tried. In WSL, `cargo build --release` makes the normal Linux program with the app.
- **Windows, shaders**: GPUI embeds 16 shader files. Its build script makes them with `fxc.exe`, which only runs on Windows; elsewhere it takes them from
  `GPUI_SHADERS_DIR` **[code]**. With stand-in files, the optimised Windows build from the Mac succeeds **[measured]**. A debug build without files also
  succeeds, but "cannot create a D3D11 renderer" **[code]**. The files depend only on the version of GPUI. So they are made once, kept in
  `crates/desktop/shaders/`, and named in `.cargo/config.toml`. Until then, Windows is built with `--no-default-features`, as today's program.

  | Way to make them | For | Against |
  | :---- | :---- | :---- |
  | `vkd3d-compiler` of the Wine project, in a Linux container on the Mac | Works without a Windows machine: version 2.1 from Debian made all 16 files **[measured]** | Not the compiler GPUI is tested with, and never tried on Windows |
  | `fxc.exe` of the Windows SDK, on the user's Windows machine or from its WSL | The compiler GPUI uses | Only when the machine is available. Needs the SDK |

  **Decision**: the first way, with the user's permission of 2026-12-29. If Windows rejects the files or draws something wrongly, `fxc.exe` makes them.
  - Command: `vkd3d-compiler -x hlsl -b dxbc-tpf -p vs_5_0 -e quad_vertex -o quad_vs.cso shaders.hlsl`, and the same for each of the 8 names and for
    `ps_5_0` with `_fragment`. Image: `debian:sid-slim`, digest `sha256:519babd7eb8bea95d110bfcd2c322c1a4ddb453dcba0aec454073917eec5d28a`.
  - Profile 5.0 instead of GPUI's 4.1: with 4.1, the compiler leaves out the flag that allows structured buffers **[measured]**, which Windows
    probably requires there **[choice]**. 5.0 has no such flag, but needs graphics hardware of Direct3D level 11, where GPUI alone needs 10.1.
  - The optimised Windows build with the 4.1 files succeeds **[measured]**. A build does not check their content, so only a start on Windows shows whether they work.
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

**Decision**: every saved photo has a revision, worked out from its saved content, as projects have. Both clients give the one they started from. If the photo has
another one by now, nothing is saved. The app offers to load it; the user's own new tiles stay on screen. The agent gets an error that points to `swatch_list`.
A photo that was never saved needs none.

**Rejected**: leaving `swatch_save` as it is. The agent would delete tiles that the user saved in the app (principle V).

## 11. Look

- **Font**: that of the system, as in the test screen. It has Latin and Cyrillic on all three systems **[docs]**; other characters come from further system fonts.
- **Sizes**: what is read while painting (the area above its recipes, steps, paints and drops) is 26 points or larger. Capital letters are then about 18 points high: 5 mm on a 24 inch screen
  with 1920 × 1080 pixels, or 17 arc minutes at 1 metre. 16 is a usual minimum for reading. The list of areas, the name of the place
  and other headings are 19. Everything else is at least 16 points.
- **Animations**: none, and GPUI's switch for reduced motion is on, so that the kit has none either.
- **Contrast**: greys are named values. A test calculates all pairs that FR-042 names, and another reads them from pictures of the screens.
