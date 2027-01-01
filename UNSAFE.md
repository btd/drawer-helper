# Known unsafe code

`unsafe` marks Rust code whose memory safety the compiler cannot check. Counted on 2027-01-01.

## In this repository

Two calls, both in `close_own_console` in `crates/paint-helper/src/main.rs`. They are only in the Windows program with the
app. Mac and Linux builds have none.

| Call | Why it is needed | Why it is safe |
| :---- | :---- | :---- |
| `GetConsoleProcessList` | Tells whether the console was opened only for this program, which happens on a double-click. A console that the user started the program from must stay | The pointer and the length describe one local array, and Windows writes no more than that length. If the call fails it gives 0, and the console stays |
| `FreeConsole` | Closes that console. Otherwise a black window stays beside the app | It takes no arguments and has no conditions. Later output to the console is lost, without harm |

Functions of Windows can only be called with `unsafe`. To see all places in this repository:

```sh
grep -rnw unsafe --include='*.rs' crates
```

A new one needs a `SAFETY` comment in the code and a row here.

## In the libraries

302 of the 484 packages in the Mac program have some, 282 of 471 on Windows, and 334 of 576 on Linux. The reasons below come
from what each library is for. Their code was not reviewed.

These read files that come from outside, where a mistake would matter most:

| Library | Reads | Unsafe | Why it is there |
| :---- | :---- | :---- | :---- |
| `png`, `image-webp` | PNG and WebP | none, forbidden by the library | |
| `image` | Passes each picture to the right reader | 2 places | |
| `zune-jpeg` | JPEG, so every photo from a phone | 152 places | Vector instructions of the processor, for speed |
| `moxcms` | Colour profiles in pictures | 288 places | Vector instructions |
| `rqrr` | The code on a swatch sheet | none | |
| `serde_json` | Data files, and what the agent sends | 12 places | Text that was checked already is not checked again |
| STL files | 3D models | none, read by this repository | |

The others, by reason:

| Reason | Libraries, for example |
| :---- | :---- |
| Calls to the system, which are always `unsafe` | `windows`, `windows-sys`, `objc2-*`, `libc`, `rustix`, `mio`, `notify`, `tempfile` |
| Window and graphics card | `gpui-*`, `wgpu-*`, `accesskit_*`, `zed-font-kit` |
| Vector instructions, for speed | `tiny-skia`, `memchr`, `sha2`, `palette`, `pathfinder_simd` |
| Memory and threads, which safe code is built on | `hashbrown`, `smallvec`, `bytes`, `tokio`, `rayon`, `crossbeam-*`, `parking_lot` |
| Bytes read as numbers without a copy | `bytemuck`, `zerocopy`, `zerovec` |
