# Research: Measure Paint Colours from Swatch Photos

## 1. Correcting the light

**Decision**: work in linear light. For each reference area, light = photo value / true value, per channel.
Each tile is divided by the light at its position.

- One reference: the same light everywhere.
- Several: a plane fitted through them by least squares, limited to the lowest and highest light seen at the
  references. Without that limit, two references next to each other would be stretched over the whole card.

**Tested** on the user's example card with two tiles primed with 74.601 Grey (chart `#C0C0C2`) [data]:

| | Uncorrected | Corrected |
| :---- | ----: | ----: |
| Median delta E00 to the chart colour, 18 tiles | 9.5 | 7.4 |
| Bare white card, middle | `#A2A2A2` | `#E3E1E5` |

Independent colour sources differ by a median of 7 to 15 (feature 001, research.md section 2), so 7.4 shows that
the correction works, not that the result is right. The two references differ by 5% in light.

**Alternatives considered**: a colour chart with many fields (better, but the user has none; can be added
later); the bare card as built-in white (its colour is unknown, and the user does not want a built-in
reference); automatic white balance (guesses from the picture content).

**Not corrected**: contrast curves and saturation added by the phone, and lamps that distort some colours.

## 2. Sampling a tile

**Decision**: use the inner 60% of the given area, and for each channel the mean of the middle half of the
values. Dust, scratches and edges fall outside the middle half. Values keep one decimal.

- **Uneven**: the largest delta E00 between the four quarters of the area, after correction, is above **2.5**
  (`UNEVEN_LIMIT`). [data] On the example card the three visibly streaky tiles score 2.8 to 3.3 and the other
  fifteen at most 1.9.
- **Overexposed**: more than 5% of the pixels have a channel of 250 or more.
- **Too dark**: a paint tile with all channels at 3 or less; a reference with any channel below 30.
- **Not neutral**: a reference whose true colour has a CIELAB chroma above 10.
- **Uneven light**: the light at the references differs by more than 15%.

All limits are named constants and starting values.

## 3. Giving positions

**Decision**: `[left, top, right, bottom]` as fractions from 0 to 1 of the upright photo.

An agent often sees a smaller copy of the photo, so pixel positions would not match the file. The rotation
stored by the phone is applied first. A slightly tilted card is covered by using only the inner part.

**Alternatives considered**: pixels (depend on the size the agent sees); finding tiles in the tool (needs a
fixed card layout, out of scope).

## 4. Storing readings

**Decision**: `swatches.json` keeps uncorrected values. Corrected colours are calculated on every read and never
stored.

- A changed reference colour or a removed photo takes effect by itself (FR-021, SC-006), and there is no
  second copy to go out of date.
- `shelf.json` keeps its format. A `measured_colour` there is the hand-given one and wins (FR-020).
- Both files use one lock, `shelf.lock`.

**Alternatives considered**: writing the result to `measured_colour` in the shelf (mixes hand-given and
calculated values); adding readings to `shelf.json` (makes a file edited by hand long and hard to read).

**Colour of a reference paint**: hand-given, else from photos whose own references are not paints or are paints
with a hand-given colour, else chart. This single step makes "measure the primer with a grey card" work, and two
paints can never depend on each other.

## 5. Combining readings

**Decision**: the median of each CIELAB channel over all photos of a paint. Several tiles of one paint in a photo
are averaged first. With two readings the median is their mean.

The order does not matter (FR-022). With three readings, each channel of the result lies between two good
ones when only one is wrong (SC-004). A reading more than delta E00 **10** (`ODD_READING`) from the result is
pointed out, but stays in.

**Alternatives considered**: mean (one bad photo moves it); dropping odd readings silently (hides data).

## 6. Recognising a photo

**Decision**: SHA-256 of the file content.

**Limit**: a copy compressed again, for example by a chat app, has other content. Comparing pictures by
similarity could also match two real photos of the same card, which must count twice, so it is not used.

## 7. Libraries

- `image` 0.25.10 with only `jpeg`, `png` and `webp`: pure Rust, builds for all three systems, needs Rust
  1.88. It reads the rotation. It also writes the check picture as JPEG.
- `sha2` 0.11.3.
- `jiff` 1.1.1 for the local date of saving, which the standard library does not have. `rmcp` already uses it.
- **HEIC** (iPhone default) is not supported, because the readers need C libraries. The error says to export
  as JPEG. The user's photo is JPEG.
- **Colour profile**: values are read as sRGB. [data] The example photo has an sRGB profile. A photo with
  another profile gives a warning.

## 8. Pictures

**Decision**: two images. The photo, cropped to the tiles and at most 1,200 pixels wide, with outlines and codes;
and a sheet with measured and chart colour side by side for each tile. The photo is drawn first and the
existing SVG drawing goes on top, so `resvg` needs no further features.
