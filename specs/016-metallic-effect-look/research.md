# Research: Look of Metallics and Effects

## 1. Which colours are wrong

**Decision**: correct Game Color Metallic (9) and Liquid Gold (8).

**Rationale** [data]: every metallic of both catalogues was listed with lightness and chroma. In these two ranges all are nearly white and have almost no chroma. In the ranges that have "Metal" in their name the values fit the names.

**Also found**: 13 metallics of Premium Airbrush have the same fault (Gold is `#F0E3D2`). All are discontinued and for the airbrush, which the owner does not use, so their colours stay. They get the look of metal.

**Also found**: 77.660 Gloss Black Primer and 77.657 Gloss Metal Varnish are listed as metallics. They would get a sheen and could count as bare metal. The import program gives them their real types.

## 2. Estimates

**Decision**: the import program has a table of a code and the code whose colour it takes.

| Paint | Takes | Colour |
| :---- | :---- | :---- |
| 72.052 Silver | 72.752 Silver, Game Air | `#A7ACB0` |
| 72.053 Chainmail | 72.753 Chain Mail Silver, Game Air | `#AEAEAE` |
| 72.054 Dark Gunmetal | 72.754 Gunmetal, Game Air | `#6E6F71` |
| 72.055 Polished Gold | 72.755 Polished Gold, Game Air | `#EBAE00` |
| 72.056 Glorious Gold | 72.756 Glorious Gold, Game Air | `#C4905E` |
| 72.057 Bright Bronze | 72.757 Bright Bronze, Game Air | `#95664C` |
| 72.058 Brassy Brass | 72.758 Brassy Brass, Game Air | `#A15323` |
| 72.059 Hammered Copper | 69.061 Copper, Mecha Color | `#9A5B3A` |
| 72.060 Tinny Tin | Nothing. Confirmed by the owner in the sketch | `#6B5A50` |
| 70.790 Silver | 72.752 Silver, Game Air | `#A7ACB0` |
| 70.791 Gold | 69.059 Gold, Mecha Color | `#AC8424` |
| 70.792 Old Gold | 69.060 Old Gold, Mecha Color | `#9C8448` |
| 70.793 Rich Gold | 70.996 Gold, Model Color | `#996728` |
| 70.794 Red Gold | 72.756 Glorious Gold, Game Air | `#C4905E` |
| 70.795 Green Gold | 77.136 Greenish Gold, True Metallic Metal | `#7B6A34` |
| 70.796 White Gold | 77.725 Gold, Metal Color | `#AAA184` |
| 70.797 Copper | 69.061 Copper, Mecha Color | `#9A5B3A` |

**Alternatives**: darkening the maker's value by a formula. The nearly white values have lost their chroma, so gold would become grey-brown. Other makers' paints: less alike, and the specification asks for the same maker.

## 3. Which colour counts

**Decision**: a colour given by hand or from photos, then an own colour on the shelf entry, then the estimate, then the chart. `colour_used` gets the value `estimated`.

- A photo of a measured metallic is compared with the estimate, because the chart would always differ a lot.
- The warning "most colours are lighter than their chart" leaves out paints with an estimate. They say nothing about the light.
- A paint with an estimated colour is no reference for the light in a photo. The user is asked for its colour or another place, as for a paint without a colour.

## 4. Bare metal

**Decision**: the colour of bare metal becomes that of Silver, `#A7ACB0`. An owned metallic counts as bare metal with chroma below 10 and b* at most 5.

**Rationale** [data]: chroma alone does not separate them. Tinny Tin has 9.8, and Metal Color Copper `#9C8F87` has 7, as much as some steels. Both are yellowish. With the two limits, silvers, steels, aluminium, gunmetals and chrome remain, and no copper, tin, brass, bronze or gold of either maker. Rough Iron and Death Metal, both brownish, no longer count.

## 5. Look of a paint

**Decision**: an optional value in the catalogue. Without it, metallics look like metal and everything else is flat. The import program sets it for effects by name, and for metallics with another type: airbrush metallics, Liquid Gold and those of Arte Deco.

**Alternatives**: guessing from the name while the program runs. "Gold Yellow" and "Chrome Yellow" are matt, and "Cold Grey" of Game Air is not a metallic.

| Look | Effects |
| :---- | :---- |
| Wet | 72.600 Vomit, 72.601 Fresh Blood, 72.602 Thick Blood, 72.603 Demon Blood, 72.606 Bile, 72.607 Acid, WP3163 Disgusting Slime, WP3165 True Blood, WP3169 Oil Stains, WP3170 Oozing Vomit |
| Rough | 72.604 Frost, 72.605 Green Rust, 72.608 Corrosion, 72.609 Rust, 72.610 Galvanic Corrosion, 72.611 Moss and Lichen, WP3166 Dark Rust, WP3167 Fresh Rust, WP3168 Verdigris |
| Glow | WP3176 to WP3180 |
| Flat | WP3164 Dry Blood |

## 6. Drawing

**Decision**: the core writes a look as SVG for a given width and height. The app turns it into pixels with the code that exists and keeps the picture. Pictures for the agent put the same SVG inside a ball, below its light and shade.

**Rationale**: drawn once, so that both are alike. The gradients of the app's toolkit have two colours only, and a sheen needs five.

**Prototype** [data]: 15 paints at 44, 80 and 120 pixels and as a card of 150 × 80.

| Look | Own colour unchanged | Time for 44 to 600 × 160 pixels |
| :---- | :---- | :---- |
| Metal | 47 % in a square, 85 % in a wide card. The band becomes narrower to pass 50 % | 0.1 to 1.5 ms |
| Wet | 96 % | 0.1 to 0.5 ms |
| Rough | 75 to 82 % | 0.3 to 2.9 ms |
| Glow | 77 % | 0.1 to 3.2 ms |

All looks can be told apart at 44 pixels, with Gunmetal Blue `#282834` and Mithril `#FFFFFF` as the extremes. The times include writing a PNG file, which the app does not need.

The dot beside a name (20 pixels) marks an area in the list of a model and never a paint, so it stays flat.
