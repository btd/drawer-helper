- **Mac** (Apple silicon), `paint-helper-mac-arm64.zip`: unpack it and move "Paint Helper" to Applications. It is not
  signed by a known developer, so macOS refuses the first start: System Settings, "Privacy & Security", "Open Anyway".
  The file comes later than the others, or is missing when GitHub had no Mac to build it.
- **Windows**, `paint-helper-windows-x64.zip`: unpack it and run `install.cmd`. If Windows warns about an unknown
  publisher: "More info", then "Run anyway".
- **Linux and WSL** (Ubuntu 24.04 or newer), `paint-helper-linux-x64.tar.gz`: the window needs `libfontconfig1
  libxkbcommon-x11-0 mesa-vulkan-drivers`.

`licences.txt` has the licences of everything in the program.

Your paints and projects are not touched. Use the same version everywhere: an older program cannot read what a newer
one saved.
