//! Comparison images: every colour on the same shaded sphere, in colour and in greyscale.

use std::{fmt::Write as _, sync::LazyLock};

use image::{codecs::jpeg::JpegEncoder, imageops};
use resvg::{tiny_skia, usvg};

use crate::{
    advice::{Recipe, TargetResult},
    colour::{Colour, Lab, fits_screen, screen_hex},
    measure::{Measurement, Outcome, Tile},
    photo::Area,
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
        self.ball(x + CELL / 2, y + RADIUS, RADIUS, colour);
    }

    fn ball(&mut self, cx: usize, cy: usize, radius: usize, colour: Lab) {
        let fill = screen_hex(colour);
        for fill in [fill.as_str(), "url(#shade)", "url(#light)"] {
            writeln!(
                self.body,
                r#"<circle cx="{cx}" cy="{cy}" r="{radius}" fill="{fill}"/>"#
            )
            .expect("writing to a string");
        }
    }

    fn caption(&mut self, middle: usize, y: usize, text: &str) {
        writeln!(
            self.body,
            r##"<text x="{middle}" y="{y}" font-size="14" fill="#444444">{text}</text>"##
        )
        .expect("writing to a string");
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
        self.finish_on(
            width,
            height,
            r##"<rect width="100%" height="100%" fill="#D4D4D4"/>"##,
        )
    }

    fn finish_on(self, width: usize, height: usize, background: &str) -> String {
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
{background}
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
    let tree = tree(svg)?;
    let size = tree.size().to_int_size();
    let mut image = tiny_skia::Pixmap::new(size.width(), size.height())
        .ok_or_else(|| RenderError("it is too large".into()))?;
    resvg::render(&tree, tiny_skia::Transform::identity(), &mut image.as_mut());
    image.encode_png().map_err(|e| RenderError(e.to_string()))
}

fn tree(svg: &str) -> Result<usvg::Tree, RenderError> {
    let resolvers = usvg::Resolvers {
        font: &*FONTS,
        ..Default::default()
    };
    usvg::Tree::from_str(svg, &usvg::Options::default(), &resolvers)
        .map_err(|e| RenderError(e.to_string()))
}

// Pictures of a measured photo

const PICTURE_WIDTH: u32 = 1200;

/// The part of the photo that is shown, in pixels of the photo, and the size it is drawn at.
struct Frame {
    left: u32,
    top: u32,
    width: u32,
    height: u32,
    scale: f64,
}

impl Frame {
    fn new(measurement: &Measurement) -> Self {
        // Wide enough to show codes written beside the tiles.
        const MARGIN: f64 = 0.05;
        let areas = areas(measurement).filter(|a| a.check().is_ok());
        let around = areas.fold([1.0_f64, 1.0, 0.0, 0.0], |all, area| {
            let [left, top, right, bottom] = area.0;
            [
                all[0].min(left - MARGIN),
                all[1].min(top - MARGIN),
                all[2].max(right + MARGIN),
                all[3].max(bottom + MARGIN),
            ]
        });
        let [left, top, right, bottom] = measurement.picture.pixels(&Area(around));
        let (width, height) = (right - left, bottom - top);
        Self {
            left,
            top,
            width,
            height,
            scale: (f64::from(PICTURE_WIDTH) / f64::from(width)).min(1.0),
        }
    }

    fn size(&self) -> (u32, u32) {
        let scaled = |v: u32| ((f64::from(v) * self.scale).round() as u32).max(1);
        (scaled(self.width), scaled(self.height))
    }
}

fn areas(measurement: &Measurement) -> impl Iterator<Item = &Area> {
    let references = measurement.references.iter().map(|r| &r.reference.area);
    references.chain(measurement.tiles.iter().map(|t| &t.area))
}

/// Outlines and names of all areas, to be drawn over the photo.
pub fn outlines_svg(measurement: &Measurement) -> String {
    let frame = Frame::new(measurement);
    let mut svg = Svg::default();
    let mut outline = |area: &Area, class: &str, colour: &str, name: &str| {
        if area.check().is_err() {
            return;
        }
        let [x0, y0, x1, y1] = measurement.picture.pixels(area);
        let place = |v: u32, start: u32| (f64::from(v) - f64::from(start)) * frame.scale;
        let (x, y) = (place(x0, frame.left), place(y0, frame.top));
        let (width, height) = (
            f64::from(x1 - x0) * frame.scale,
            f64::from(y1 - y0) * frame.scale,
        );
        let dash = if class == "measured" {
            ""
        } else {
            r#" stroke-dasharray="9 6""#
        };
        let name_width = 10 + 11 * name.chars().count();
        let (middle, base) = (x + name_width as f64 / 2.0, y + 19.0);
        let name = escape(name);
        writeln!(
            svg.body,
            r##"<g class="{class}">
<rect x="{x:.1}" y="{y:.1}" width="{width:.1}" height="{height:.1}" fill="none" stroke="#000" stroke-width="5"/>
<rect x="{x:.1}" y="{y:.1}" width="{width:.1}" height="{height:.1}" fill="none" stroke="{colour}" stroke-width="2.5"{dash}/>
<rect x="{x:.1}" y="{y:.1}" width="{name_width}" height="25" fill="#000" fill-opacity="0.75"/>
<text x="{middle:.1}" y="{base:.1}" font-size="19" fill="{colour}">{name}</text>
</g>"##
        )
        .expect("writing to a string");
    };
    for reference in &measurement.references {
        outline(
            &reference.reference.area,
            "reference",
            "#7FE0FF",
            "reference",
        );
    }
    for tile in &measurement.tiles {
        let code = tile.paint.as_ref().map(|p| p.code.as_str());
        let (class, colour, name) = match tile.outcome {
            Outcome::Measured => ("measured", "#FFFFFF", code.unwrap_or_default().to_owned()),
            Outcome::Unsure => ("unsure", "#FFD54A", format!("{}?", tile.number)),
            Outcome::NotMeasured => {
                let name = code.map_or(format!("{}?", tile.number), str::to_owned);
                ("not-measured", "#FF8A80", format!("{name} not measured"))
            }
        };
        outline(&tile.area, class, colour, &name);
    }
    let (width, height) = frame.size();
    svg.finish_on(width as usize, height as usize, "")
}

/// The photo, cropped to the tiles, with every area outlined. JPEG.
pub fn check_picture(measurement: &Measurement) -> Result<Vec<u8>, RenderError> {
    let frame = Frame::new(measurement);
    let (width, height) = frame.size();
    let shown = imageops::crop_imm(
        &measurement.picture.image,
        frame.left,
        frame.top,
        frame.width,
        frame.height,
    );
    let shown = imageops::resize(&*shown, width, height, imageops::FilterType::Triangle);

    let size = tiny_skia::IntSize::from_wh(width, height)
        .ok_or_else(|| RenderError("it is empty".into()))?;
    let pixels = shown.pixels().flat_map(|p| [p[0], p[1], p[2], 255]);
    let mut canvas = tiny_skia::Pixmap::from_vec(pixels.collect(), size)
        .ok_or_else(|| RenderError("it is too large".into()))?;
    resvg::render(
        &tree(&outlines_svg(measurement))?,
        tiny_skia::Transform::identity(),
        &mut canvas.as_mut(),
    );

    let rgb: Vec<u8> = canvas
        .data()
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| [p[0], p[1], p[2]])
        .collect();
    let mut jpeg = Vec::new();
    JpegEncoder::new_with_quality(&mut jpeg, 88)
        .encode(&rgb, width, height, image::ExtendedColorType::Rgb8)
        .map_err(|e| RenderError(e.to_string()))?;
    Ok(jpeg)
}

/// Measured and chart colour of every tile on the same shaded sphere. `None` when no tile has a
/// colour.
pub fn colour_sheet_svg(measurement: &Measurement) -> Option<String> {
    const COLUMNS: usize = 5;
    const BALL: usize = 52;
    const CAPTION: usize = 2 * BALL + 18;
    let tiles: Vec<_> = measurement
        .tiles
        .iter()
        .filter_map(|t| Some((t, sheet_item(t)?)))
        .collect();
    let mut svg = Svg::default();
    let mut y = MARGIN;
    for row in tiles.chunks(COLUMNS) {
        let mut lines = 0;
        for (column, (tile, item)) in row.iter().enumerate() {
            let x = MARGIN + column * CELL;
            let chart = tile
                .paint
                .as_ref()
                .and_then(|p| p.chart_colour.as_ref())
                .map(Colour::lab);
            let mut ball = |at: usize, colour: Lab, caption: &str| {
                svg.ball(x + at, y + BALL, BALL, colour);
                svg.caption(x + at, y + CAPTION, caption);
            };
            if let Some(chart) = chart {
                ball(CELL / 2 - BALL - 5, item.colour, "measured");
                ball(CELL / 2 + BALL + 5, chart, "chart");
            } else {
                ball(CELL / 2, item.colour, "measured");
            }
            svg.text(x, y + CAPTION + LINE, item);
            lines = lines.max(item.lines.len());
        }
        y += CAPTION + (lines + 2) * LINE + MARGIN;
    }
    let columns = tiles.len().min(COLUMNS);
    (columns > 0).then(|| svg.finish(2 * MARGIN + columns * CELL, y))
}

fn sheet_item(tile: &Tile) -> Option<Item> {
    let colour = tile.colour?;
    let mut lines = Vec::new();
    let title = match &tile.paint {
        Some(paint) => {
            lines.extend(wrap(&paint.name));
            paint.code.clone()
        }
        None => {
            lines.extend(wrap(tile.label.as_deref().unwrap_or_default()));
            format!("{}? unsure", tile.number)
        }
    };
    match (tile.chart_delta_e, &tile.paint) {
        (Some(delta_e), _) => lines.push(format!("delta E {delta_e:.1}")),
        (None, Some(_)) => lines.push("no chart colour".into()),
        (None, None) => {}
    }
    Some(Item {
        title,
        lines,
        colour,
    })
}
