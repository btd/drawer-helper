//! Builds `data/catalogue/vallejo.json` and `data/catalogue/army-painter.json` from two downloaded
//! sources.
//!
//! Run from the repository root:
//!
//! ```sh
//! mkdir -p data/sources/paintcommons
//! curl -fsSL -o data/sources/arcturus-vallejo.md \
//!   https://raw.githubusercontent.com/Arcturus5404/miniature-paints/3dbce76/paints/Vallejo.md
//! curl -fsSL https://codeload.github.com/paintcommons/catalog/tar.gz/46946c5 |
//!   tar xz -C data/sources/paintcommons --strip-components 1
//! cargo run -p paint-core --example import_catalogue
//! ```

use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
};

use paint_core::{
    catalogue::{CataloguePaint, ProductType},
    colour::Colour,
};
use serde::Deserialize;

#[derive(Deserialize)]
struct SourcePaint {
    code: Option<String>,
    name: String,
    range: String,
    r#type: String,
    status: String,
    colour: Option<SourceColour>,
}

#[derive(Deserialize)]
struct SourceColour {
    hex: Option<String>,
}

fn product_type(range: &str, source_type: &str) -> Result<ProductType, String> {
    const AIRBRUSH: [&str; 5] = [
        "Game Air",
        "Model Air",
        "Mecha Color",
        "Premium Airbrush",
        "True Metallic Metal Airbrush",
    ];
    if source_type != "wash" && AIRBRUSH.iter().any(|r| range.starts_with(r)) {
        return Ok(ProductType::Airbrush);
    }
    if range.contains("Fluo") {
        return Ok(ProductType::Fluorescent);
    }
    Ok(match source_type {
        "acrylic" => ProductType::Matte,
        other => ProductType::parse(other).ok_or(format!("unknown type {other}"))?,
    })
}

/// Joins letters the source split after "fi" and "fl".
fn repair_name(name: &str) -> String {
    name.trim()
        .replace("\u{fb01} ", "fi")
        .replace("\u{fb02} ", "fl")
        .replace("fi c", "fic")
}

fn read_colours(text: &str) -> HashMap<String, String> {
    text.lines()
        .filter_map(|line| {
            let cells: Vec<&str> = line.split('|').collect();
            let hex = line.rsplit('`').nth(1)?;
            (cells.len() > 8 && hex.starts_with('#'))
                .then(|| (cells[2].trim().to_owned(), hex.to_owned()))
        })
        .collect()
}

/// Larger bottles of a paint, which have their own codes and are missing from both sources.
const LARGE_BOTTLES: [(&str, [&str; 2]); 3] = [
    ("70.600", ["73.600", "74.600"]),
    ("70.601", ["73.601", "74.601"]),
    ("70.602", ["73.602", "74.602"]),
];

/// Paints of Warpaints Fanatic without codes in the source, in the order of the printed overview of
/// the manufacturer, in which the codes follow each other from this one.
const FIRST_UNNUMBERED: usize = 3163;
const UNNUMBERED: [(&str, [&str; 18]); 3] = [
    (
        "Warpaints Fanatic Effects",
        [
            "Disgusting Slime",
            "Dry Blood",
            "True Blood",
            "Dark Rust",
            "Fresh Rust",
            "Verdigris",
            "Oil Stains",
            "Oozing Vomit",
            "Warpaints Stabilizer",
            "Warpaints Retarder",
            "Gloss Varnish",
            "Matt Varnish",
            "Brush-On Primer",
            "Plasma Coil Glow",
            "Data System Glow",
            "Lens Flare Glow",
            "Radiation Glow",
            "Power Node Glow",
        ],
    ),
    (
        "Warpaints Fanatic Metallic",
        [
            "Rough Iron",
            "Red Copper",
            "Weapon Bronze",
            "True Copper",
            "Evil Chrome",
            "True Brass",
            "Tainted Gold",
            "Greedy Gold",
            "Bright Gold",
            "Mithril",
            "Shining Silver",
            "Plate Mail Metal",
            "Gun Metal",
            "Cobalt Metal",
            "Death Metal",
            "Dark Emerald",
            "Glittering Green",
            "Gemstone Red",
        ],
    ),
    (
        "Warpaints Fanatic Wash",
        [
            "Dark Tone",
            "Strong Tone",
            "Soft Tone",
            "Light Tone",
            "Sepia Tone",
            "Rust Tone",
            "Dark Red Tone",
            "Red Tone",
            "Orange Tone",
            "Green Tone",
            "Military Shade",
            "Blue Tone",
            "Dark Blue Tone",
            "Purple Tone",
            "Magenta Tone",
            "Strong Skin Shade",
            "Dark Skin Shade",
            "Wash Medium",
        ],
    ),
];
/// The only ones that the source does not have.
const VARNISHES: [&str; 2] = ["Gloss Varnish", "Matt Varnish"];

type Paints = BTreeMap<String, CataloguePaint>;

fn add(paints: &mut Paints, paint: CataloguePaint) -> Result<(), String> {
    match paints.insert(paint.code.clone(), paint) {
        Some(other) => Err(format!("code {} is used twice", other.code)),
        None => Ok(()),
    }
}

fn read_source(file: &str) -> Result<Vec<SourcePaint>, Box<dyn Error>> {
    Ok(serde_json::from_str(&fs::read_to_string(file)?)?)
}

fn army_painter() -> Result<Paints, Box<dyn Error>> {
    let paint = |code: String, name: &str, range: &str, product_type, colour| CataloguePaint {
        vendor: "The Army Painter".into(),
        code,
        name: name.into(),
        range: range.into(),
        product_type,
        chart_colour: colour,
        discontinued: false,
    };
    let mut paints = Paints::new();
    let mut unnumbered = HashMap::new();
    for part in ["", "-effects", "-metallic", "-wash"] {
        let folder = "data/sources/paintcommons/paints/the-army-painter";
        for source in read_source(&format!("{folder}/warpaints-fanatic{part}.json"))? {
            let colour = source.colour.and_then(|c| c.hex).map(Colour::Hex);
            if source.r#type != "acrylic" {
                unnumbered.insert(source.name, (source.r#type, colour));
                continue;
            }
            let code = source.code.ok_or(format!("{} has no code", source.name))?;
            let kind = ProductType::Matte;
            add(
                &mut paints,
                paint(code, &source.name, &source.range, kind, colour),
            )?;
        }
    }
    let names = UNNUMBERED.iter();
    let names = names.flat_map(|(range, names)| names.iter().map(move |name| (*range, *name)));
    for (place, (range, name)) in names.enumerate() {
        let code = format!("WP{}", FIRST_UNNUMBERED + place);
        let (kind, colour) = match unnumbered.remove(name) {
            None if VARNISHES.contains(&name) => (ProductType::Varnish, None),
            None => return Err(format!("{name} is not in the source").into()),
            Some((kind, colour)) => match name {
                "Warpaints Stabilizer" | "Warpaints Retarder" | "Wash Medium" => {
                    (ProductType::Other, colour)
                }
                _ => {
                    let kind = ProductType::parse(&kind).ok_or(format!("unknown type {kind}"))?;
                    (kind, colour)
                }
            },
        };
        add(&mut paints, paint(code, name, range, kind, colour))?;
    }
    if let Some(name) = unnumbered.keys().next() {
        return Err(format!("{name} has no code").into());
    }
    Ok(paints)
}

fn vallejo() -> Result<Paints, Box<dyn Error>> {
    let colours = read_colours(&fs::read_to_string("data/sources/arcturus-vallejo.md")?);
    let mut paints = Paints::new();
    for entry in fs::read_dir("data/sources/paintcommons/paints/vallejo")? {
        let list: Vec<SourcePaint> = serde_json::from_str(&fs::read_to_string(entry?.path())?)?;
        for paint in list {
            let code = paint.code.ok_or(format!("{} has no code", paint.name))?;
            let paint = CataloguePaint {
                vendor: "Vallejo".into(),
                product_type: product_type(&paint.range, &paint.r#type)?,
                chart_colour: colours.get(&code).cloned().map(Colour::Hex),
                name: repair_name(&paint.name),
                discontinued: paint.status == "discontinued",
                code,
                range: paint.range,
            };
            add(&mut paints, paint)?;
        }
    }

    for (small, large) in LARGE_BOTTLES {
        let small = paints
            .get(small)
            .ok_or(format!("{small} is missing"))?
            .clone();
        for code in large {
            let paint = CataloguePaint {
                code: code.into(),
                discontinued: false,
                ..small.clone()
            };
            if paints.insert(code.into(), paint).is_some() {
                return Err(format!("{code} is now in the source").into());
            }
        }
    }

    Ok(paints)
}

fn save(file: &str, paints: &Paints) -> Result<(), Box<dyn Error>> {
    println!("\n{file}");
    let mut file = fs::File::create(file)?;
    let lines: Result<Vec<_>, _> = paints.values().map(serde_json::to_string).collect();
    writeln!(file, "[\n{}\n]", lines?.join(",\n"))?;

    let current = paints.values().filter(|p| !p.discontinued);
    let coloured = current.clone().filter(|p| p.chart_colour.is_some());
    println!(
        "{} paints, {} current, {} current with a colour",
        paints.len(),
        current.count(),
        coloured.count()
    );
    for p in paints.values().filter(|p| p.chart_colour.is_none()) {
        let state = if p.discontinued {
            "discontinued"
        } else {
            "current"
        };
        println!("no colour: {} {} ({}, {state})", p.code, p.name, p.range);
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    save("data/catalogue/vallejo.json", &vallejo()?)?;
    save("data/catalogue/army-painter.json", &army_painter()?)
}
