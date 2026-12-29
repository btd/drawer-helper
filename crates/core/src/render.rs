//! Comparison images: every colour on the same shaded sphere, in colour and in greyscale.

use std::{fmt::Write as _, sync::LazyLock};

use resvg::{tiny_skia, usvg};

use crate::{
    advice::{Recipe, TargetResult},
    colour::{Lab, fits_screen, screen_hex},
};

const CELL: usize = 260;
const RADIUS: usize = 84;
const SPHERE: usize = 2 * RADIUS + 24;
const LINE: usize = 22;
const MARGIN: usize = 20;
/// Characters that fit in one cell at the normal text size.
const LINE_CHARS: usize = 27;

/// One sphere with its text.
struct Item {
    title: String,
    lines: Vec<String>,
    colour: Lab,
}

fn target_item(result: &TargetResult, colour: Lab) -> Item {
    let mut lines = wrap(&result.target.name);
    if !fits_screen(colour) {
        lines.push("approximate on screen".into());
    }
    Item {
        title: "Target".into(),
        lines,
        colour,
    }
}

fn recipe_item(title: String, recipe: &Recipe) -> Item {
    let mut lines = Vec::new();
    for i in &recipe.ingredients {
        let unit = if i.drops == 1 { "drop" } else { "drops" };
        lines.extend(wrap(&format!(
            "{} {unit} {} {}",
            i.drops, i.paint.code, i.paint.name
        )));
    }
    lines.push(format!("delta E {:.1}", recipe.delta_e));
    Item {
        title,
        lines,
        colour: recipe.predicted,
    }
}

fn items(result: &TargetResult, with_alternatives: bool) -> Vec<Item> {
    let Some(colour) = result.target.lab() else {
        return Vec::new();
    };
    let mut items = vec![target_item(result, colour)];
    if let Some(recipe) = &result.recommended {
        items.push(recipe_item(result.recommended_label().into(), recipe));
    }
    if with_alternatives {
        for (n, recipe) in result.alternatives.iter().enumerate() {
            items.push(recipe_item(format!("Alternative {}", n + 1), recipe));
        }
    }
    if let Some(suggested) = &result.suggested
        && let Some(colour) = suggested.paint.lab()
    {
        let mut lines = wrap(&suggested.paint.label());
        lines.push("not owned".into());
        if result.verdict.is_some() {
            lines.push(format!("delta E {:.1}", suggested.delta_e));
        }
        items.push(Item {
            title: "To buy".into(),
            lines,
            colour,
        });
    }
    items
}

/// The target next to every offered recipe and any paint to buy, with a greyscale row.
/// `None` when the target has no colour value.
pub fn comparison_svg(result: &TargetResult) -> Option<String> {
    let items = items(result, true);
    if items.is_empty() {
        return None;
    }
    let text_height = text_height(&items);
    let mut svg = Svg::default();
    for (column, item) in items.iter().enumerate() {
        let x = MARGIN + column * CELL;
        svg.sphere(x, MARGIN, item.colour);
        svg.text(x, MARGIN + SPHERE, item);
        svg.sphere(x, MARGIN + SPHERE + text_height, grey(item.colour));
    }
    let height = 2 * MARGIN + 2 * SPHERE + text_height;
    Some(svg.finish(2 * MARGIN + items.len() * CELL, height))
}

/// One row for each target with its recommended recipe and any paint to buy, in colour on the
/// left and in greyscale on the right. `None` when no target has a colour value.
pub fn overview_svg(results: &[TargetResult]) -> Option<String> {
    let rows: Vec<_> = results
        .iter()
        .map(|r| items(r, false))
        .filter(|r| !r.is_empty())
        .collect();
    let columns = rows.iter().map(Vec::len).max()?;
    let mut svg = Svg::default();
    let mut y = MARGIN;
    for items in &rows {
        for (column, item) in items.iter().enumerate() {
            let x = MARGIN + column * CELL;
            svg.sphere(x, y, item.colour);
            svg.text(x, y + SPHERE, item);
            svg.sphere(x + columns * CELL, y, grey(item.colour));
        }
        y += SPHERE + text_height(items) + MARGIN;
    }
    Some(svg.finish(2 * MARGIN + 2 * columns * CELL, y))
}

fn grey(colour: Lab) -> Lab {
    Lab::new(colour.l, 0.0, 0.0)
}

fn text_height(items: &[Item]) -> usize {
    let lines = items.iter().map(|i| i.lines.len()).max().unwrap_or(0);
    (lines + 1) * LINE + 16
}

/// Splits text at spaces so each line fits in a cell. Longer words are cut.
fn wrap(text: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        let mut letters = word.chars().peekable();
        while letters.peek().is_some() {
            let part: String = letters.by_ref().take(LINE_CHARS).collect();
            match lines.last_mut() {
                Some(line) if line.chars().count() + 1 + part.chars().count() <= LINE_CHARS => {
                    line.push(' ');
                    line.push_str(&part);
                }
                _ => lines.push(part),
            }
        }
    }
    lines
}

fn escape(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control())
        .fold(String::new(), |mut out, c| {
            match c {
                '<' => out.push_str("&lt;"),
                '>' => out.push_str("&gt;"),
                '&' => out.push_str("&amp;"),
                '"' => out.push_str("&quot;"),
                _ => out.push(c),
            }
            out
        })
}

#[derive(Default)]
struct Svg {
    body: String,
}

impl Svg {
    fn sphere(&mut self, x: usize, y: usize, colour: Lab) {
        let (cx, cy) = (x + CELL / 2, y + RADIUS);
        let fill = screen_hex(colour);
        for fill in [fill.as_str(), "url(#shade)", "url(#light)"] {
            writeln!(
                self.body,
                r#"<circle cx="{cx}" cy="{cy}" r="{RADIUS}" fill="{fill}"/>"#
            )
            .expect("writing to a string");
        }
    }

    fn text(&mut self, x: usize, y: usize, item: &Item) {
        let middle = x + CELL / 2;
        let mut line = |n: usize, size: usize, fill: &str, text: &str| {
            let y = y + n * LINE + 6;
            let text = escape(text);
            writeln!(
                self.body,
                r#"<text x="{middle}" y="{y}" font-size="{size}" fill="{fill}">{text}</text>"#
            )
            .expect("writing to a string");
        };
        line(0, 19, "#111111", &item.title);
        for (n, text) in item.lines.iter().enumerate() {
            line(n + 1, 16, "#444444", text);
        }
    }

    fn finish(self, width: usize, height: usize) -> String {
        // The background is a neutral grey, so it does not shift how colours look.
        format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" font-family="Noto Sans" text-anchor="middle">
<defs>
<radialGradient id="shade" cx="0.36" cy="0.32" r="0.78">
<stop offset="0.35" stop-color="#000" stop-opacity="0"/>
<stop offset="1" stop-color="#000" stop-opacity="0.62"/>
</radialGradient>
<radialGradient id="light" cx="0.33" cy="0.27" r="0.3">
<stop offset="0" stop-color="#fff" stop-opacity="0.55"/>
<stop offset="1" stop-color="#fff" stop-opacity="0"/>
</radialGradient>
</defs>
<rect width="100%" height="100%" fill="#D4D4D4"/>
{}</svg>
"##,
            self.body
        )
    }
}

static FONTS: LazyLock<usvg::FontdbResolver> = LazyLock::new(|| {
    let mut fonts = usvg::fontdb::Database::new();
    fonts.load_font_data(include_bytes!("../../../data/fonts/NotoSans-Regular.ttf").to_vec());
    usvg::FontdbResolver::new(|| fonts)
});

#[derive(Debug, thiserror::Error)]
#[error("could not draw the image: {0}")]
pub struct RenderError(String);

/// Draws an SVG with the built-in font only, so it looks the same on every computer.
pub fn to_png(svg: &str) -> Result<Vec<u8>, RenderError> {
    let failed = |e: &dyn std::fmt::Display| RenderError(e.to_string());
    let resolvers = usvg::Resolvers {
        font: &*FONTS,
        ..Default::default()
    };
    let tree =
        usvg::Tree::from_str(svg, &usvg::Options::default(), &resolvers).map_err(|e| failed(&e))?;
    let size = tree.size().to_int_size();
    let mut image = tiny_skia::Pixmap::new(size.width(), size.height())
        .ok_or_else(|| RenderError("it is too large".into()))?;
    resvg::render(&tree, tiny_skia::Transform::identity(), &mut image.as_mut());
    image.encode_png().map_err(|e| failed(&e))
}
