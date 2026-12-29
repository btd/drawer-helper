# Paint Helper

Finds out how to mix a colour from the miniature paints you own, and says when buying a paint makes more
sense. You talk to an agent such as Claude; the agent uses this program.

- "How do I mix #2F6F73?" gives a recipe in whole drops, with a picture.
- "Plan these: cloak #2F6F73, trim #C9A227" gives a shopping list and a recipe per colour.
- "Add these", with photos of your paint pots, puts them on your shelf after you confirm.
- "72.021 dries as #1F4E9A" makes later recipes use the colour of your own swatch.

The built-in catalogue has 1,408 Vallejo paints. Only matte and satin paints are mixed. Results are
estimates from chart colours, so check a dry swatch before you paint the model.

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

## Your data

Your paints are in `paint-helper/shelf.json` in your home folder. Copy this file to back it up. You can edit
it by hand; the next request uses the change. `--data-dir <folder>` uses another folder. Nothing is sent
anywhere by the program itself.

## Development

Checks and a walk-through are in
[quickstart.md](specs/001-find-paint-recipe/quickstart.md). `crates/core` has the rules, `crates/paint-helper`
the program. How to rebuild `data/catalogue/vallejo.json` is at the top of
`crates/core/examples/import_catalogue.rs`.
