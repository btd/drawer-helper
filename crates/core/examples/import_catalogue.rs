//! Builds `data/catalogue/vallejo.json` from two downloaded sources.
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
    code: String,
    name: String,
    range: String,
    r#type: String,
    status: String,
}

fn product_type(range: &str, source_type: &str) -> Result<ProductType, String> {
    if range.contains("Fluo") {
        return Ok(ProductType::Fluorescent);
    }
    let airbrush = ["Game Air", "Model Air", "Mecha Color", "Premium Airbrush"];
    Ok(match source_type {
        "acrylic" if airbrush.iter().any(|r| range.starts_with(r)) => ProductType::Airbrush,
        "acrylic" => ProductType::Matte,
        "speedpaint" => ProductType::Contrast,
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

fn main() -> Result<(), Box<dyn Error>> {
    let colours = read_colours(&fs::read_to_string("data/sources/arcturus-vallejo.md")?);
    let mut paints = BTreeMap::new();
    for entry in fs::read_dir("data/sources/paintcommons/paints/vallejo")? {
        let list: Vec<SourcePaint> = serde_json::from_str(&fs::read_to_string(entry?.path())?)?;
        for paint in list {
            let paint = CataloguePaint {
                vendor: "Vallejo".into(),
                product_type: product_type(&paint.range, &paint.r#type)?,
                chart_colour: colours.get(&paint.code).cloned().map(Colour::Hex),
                name: repair_name(&paint.name),
                discontinued: paint.status == "discontinued",
                code: paint.code,
                range: paint.range,
            };
            if let Some(other) = paints.insert(paint.code.clone(), paint) {
                return Err(format!("code {} is used twice", other.code).into());
            }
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

    let mut file = fs::File::create("data/catalogue/vallejo.json")?;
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
