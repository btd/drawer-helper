# Paint Helper

Finds out how to mix a colour from the miniature paints you own, and says when buying a paint makes more
sense. You talk to an agent such as Claude; the agent uses this program.

- "How do I mix #2F6F73?" gives a recipe in whole drops, with a picture.
- "Plan these: cloak #2F6F73, trim #C9A227" gives a shopping list and a recipe per colour.
- "Add these", with photos of your paint pots, puts them on your shelf after you confirm.
- "Measure these", with a photo of painted swatches, saves the real colours of your paints after you confirm.
- "I want to paint this", with a picture of a miniature, gives shadow, base and highlight recipes for each area,
  one shopping list and a black-and-white contrast check.
- "72.021 dries as #1F4E9A" makes later recipes use the colour of your own swatch.

The built-in catalogue has 1,414 Vallejo paints. Only matte and satin paints are mixed. Results are
estimates from chart or photo colours, so check a dry swatch before you paint the model.

## Setup

Needs [Rust](https://rustup.rs) and Claude Code. Run in this folder:

```bash
cargo install --path crates/paint-helper
claude plugin marketplace add "$PWD"
claude plugin install paint-helper@paint-helper-local
```

Start a new Claude session. To update the program, run the first command again.

- **Windows**: use the same commands in PowerShell, or build the program on macOS (below) and set
  `PAINT_HELPER_BIN` to the full path of `paint-helper.exe`.
- **WSL**: set `PAINT_HELPER_BIN=/mnt/c/path/to/paint-helper.exe`, so that Windows and WSL use the same shelf.
  A Linux program in WSL would keep a second shelf.
- **Another agent**: start `paint-helper mcp` as an MCP server over stdio. The photo skill is part of the
  Claude plugin.

Build for Linux and Windows on macOS, after `brew install mingw-w64`:

```bash
cargo build --release --target x86_64-unknown-linux-musl
cargo build --release --target x86_64-pc-windows-gnu
```

## Measuring swatches

Recipes use measured colours instead of the vendor's chart. They improve with every photo you add.

- Paint swatches, let them dry, and write the article code beside each.
- Have something neutral grey, white or black in the photo whose colour is known: a primed tile, a grey card.
  Two areas far apart are better than one.
- Use even light without glare. Indirect daylight is best, a table light works.
- Send the original file as JPEG, PNG or WebP. A copy compressed by a chat app counts as another photo.

One phone photo is only approximate. An error that all photos share, such as a wrong reference colour, does not
go away with more photos. If a code or a reference was wrong, say so, and the saved readings are corrected.

## Planning a miniature

- Send one picture of the look you want, as a file. A render, a photo or box art works.
- Check the outlined areas, then correct the plan in words: "the armour is flat", "the belt has a clear texture",
  "make the cloak the colour of 72.024", "leave out the stand".
- Textured areas always get a highlight. Small areas get one colour otherwise. On flat areas, shadow and highlight
  are optional.
- Colours that your paints cannot reach become less vivid. Paints that only come closer to the picture are listed as
  optional.

The colours include the light in the picture. The plan is not saved; it stays in the conversation.

## Your data

Your paints are in `paint-helper/shelf.json` in your home folder, and readings from photos in
`swatches.json` next to it. Photos themselves are not copied. Copy both files to back them up. You can edit them
by hand; the next request uses the change. `--data-dir <folder>` uses another folder. Nothing is sent
anywhere by the program itself.

## Development

Checks and a walk-through are in
the quickstarts for [recipes](specs/001-find-paint-recipe/quickstart.md),
[swatches](specs/002-measure-swatch-colours/quickstart.md) and
[plans](specs/003-plan-from-reference/quickstart.md). `crates/core` has the rules, `crates/paint-helper`
the program. How to rebuild `data/catalogue/vallejo.json` is at the top of
`crates/core/examples/import_catalogue.rs`.
