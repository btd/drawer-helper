# Research: Several Ways to a Colour, and Replacing a Paint

Numbers are from 2027-01-01: the real mixing model, the owner's shelf (38 matte Game Color paints), chart colours. Differences are delta E00.

## 1. Where the series rule lives

**Decision**: in the search itself. Each paint given to the solver carries its series (maker and range), and the loop skips a pair or triple as soon as the series differ. The reader of hand-made mixes checks the same. A paint without a range is a series of its own, so it is only used pure.

**Rationale**: [code] every recipe comes from one loop in `solver.rs`, and every mix by hand, from the app or the agent, goes through one reader in `project.rs`. Two places cover all ways.

**Rejected**: searching once per series and merging. Same result, but ties and sharing would have to be settled again.

## 2. Further recipes

**Decision**: start with the recommended recipe. Then go through the recipes that the search for shared paints already finds (best drops for each set of paints, at most 1.5 further away than the closest, same verdict), closest first. Take one if its main paint is new and it shares at most half of the paints of the smaller recipe with each one taken before. Stop at four. With equal drops, the first paint in catalogue order is the main one.

[data] 235 colours the owner does not own:

| Clearly different recipes | 1 | 2 | 3 | 4 or more |
| :---- | ----: | ----: | ----: | ----: |
| Colours | 128 | 59 | 26 | 22 |

**Effect to know**: today's further recipes were the closest one with one, two and three paints. Those often have the same main paint, for example with and without a third paint. They are no longer offered beside each other. The user can still get there by changing the drops by hand.

**Cost**: [data] 0.67 s for all 235 colours together, release build. A request has a few colours.

## 3. What is "close enough" for a replacement

**Decision**: 5, the existing `NEAR_LIMIT`. No new value.

[data] One of the owner's pots runs out, or another Game Color paint is wanted. Number of paints for which a way is within the limit:

| | Own mix | Other Game Color to buy | Fanatic, pure | No way |
| :---- | ----: | ----: | ----: | ----: |
| 38 owned, limit 5 | 32 | 10 | 20 | **0** |
| 38 owned, limit 8 | 36 | 17 | 34 | 0 |
| 73 not owned, limit 5 | 73 | 27 | 34 | **0** |

The hard ones are Black (own mix 11.4, Fanatic 0), Moon Yellow (10.6, 4.8) and Dead White (7.5, 0). So Warpaints helps exactly where mixing cannot.

A step can be further than 5 from its colour already with the paint. [data] In the owner's project Night Blue is 7.1 away from a very dark blue, and the best mix without it 5.8. A replacement that is no further away than the plan is therefore close enough too.

**Rejected**: 8 or 10. It adds choices that look clearly different, and no paint needs them.

## 4. When the user meets "Can't get it"

[data] For 1,500 random colours, the owner's shelf leads to advice to buy 6 times with all Vallejo paints, and 4 times with Game Color only. So a colour hardly ever needs a new paint. The usual case is a **pot that ran out**: [code] a saved recipe that needs it puts it on the shopping list already (`to_buy`).

**Decision**: the button is at every paint that is not owned: shopping list, step and page of the paint. The colour to reach is that of the step, not of the paint. On the page of a paint that no open step needs, it is the paint's own colour, and the tiles only inform.

## 5. Taking a paint that still has to be bought

**Decision**: the step waits for that paint, as for any advised one: advice `buy`, the paint in `suggested`, the best own mix beside it. New is a mark that the user chose it, so that planning again keeps it. When the paint is added to the shelf, the step uses it, as today.

**Rejected**: a recipe with one drop of the paint. Recipes only have owned paints (constitution II), and the app would say "no longer on your shelf".

**To keep in mind**: [code] choosing an own mix keeps a closer suggested paint as optional. A paint that is marked as not available must be dropped there, otherwise it would stay on the list.

A step that uses a metallic or wash as it is gets the other paint as its paint.

## 6. Kinds of paint

**Decision**: the type of a paint stays its kind. `contrast` is renamed to `speedpaint`. All paints of Game Air, Model Air, Mecha Color (without its washes), Premium Airbrush and True Metallic Metal Airbrush get the type `airbrush`, also metallic and fluorescent ones: 399 today, 451 after it. Metal Color stays metallic, because the list does not say that it is only for the airbrush.

Speedpaint and airbrush are off until the user says otherwise. Each known paint tells whether its kind is in use, so advice, search, effects and lookup ask one field.

Finding a paint by name prefers kinds in use and owned paints. [data] "Wolf Grey" is Game Color, Game Air and a spray today, and Fanatic too from now on. Without the airbrush paint and with the owned one first, fewer questions are left. A code always finds its paint, also of a kind that is off.

## 7. Which series to buy

**Decision**: the series with the most owned matte or satin paints that are mixable. Equal numbers: Game Color, then by name. Worked out each time, nothing saved.

The other series for "pure" is Warpaints Fanatic, or Game Color if the paint is from Fanatic.

## 8. The list of Warpaints Fanatic

**Decision**: a second file in `data/catalogue/`, written by the existing import program from the downloaded list. The 54 paints that are not acrylics get their codes from a table in the order of the maker's printed overview. Gloss and Matt Varnish come from that table alone. The import fails if a name of the list is not in the table, or the other way round.

| Type in the list | Type here |
| :---- | :---- |
| acrylic | matte |
| metallic, wash, effect, primer | the same |
| Gloss Varnish, Matt Varnish | varnish |
| Wash Medium, Retarder, Stabilizer | other |

8 of them have no colour. That is allowed today.

The 54 in the order of the printed overview, which gives the codes:

| Codes | Names |
| :---- | :---- |
| WP3163 to WP3180, effects | Disgusting Slime, Dry Blood, True Blood, Dark Rust, Fresh Rust, Verdigris, Oil Stains, Oozing Vomit, Warpaints Stabilizer, Warpaints Retarder, Gloss Varnish, Matt Varnish, Brush-On Primer, Plasma Coil Glow, Data System Glow, Lens Flare Glow, Radiation Glow, Power Node Glow |
| WP3181 to WP3198, metallics | Rough Iron, Red Copper, Weapon Bronze, True Copper, Evil Chrome, True Brass, Tainted Gold, Greedy Gold, Bright Gold, Mithril, Shining Silver, Plate Mail Metal, Gun Metal, Cobalt Metal, Death Metal, Dark Emerald, Glittering Green, Gemstone Red |
| WP3199 to WP3216, washes | Dark Tone, Strong Tone, Soft Tone, Light Tone, Sepia Tone, Rust Tone, Dark Red Tone, Red Tone, Orange Tone, Green Tone, Military Shade, Blue Tone, Dark Blue Tone, Purple Tone, Magenta Tone, Strong Skin Shade, Dark Skin Shade, Wash Medium |

## 9. New tools

**Decision**: two new tools, 24 in all: `paint_replacements` (only reads) and `shelf_kinds`. Marking goes into `shelf_update`, taking into `project_update`.

**Rejected**: one tool that asks, marks and takes. Reading and changing would share one permission.
