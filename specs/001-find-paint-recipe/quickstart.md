# Quickstart: Validate Find a Paint Recipe

Tool inputs and outputs are in [contracts/mcp-tools.md](contracts/mcp-tools.md).

## Setup

```bash
cargo install --path crates/paint-helper
claude plugin marketplace add "$PWD"
claude plugin install paint-helper@paint-helper-local
```

Start a new Claude session afterwards. To update, run the `cargo install` line again. If Claude cannot find
the program, set `PAINT_HELPER_BIN` to its full path.

`rustup` installs the pinned Rust version on the first `cargo` command.

**Linux and Windows builds**, from macOS. Windows needs `brew install mingw-w64`:

```bash
cargo build --release --target x86_64-unknown-linux-musl
cargo build --release --target x86_64-pc-windows-gnu
```

**Agents in WSL** should use the Windows program, so that Windows and WSL share one shelf. Install the
plugin there too, and set this before starting Claude:

```bash
export PAINT_HELPER_BIN=/mnt/c/path/to/paint-helper.exe
```

## 1. Automated checks

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo test --release -p paint-core --test performance -- --ignored
```

Expected: all pass. The last command covers SC-002 and SC-010.

## 2. Walk through with an agent

| Say | Expect |
| :---- | :---- |
| "What paints do I own?" on an empty shelf | No paints yet, and how to add them |
| "I own Vallejo 72.001, 72.005, 72.021 and 72.051" | Four paints added |
| "Add these", with a photo of paint pots | One list of recognised and unsure paints; saved after one confirmation |
| "Add Vallejo Black" | Several matches, nothing added |
| "How do I mix #2F6F73?" | Advice, recipe, picture, dry-swatch reminder |
| "And a bright magenta #D5007F?" | Out of reach, with a paint to buy or "not reachable" |
| "Match Vallejo 72.052 Silver" | Cannot be mixed; use it or buy it |
| "Plan these: cloak #2F6F73, trim #C9A227, skin #D9A066" | Shopping list, overview, three answers |
| "72.021 dries as #1F4E9A" | Both colours kept; recipes now use the measured one |
| "72.005 is used up" | No longer used in recipes |

Edit `~/.paint-helper/shelf.json` by hand between two requests: the next answer uses the change.

## 3. Check on Windows and WSL

For a separate agent on Windows. Copy the whole repository folder to the Windows machine, without
`target/` except for the two executables:

| System | File |
| :---- | :---- |
| Windows | `target/x86_64-pc-windows-gnu/release/paint-helper.exe` |
| Linux | `target/x86_64-unknown-linux-musl/release/paint-helper` |

Both were built on macOS and have not been started on Windows or Linux yet. Never use the real shelf in
`.paint-helper` in the home folder for these checks. Always pass an empty test folder with `--data-dir`.

1. **Program starts.** Run `paint-helper.exe --version` in PowerShell and `./paint-helper --version` in WSL
   (after `chmod +x paint-helper`). Expected: `paint-helper 0.1.0`.
2. **Automated checks.** Run all four commands from section 1 in Windows and in WSL. This needs Rust from
   <https://rustup.rs>; `rustup` installs the pinned version by itself. On Windows, Rust also needs the
   Visual Studio C++ build tools. Expected: all tests pass, including `shelf_edit`, which covers file
   locking and safe saving.
3. **Tools through an agent.** Connect each executable to an agent on its own system, then start a new
   session and repeat section 2:

   ```powershell
   claude mcp add paint-test -- C:\path\to\paint-helper.exe mcp --data-dir C:\path\to\test-shelf
   ```

   ```bash
   claude mcp add paint-test -- /path/to/paint-helper mcp --data-dir /path/to/test-shelf
   ```

4. **One shelf for Windows and WSL.** In WSL, connect the Windows executable instead, with the same Windows
   folder: `/mnt/c/path/to/paint-helper.exe mcp --data-dir 'C:\path\to\test-shelf'`. Add a paint in WSL,
   then list the shelf in Windows. Expected: the paint is there.
5. **Two agents at once.** With both sessions from step 4 open, add a different paint in each at the same
   time. Expected: both are saved, or one is told that nothing was saved and to try again.
6. **Swatches.** Do the first two rows of section 2 in the
   [swatch quickstart](../002-measure-swatch-colours/quickstart.md) with `swatch_measure` and `swatch_save`, then
   list and remove the photo with `swatch_list` and `swatch_remove`. In WSL with the Windows program, use a photo
   from the Linux file system. Expected: the agent converts the path with `wslpath -w`.
7. **Plan.** Do the first two rows of section 2 in the
   [plan quickstart](../003-plan-from-reference/quickstart.md) with `reference_plan`, with the picture path converted
   as in step 6. Expected: both pictures and a plan.
8. **Project.** Save the plan from step 7 with `project_save`, in WSL with the Windows program and a picture from the Linux
   file system. Then open it with `project_open` from Windows, mark a step, and open it again from WSL. Expected: the same
   recipes and pictures on both sides, and the step is done.
9. **Remove the test entry** with `claude mcp remove paint-test` on each system. Then install the plugin as in
   Setup, with `PAINT_HELPER_BIN` set to the full path of the Windows executable, and ask "What paints do
   I own?". Expected: an answer from the tool `shelf_list`.

Report for each step and system: passed or failed. For a failure, add the exact command, the full output
and the content of `shelf.json` in the test folder.
