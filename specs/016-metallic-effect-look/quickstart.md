# Quickstart: Look of Metallics and Effects

Use a copy of the data folder, never the real one.

```sh
cargo run -p paint-core --example import_catalogue   # needs data/sources
cargo test
packaging/mac.sh
"target/release/paint-helper" --data-dir <copy>
```

| Step | Expected |
| :---- | :---- |
| Run the import program twice | No difference in `data/catalogue` after the second run. After the first, only the lines named in [research](./research.md) differ |
| Open the shelf | Silver, Glorious Gold, Hammered Copper and Tinny Tin have a sheen and are not white |
| Open Glorious Gold | "Estimated from Vallejo 72.756 Glorious Gold." and the chart colour beside it |
| Search the catalogue for "blood", "rust" and "glow" | Wet, rough and glowing. Dark Rust is crossed out |
| Add chipped paint to an area | Silver 72.052 is proposed |
| Ask for a replacement of Glorious Gold | Imperial Gold of Vallejo and True Copper of The Army Painter |
| Measure a photo with a metallic | Compared with the estimate. After saving, "Yours" counts |
| Ask the agent for the metallics on the shelf | Same colours as in the app, called estimated |
| Compare recipes of all projects before and after | No difference for matt and satin paints |

The owner compares the four metallics with their pots (SC-002) and picks the metallics out of a mixed list (SC-003).
