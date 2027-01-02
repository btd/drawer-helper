# Paint Helper

Finds out how to mix a colour from the miniature paints you own, and says when buying a paint makes more
sense. You talk to an agent such as Claude, which uses this program, or you use its window. Both work on the same
data at the same time.

- "How do I mix #2F6F73?" gives a recipe in whole drops, with a picture.
- "Plan these: cloak #2F6F73, trim #C9A227" gives a shopping list and a recipe per colour.
- "Add these", with photos of your paint pots, puts them on your shelf after you confirm.
- "Make me a swatch sheet" gives an A4 page to print, with a box for each paint.
- "Measure these", with a photo of painted swatches, saves the real colours of your paints after you confirm.
- "I want to paint this", with a picture of a miniature, gives recipes for each area from dark to light,
  one shopping list and a black-and-white contrast check.
- "Show me this model from behind", with the folder of its STL files, shows any side, and uses it as a picture.
- "Save this as Knight", and days later "what's next on the knight?", keeps the plan and your progress.
- "Make the boots muddy and let the armour rust a bit" adds effects where they suit, each with a recipe.
- "Silver is sold out everywhere" shows what to take instead, and changes your projects when you choose.
- "Which paints should I swatch?" names only the few that your open projects use and whose real colour is not known yet.
- "72.021 dries as #1F4E9A" makes later recipes use the colour of your own swatch.

The built-in catalogue has 1,414 paints of Vallejo and the 216 of Warpaints Fanatic by The Army Painter. Only matte and satin paints are mixed, and only
paints of one series, such as Game Color, with each other. Results are
estimates from catalogue or photo colours, so check a dry swatch before you paint the model.

## Setup

Needs [Rust](https://rustup.rs) and Claude Code. Run in this folder:

```bash
cargo build --release
claude plugin marketplace add "$PWD"
claude plugin install paint-helper@paint-helper-local
```

Start a new Claude session. To update the program, run the first command again. The plugin starts
`target/release/paint-helper`, so start Claude in this folder.

- **Several programs, one data folder**: after an update, rebuild the program everywhere before you use it, on Windows and
  in WSL too. An older program cannot read what a newer one saved. It also calls `desktop.json` damaged, and then the
  language, the last project and the place of the window are lost. Your paints and projects are not. The same goes for
  projects with dry brush, edges or effects: a program from before these cannot open them.
- **Building on WSL or Linux**: first install `build-essential pkg-config libfontconfig-dev libxkbcommon-dev
  libxkbcommon-x11-dev`. The window also needs `mesa-vulkan-drivers`, and an XDG desktop portal such as
  `xdg-desktop-portal-gtk` to choose photos. Without a window, add `--no-default-features` to the first command; none
  of these packages is needed then.
- **Another agent**: start `paint-helper mcp` as an MCP server over stdio. The photo skill is part of the
  Claude plugin.

Build for Linux and Windows on macOS, after `brew install mingw-w64`:

```bash
cargo build --release -p paint-helper --target x86_64-unknown-linux-musl --no-default-features
cargo build --release -p paint-helper --target x86_64-pc-windows-gnu
```

## The app on Mac and Windows

One program does both: opened from its icon, or as `paint-helper`, it shows the window. An agent starts it as
`paint-helper mcp`, without a window. They can run at the same time.

Finished programs are in the [releases](https://github.com/btd/drawer-helper/releases), with a note on how to install each:

- **Stable**: the newest version with a number.
- **Nightly**: the newest commit on `main` that passed the tests. Each one replaces the one before.

Or build them yourself:

- **Mac**: `packaging/mac.sh` makes `target/package/Paint Helper.app`. Move it to Applications.
- **Windows**: `packaging/windows.sh`, on macOS after `brew install mingw-w64`, makes the folder
  `target/package/windows`. Copy it to Windows and run `install.cmd`. It adds "Paint Helper" to the Start menu, for you only.
  Windows may warn about an unknown publisher, because the program is not signed: "More info", then "Run anyway".
- **Updating**: do the same again. An open window or agent goes on with the old program until it is started again.

It does not matter where the program is. The app and the agent use the same data folder, `.paint-helper` in your home folder.
WSL has its own home folder, and so its own paints. For an agent on Windows, add the installed program:

```bash
claude mcp add --scope user paint-helper -- "C:/Users/<name>/AppData/Local/Programs/Paint Helper/paint-helper.exe" mcp
```

## The window

- **New project**: a name and one or more pictures. Then paint in them.
- **Add area**: choose a colour, which is one of your paints, an own mix or a point in a picture, and brush it on. The part
  takes the colour at once and keeps its light and shadow. Unpainted parts are grey like primer. Without a colour, the area
  takes the one in the picture. A name is optional. Saving shows the recipes, from dark to light.
- **Shadow and highlights**: tick the small pictures on the page of an area. "Only in places" takes the brush to erase a
  highlight where you do not want it, or to bring it back.
- **Add effect**: glaze, chipped paint, rust, mud or blood. Choose one by its picture and brush it on. Under "Made of" say
  what an area is, such as metal or cloth: rust goes only on metal, for example, and areas that are left out are named. Choose how
  much from three pictures. Saving shows the recipe and how to paint it. "Clean" shows the picture without effects.
- **Change a colour**: all areas that have it change together, or only this one. "Original" shows the picture as it is.
- **From a 3D model**: choose the folder with the STL files, turn the model, hide parts that are in the way, and take
  pictures of it. In these pictures the brush follows grooves and edges. The model has no colours, so give each area a paint
  or a colour from another picture. The files of the model are only read, and the pictures stay without them.
- **Drop or paste** pictures and folders with STL files anywhere in the window. A message says what happens with them.
  A picture that is copied in the browser can be pasted with Ctrl+V or Cmd+V.
- **At the icon**: a right-click on it in the Dock or the taskbar offers your newest projects.
- **Projects**: choose one, then an area in the list or on the picture. Write notes, change areas. To
  change a recipe, press the colour of a step: take one of up to three other recipes from clearly different paints, or put
  drops together yourself and see the result before you mix.
- **When nothing you own is close** to a colour, the page says so. It shows what your paints can do, each best in something:
  closest overall, closest in darkness, or most vivid. Choose by eye. Below are up to two paints to buy that come closer, pure
  or mixed with one of yours. Press one, and it is on your list, and the step uses it as soon as it is on your shelf.
- **Undo** takes back the last change of a project. Nothing needs saving. Only deleting a project cannot be taken back.
- **When your shelf changes**, the project shows which open steps would get another recipe, before and after. You decide.
- **Shopping list**: what is missing, for one project or all. It can be copied.
- **Can't get it**: tick this at a paint that is sold out. It shows up to three ways without it, each beside the wanted colour: a
  mix of your paints, another paint of the same series, or a paint of the other maker, used pure. Press one, and the open steps
  that need the paint use it. "Undo" takes it back.
- **Shelf**: type a name, a code or a type. Enter adds the paint that matches. A paint you do not own shows what comes
  close to it. "Correct" changes the name, range, type or colour of a paint. "Catalogue colour" means that the colour is
  the maker's, not measured from a swatch of yours. A line names the few paints that are worth a swatch for your projects.
- **Kinds I use**: switch off types of paint that you do not use. Searches, recipes and advice leave them out. Speedpaints
  and airbrush paints are off at first.
- **Mix a colour**: recipes for a colour from a picture, a paint or a code, without a project.
- **Refine colours with a photo**: click something neutral, then each swatch, and save. This gives the same colours as
  the agent.

The agent can do the same, and each side shows what the other changed within 2 seconds.

Everything works with the keyboard alone, and nothing needs dragging: Tab, Enter, the arrow keys, Escape to go back, Ctrl+Z to
undo and Ctrl+F to search the shelf (Cmd on macOS). In a picture, the arrow keys, Page Up, Page Down, Home and End move a cross,
Space marks the place, and A, T and D choose between adding, taking away and drawing.

The window is in English or Russian. "EN" and "RU" at the bottom right of every page switch it. To add a language, copy
`crates/desktop/texts/en.ftl` to `<code>.ftl`, translate it, and add it to `LANGUAGES` in `crates/desktop/src/words.rs`.
`cargo test -p paint-desktop` then finds missing texts and texts that do not fit.

## Measuring swatches

Recipes use measured colours instead of those of the catalogue. They improve with every photo you add.

The easy way is a printed sheet:

1. Open "Swatch sheet" on the shelf, or ask the agent. The paints worth a swatch are chosen already. Save the PDF and
   print it on A4. You need a grey primer on your shelf.
2. Paint the boxes so that no paper shows through, and the four corner boxes with the primer. Let it dry.
3. Take one photo of the whole page in even light, and open it under "Refine colours", drop it on the shelf, or give it
   to the agent. All boxes are measured at once. Boxes that you did not paint are left out.

The PDFs are in `.paint-helper/swatch-sheets` in your home folder. Your own cards work too:

- Paint swatches, let them dry, and write the article code beside each.
- Have something neutral grey, white or black in the photo whose colour is known: a primed tile, a grey card.
  Two areas far apart are better than one.
- Use even light without glare. Indirect daylight is best, a table light works.
- Send the original file as JPEG, PNG or WebP. A copy compressed by a chat app counts as another photo.

Measure mixes too. A mix on the palette often differs from the calculated one, because some paints are stronger than others.
From each measured mix the program learns how strong its paints are, and later recipes with them use that:

- Count the drops, mix, paint a patch, and let it dry. Under "Mix it yourself", press "Measure this mix" and choose the
  photo. In any photo under "Refine colours" you can also say that a place is a mix.
- The swatch sheet has one box for a mix of your projects already. Choose more there if you like. Mix the drops that stand
  in the box.
- The agent does the same: "this is 2 drops of 72.021 and 1 of 72.001".
- A mix that was measured itself is marked "Measured mix" and shows its real colour.
- The page of a paint lists its mixes under "In mixes". If one does not fit the others, check its drops. To correct them,
  choose its photo again.

Exchanged drops, such as 1 and 2 instead of 2 and 1, cannot be noticed by the program.

One phone photo is only approximate. An error that all photos share, such as a wrong reference colour, does not
go away with more photos. If a code or a reference was wrong, say so, and the saved readings are corrected.

## Planning a miniature

- Send a picture of the look you want, as a file. A render, a photo or box art works.
- Send more pictures if one does not show every side or detail. Each area is measured in the picture that shows it best.
- If you have the STL files of the model, name their folder. Any side can be a picture then, also one that no render shows.
- Check the outlined areas, then correct the plan in words: "the armour is flat", "the belt has a clear texture",
  "make the cloak the colour of 72.024", "leave out the stand".
- Three highlights can be combined: layers, dry brush and edges. The program suggests what suits an area: dry brush on
  textured ones, edges on hard edges and plates, layers on round ones. Small areas get one colour, unless they are textured.
- To choose yourself, tick the small pictures under "Highlight" in the app, or ask "how would the cape look dry brushed?". They
  show a direction, not the exact brush strokes.
- A plan has no effects until you ask for them. "How would it look with effects?" shows the choices, and "add some mud to the
  boots" adds one to a saved project. The agent finds out from the picture what each area is made of, and you can correct it.
- Colours that your paints cannot reach become less vivid. Paints that only come closer to the picture are listed as
  optional.

The colours include the light in the picture. The plan stays in the conversation until you save it.

## Painting from a project

- "Save this as Knight" keeps the plan, its recipes and copies of its pictures.
- "What's next on the knight?" shows one step. "The cloak shadow is done" marks it.
- Saved recipes do not change by themselves. If you bought or used up a paint, you are told, and "update it" changes only
  steps that are not done.
- "I used 2 drops of 72.015 instead" records your own recipe. Notes work the same way.
- "What would 3 drops of 72.015 and 1 of white give?" shows the colour, and saves nothing.
- "Show me the scheme on the mini" shows the picture with all planned colours.
- "Use the red at this place of that picture for the cloak" takes a colour from any picture.
- "Take that back" undoes the last change.
- Add photos of your model or of your progress at any time. They do not change the plan.
- "What do I need for all my projects?" gives one shopping list.
- "I can't get 72.052" compares what to take instead in all projects. "Take the Warpaints one" changes them.
- "I don't use inks" leaves them out from then on.

## Your data

Your paints are in `.paint-helper/shelf.json` in your home folder, and readings from photos in
`swatches.json` next to it. Each photo in there has a list `readings` for single paints and a list `mixes` for mixes with their
drops. Swatch photos are not copied. Each project has a folder in `.paint-helper/projects`, with
`project.json` and copies of its pictures. Copy the whole `.paint-helper` folder to back everything up. You can edit the
JSON files by hand; the next request uses the change. `desktop.json` only remembers the language, the last project and
the place of the window. `--data-dir <folder>` uses another folder. Nothing is sent
anywhere by the program itself.

To add a maker, or to correct paints for good, make a folder `catalogue` in there and put JSON files into it, for example
one for each maker. All files are added to the built-in lists. If a paint is in both, yours counts. Each file is a list:

```json
[
  { "vendor": "My Maker", "code": "001", "name": "Example Blue", "range": "Base",
    "product_type": "matte", "chart_colour": "#0D407F" }
]
```

`product_type` is one of matte, satin, metallic, wash, ink, primer, varnish, effect, speedpaint, airbrush, fluorescent and
other. These may be left out:

- `chart_colour`: the colour that the maker shows.
- `estimated_colour`: used instead of `chart_colour`, for paints whose chart is far from the real paint. `estimated_from` says
  what it is based on. In the built-in lists, 17 metallics of Vallejo have one, because their charts are nearly white.
  Both the app and the agent call such a colour "estimated" until you measure the paint.
- `look`: how squares and balls of the paint are drawn: `metal`, `wet`, `glow`, `rough` or `flat`. Without it, metallics
  look like metal and all others are flat.
- `"discontinued": true`: no longer sold.

Take a paint off your shelf before you delete its list.

## Development

`.github/workflows/release.yml` tests and builds every push to `main`, except when only notes changed, and publishes it as
"Nightly". The Mac file is added afterwards, and is missing when GitHub has no Mac free. For a stable release, set `version` in `Cargo.toml`, run `cargo build` so that `Cargo.lock` follows, commit, and
push a tag with the same number:

```bash
git tag v0.1.0
git push origin main v0.1.0
```

On Mondays [Renovate](https://docs.renovatebot.com) opens pull requests with new versions of the libraries, and merges them if
the tests pass. If they fail, the pull request stays open. New versions of libraries that are named in `Cargo.toml` wait 14 days
first. The window library is left out and updated by hand, because it needs new shaders and a look at the window.

GitHub does not draw the screens, so run `cargo test -p paint-desktop --test screens` yourself after a change of the window.

Colours, sizes and distances are defined in `crates/desktop/src/look/foundation.rs`. To see all of them with every button, field and card, draw the sheet and open
`target/screens/sheet-foundation.png`, `sheet-elements.png` and `sheet-colours.png`:

```sh
SCREENS_LANGUAGE=sheet cargo test -p paint-desktop --test screens
```

Checks and a walk-through are in
the quickstarts for [recipes](specs/001-find-paint-recipe/quickstart.md),
[swatches](specs/002-measure-swatch-colours/quickstart.md),
[plans](specs/003-plan-from-reference/quickstart.md),
[projects](specs/004-save-paint-projects/quickstart.md),
the [window](specs/005-desktop-painting-desk/quickstart.md),
[projects in it](specs/006-projects-in-the-app/quickstart.md),
[3D models](specs/007-pictures-from-models/quickstart.md),
the [app on Mac and Windows](specs/009-native-app/quickstart.md),
[effects](specs/012-effects/quickstart.md) and
[replacing a paint](specs/013-replace-paint/quickstart.md). `crates/core` has the rules, `crates/desktop` the window,
`crates/paint-helper` the program and the agent's access. After an update of `gpui-kit`, run
`crates/desktop/shaders/make.sh` (needs Docker): it makes the shaders for the Windows build. How to rebuild the lists in `data/catalogue` is at the top of
`crates/core/examples/import_catalogue.rs`.

[UNSAFE.md](UNSAFE.md) lists the known `unsafe` code, with the reason for each.

## Licence

Everything in this repository is under the [MIT licence](LICENSE), except these parts, which others made:

| Part | From | Licence |
| :---- | :---- | :---- |
| `data/catalogue/vallejo.json`: codes, names, ranges and types | [Paint Commons catalog](https://github.com/paintcommons/catalog) | CC0 1.0, no conditions. About a third of the paints came there from miniature-paints: MIT, as below |
| `data/catalogue/vallejo.json`: colours | [miniature-paints](https://github.com/Arcturus5404/miniature-paints) by Rick Fleuren | [MIT](data/catalogue/LICENSE-miniature-paints) |
| `data/catalogue/army-painter.json`: names, most codes, and colours | [Paint Commons catalog](https://github.com/paintcommons/catalog) | CC0 1.0. Some of the colours came there from miniature-paints: MIT, as above |
| `data/fonts/NotoSans-Regular.ttf` | [Noto](https://github.com/notofonts/latin-greek-cyrillic) | [SIL Open Font License 1.1](data/fonts/OFL.txt) |
| `crates/desktop/shaders/*.cso` | Compiled from GPUI, the window library of Zed | [Apache 2.0](crates/desktop/shaders/LICENSE-APACHE) |
| `.specify` without `memory`, and `.claude/skills/speckit-*` | [Spec Kit](https://github.com/github/spec-kit) | [MIT](.specify/LICENSE-spec-kit) |

The finished program also contains Rust libraries, each under its own licence. The window uses GPUI and gpui-kit (Apache 2.0)
and the Lucide icons (ISC). `licences.txt` in each release has all
their texts. `packaging/licences.sh` makes it, with [cargo-about](https://github.com/EmbarkStudios/cargo-about). It stops the
build if a library brings a licence that is not in `packaging/licences.toml`.

Your own paints, projects and pictures are not part of this repository. Vallejo, The Army Painter and the
names of their paints are trademarks of their owners. This project has no connection to them.
