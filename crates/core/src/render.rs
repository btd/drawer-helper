//! Comparison images: every colour on the same shaded sphere, in colour and in greyscale.

use std::{fmt::Write as _, sync::LazyLock};

use image::{RgbImage, codecs::jpeg::JpegEncoder, imageops};
use palette::{LinSrgb, Mix as _, convert::FromColorUnclamped as _};
use resvg::{tiny_skia, usvg};

use crate::{
    advice::{Advice, Ingredient, Recipe, TargetResult, Wanted},
    colour::{Colour, Lab, fits_screen, linear_rgb, screen_hex, screen_rgb},
    measure::{Measurement, Outcome, Tile},
    mix::{Compared, Mix},
    model::{Side, View},
    outline::drawn_lines,
    photo::{Area, Picture},
    plan::{AreaPlan, PaintPlan, PlanPicture, PlanStep, Size, Source, Surface, Tones},
    point::PointPicture,
    reference::{Outline, each_pixel},
    stl::Model,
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

fn wanted_item(name: &str, colour: Lab) -> Item {
    let mut lines = wrap(name);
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
    let mut lines = ingredient_lines(&recipe.ingredients);
    lines.push(format!("delta E {:.1}", recipe.delta_e));
    Item {
        title,
        lines,
        colour: recipe.predicted,
    }
}

fn ingredient_lines(ingredients: &[Ingredient]) -> Vec<String> {
    let mut lines = Vec::new();
    for i in ingredients {
        let unit = if i.drops == 1 { "drop" } else { "drops" };
        lines.extend(wrap(&format!(
            "{} {unit} {} {}",
            i.drops, i.paint.code, i.paint.name
        )));
        if !i.paint.owned {
            lines.push("(not owned)".into());
        }
    }
    lines
}

fn items(result: &TargetResult, with_alternatives: bool) -> Vec<Item> {
    let Some(colour) = result.target.lab() else {
        return Vec::new();
    };
    let mut items = vec![wanted_item(&result.target.name, colour)];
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

/// A mix beside the wanted colour, and below it the same mix with one more drop of each paint.
pub fn mix_svg(mix: &Mix, wanted: Option<&str>) -> String {
    let compared = |compared: &Option<Compared>| {
        let compared = compared.as_ref();
        compared.map(|c| format!("delta E {:.1}", c.delta_e))
    };
    let mut first = Vec::new();
    if let Some(colour) = mix.wanted {
        first.push(wanted_item(wanted.unwrap_or_default(), colour));
    }
    let mut lines = ingredient_lines(&mix.ingredients);
    lines.extend(compared(&mix.compared));
    first.push(Item {
        title: "Your mix".into(),
        lines,
        colour: mix.predicted,
    });
    let more = mix.one_more.iter().map(|more| {
        let mut lines = wrap(&format!("{} {}", more.paint.code, more.paint.name));
        lines.extend(compared(&more.compared));
        Item {
            title: "1 more drop".into(),
            lines,
            colour: more.predicted,
        }
    });
    let rows = [first, more.collect()];
    let mut svg = Svg::default();
    let mut y = MARGIN;
    for items in rows.iter().filter(|r| !r.is_empty()) {
        for (column, item) in items.iter().enumerate() {
            let x = MARGIN + column * CELL;
            svg.sphere(x, y, item.colour);
            svg.text(x, y + SPHERE, item);
        }
        y += SPHERE + text_height(items) + MARGIN;
    }
    let columns = rows.iter().map(Vec::len).max().unwrap_or_default();
    svg.finish(2 * MARGIN + columns * CELL, y)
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
    wrap_at(text, LINE_CHARS)
}

fn wrap_at(text: &str, most: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        let mut letters = word.chars().peekable();
        while letters.peek().is_some() {
            let part: String = letters.by_ref().take(most).collect();
            match lines.last_mut() {
                Some(line) if line.chars().count() + 1 + part.chars().count() <= most => {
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
        self.lines(x, y, &item.title, &item.lines);
    }

    fn lines(&mut self, x: usize, y: usize, title: &str, lines: &[String]) {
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
        line(0, 19, "#111111", title);
        for (n, text) in lines.iter().enumerate() {
            line(n + 1, 16, "#444444", text);
        }
    }

    /// A name on a dark strip, with a box of a colour before it.
    fn name(&mut self, [left, top, own]: [f64; 3], name: &str, text: &str, boxed: Option<Lab>) {
        let before = if boxed.is_some() { NAME } else { 0.0 };
        let (middle, base) = (left + (own + before) / 2.0, top + 19.0);
        let name = escape(name);
        writeln!(
            self.body,
            r##"<rect class="name" x="{left:.1}" y="{top:.1}" width="{own}" height="{NAME}" fill="#000" fill-opacity="0.75"/>
<text x="{middle:.1}" y="{base:.1}" font-size="19" fill="{text}">{name}</text>"##
        )
        .expect("writing to a string");
        if let Some(colour) = boxed {
            let (x, y, side) = (left + 4.0, top + 4.0, NAME - 8.0);
            let hex = screen_hex(colour);
            writeln!(
                self.body,
                r##"<rect x="{x:.1}" y="{y:.1}" width="{side}" height="{side}" fill="{hex}" stroke="#FFF"/>"##
            )
            .expect("writing to a string");
        }
    }

    /// Shadow, base and highlight side by side. The base takes the most room.
    fn band(&mut self, [left, top, width, height]: [u32; 4], tones: Option<&Tones>) {
        let parts = tones.map_or(vec![], |t| {
            let parts = [(t.shadow, 1), (Some(t.base), 2), (t.highlight, 1)];
            parts
                .into_iter()
                .filter_map(|(c, n)| Some((c?, n)))
                .collect()
        });
        let all: u32 = parts.iter().map(|(_, n)| n).sum();
        let mut before = 0;
        for (colour, share) in parts {
            let (from, to) = (width * before / all, width * (before + share) / all);
            let (x, own, hex) = (left + from, to - from, screen_hex(colour));
            writeln!(
                self.body,
                r#"<rect class="tone" x="{x}" y="{top}" width="{own}" height="{height}" fill="{hex}"/>"#
            )
            .expect("writing to a string");
            before += share;
        }
        writeln!(
            self.body,
            r##"<rect x="{left}" y="{top}" width="{width}" height="{height}" fill="none" stroke="#444"/>"##
        )
        .expect("writing to a string");
        if tones.is_none() {
            let (middle, base) = (left + width / 2, top + height / 2 + 6);
            self.caption(middle as usize, base as usize, "colour not known");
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

/// Longest side of a picture that is only shown.
const VIEW_SIDE: u32 = 1600;

/// A picture with its areas painted, not larger than needed to look at it. JPEG.
pub fn painted_view(
    picture: &Picture,
    coats: &[(Tones, &[Outline])],
) -> Result<Vec<u8>, RenderError> {
    to_jpeg(&painted(&picture.reduced(VIEW_SIDE), coats))
}

/// How many pictures of an overview are side by side.
pub fn overview_columns(pictures: usize) -> usize {
    match pictures {
        0 | 1 => 1,
        2 | 4 => 2,
        _ => 3,
    }
}

/// Longest side of a picture in an overview with this many.
pub fn overview_side(pictures: usize) -> u32 {
    let columns = overview_columns(pictures) as u32;
    ((VIEW_SIDE - (columns - 1) * GAP) / columns).min(1000)
}

/// All areas of a project together: its painted pictures with their names, no larger than
/// `overview_side`, and below them the shadow, base and highlight of each area. JPEG.
pub fn overview(
    pictures: &[(String, RgbImage)],
    areas: &[(String, Option<Tones>)],
) -> Result<Vec<u8>, RenderError> {
    const COLUMNS: u32 = 4;
    const BAND: u32 = 90;
    const SPACE: u32 = 20;
    let columns = overview_columns(pictures.len());
    let cell = (VIEW_SIDE - (columns as u32 - 1) * GAP) / columns as u32;
    let mut svg = Svg::default();
    let mut places = Vec::new();
    let mut y = 0;
    for row in pictures.chunks(columns) {
        let height = row.iter().map(|(_, p)| p.height()).max().unwrap_or(0);
        for (column, (label, picture)) in row.iter().enumerate() {
            let left = column as u32 * (cell + GAP) + cell.saturating_sub(picture.width()) / 2;
            let top = y + (height - picture.height()) / 2;
            places.push((picture, left, top));
            let own = (14 + 11 * label.chars().count()) as f64;
            let own = own.min(f64::from(picture.width()));
            svg.name([f64::from(left), f64::from(top), own], label, "#FFF", None);
        }
        y += height + GAP;
    }
    y += SPACE;
    let width = (VIEW_SIDE - (COLUMNS + 1) * SPACE) / COLUMNS;
    for row in areas.chunks(COLUMNS as usize) {
        let mut lines = 0;
        for (column, (name, tones)) in row.iter().enumerate() {
            let left = SPACE + column as u32 * (width + SPACE);
            svg.band([left, y, width, BAND], tones.as_ref());
            let name = wrap_at(name, width as usize / 11);
            for (n, line) in name.iter().enumerate() {
                let below = (y + BAND) as usize + n * LINE + LINE;
                svg.start(left as usize, below, 19, "#111111", line);
            }
            lines = lines.max(name.len());
        }
        y += BAND + (lines * LINE) as u32 + SPACE;
    }
    let mut all = RgbImage::from_pixel(VIEW_SIDE, y, image::Rgb([212; 3]));
    for (picture, left, top) in places {
        imageops::replace(&mut all, picture, i64::from(left), i64::from(top));
    }
    let svg = svg.finish_on(VIEW_SIDE as usize, y as usize, "");
    to_jpeg(&draw_over(&all, &svg)?)
}

/// A picture as it is, upright and not larger than needed to look at it. JPEG.
pub fn view_picture(picture: &Picture) -> Result<Vec<u8>, RenderError> {
    let (width, height) = picture.image.dimensions();
    if width.max(height) <= VIEW_SIDE {
        return to_jpeg(&picture.image);
    }
    let scale = f64::from(VIEW_SIDE) / f64::from(width.max(height));
    let scaled = |side: u32| ((f64::from(side) * scale).round() as u32).max(1);
    let filter = imageops::FilterType::Triangle;
    to_jpeg(&imageops::resize(
        &picture.image,
        scaled(width),
        scaled(height),
        filter,
    ))
}

// Views of a model

/// The view of a model as it will be saved, not larger than needed to look at it. JPEG.
pub fn model_view(model: &Model, view: &View) -> Result<Vec<u8>, RenderError> {
    to_jpeg(&model.draw(view, VIEW_SIDE))
}

/// The model from all four sides, each with its name. JPEG.
pub fn model_sides(model: &Model, view: &View) -> Result<Vec<u8>, RenderError> {
    const SIDE: u32 = (VIEW_SIDE - GAP) / 2;
    let views = Side::AROUND.map(|side| {
        let turned = View {
            turn: side.turn(),
            ..view.clone()
        };
        model.draw(&turned, SIDE)
    });
    let height = |row: usize| views[2 * row].height().max(views[2 * row + 1].height());
    let (first, second) = (height(0), height(1));
    let size = (2 * SIDE + GAP, first + GAP + second);
    let mut all = RgbImage::from_pixel(size.0, size.1, image::Rgb([212; 3]));
    let mut svg = Svg::default();
    for (index, (side, view)) in Side::AROUND.into_iter().zip(&views).enumerate() {
        let left = (index as u32 % 2) * (SIDE + GAP);
        let (top, height) = if index < 2 {
            (0, first)
        } else {
            (first + GAP, second)
        };
        let ground = RgbImage::from_pixel(SIDE, height, *view.get_pixel(0, 0));
        imageops::replace(&mut all, &ground, i64::from(left), i64::from(top));
        let x = left + (SIDE - view.width()) / 2;
        let y = top + (height - view.height()) / 2;
        imageops::replace(&mut all, view, i64::from(x), i64::from(y));
        let width = (14 + 11 * side.name().len()) as f64;
        svg.name(
            [f64::from(left), f64::from(top), width],
            side.name(),
            "#FFF",
            None,
        );
    }
    to_jpeg(&draw_over(
        &all,
        &svg.finish_on(size.0 as usize, size.1 as usize, ""),
    )?)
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

/// Space around the shown areas. Wide enough for codes written beside tiles.
const AROUND: f64 = 0.05;

impl Frame {
    /// `boxes` are the areas to show. The whole picture is shown if there are none.
    fn new(picture: &Picture, boxes: impl Iterator<Item = [f64; 4]>) -> Self {
        let around = boxes.fold([1.0_f64, 1.0, 0.0, 0.0], |all, area| {
            let [left, top, right, bottom] = area;
            [
                all[0].min(left - AROUND),
                all[1].min(top - AROUND),
                all[2].max(right + AROUND),
                all[3].max(bottom + AROUND),
            ]
        });
        let shown = if around[0] < around[2] {
            around
        } else {
            [0.0, 0.0, 1.0, 1.0]
        };
        let [left, top, right, bottom] = picture.pixels(&Area(shown));
        Self {
            left,
            top,
            width: right - left,
            height: bottom - top,
            scale: 1.0,
        }
    }

    fn of_measurement(measurement: &Measurement) -> Self {
        let areas = areas(measurement).filter(|a| a.check().is_ok());
        Self::new(&measurement.picture, areas.map(|a| a.0)).scaled(PICTURE_WIDTH, 1.0)
    }

    fn scaled(mut self, width: u32, largest: f64) -> Self {
        self.scale = (f64::from(width) / f64::from(self.width)).min(largest);
        self
    }

    fn cut(&self, picture: &Picture) -> RgbImage {
        let (width, height) = self.size();
        let shown =
            imageops::crop_imm(&picture.image, self.left, self.top, self.width, self.height);
        imageops::resize(&*shown, width, height, imageops::FilterType::Triangle)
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
    let frame = Frame::of_measurement(measurement);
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
    let frame = Frame::of_measurement(measurement);
    let shown = frame.cut(&measurement.picture);
    to_jpeg(&draw_over(&shown, &outlines_svg(measurement))?)
}

/// The same part of the photo as `check_picture`, in corrected colours. JPEG.
pub fn corrected_picture(measurement: &Measurement) -> Result<Vec<u8>, RenderError> {
    let frame = Frame::of_measurement(measurement);
    let picture = &measurement.picture;
    let mut shown = frame.cut(picture);
    let (width, height) = picture.image.dimensions();
    let share = |v: u32, size: u32| f64::from(v) / f64::from(size);
    let part = Area([
        share(frame.left, width),
        share(frame.top, height),
        share(frame.left + frame.width, width),
        share(frame.top + frame.height, height),
    ]);
    measurement.light.correct_picture(&mut shown, &part);
    to_jpeg(&shown)
}

fn draw_over(picture: &RgbImage, svg: &str) -> Result<RgbImage, RenderError> {
    let (width, height) = picture.dimensions();
    let size = tiny_skia::IntSize::from_wh(width, height)
        .ok_or_else(|| RenderError("it is empty".into()))?;
    let pixels = picture.pixels().flat_map(|p| [p[0], p[1], p[2], 255]);
    let too_large = || RenderError("it is too large".into());
    let mut canvas = tiny_skia::Pixmap::from_vec(pixels.collect(), size).ok_or_else(too_large)?;
    let nothing_moved = tiny_skia::Transform::identity();
    resvg::render(&tree(svg)?, nothing_moved, &mut canvas.as_mut());
    let pixels = canvas.data().as_chunks::<4>().0.iter();
    let rgb = pixels.flat_map(|p| [p[0], p[1], p[2]]).collect();
    RgbImage::from_raw(width, height, rgb).ok_or_else(too_large)
}

fn to_jpeg(picture: &RgbImage) -> Result<Vec<u8>, RenderError> {
    let mut jpeg = Vec::new();
    JpegEncoder::new_with_quality(&mut jpeg, 88)
        .encode_image(picture)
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

// Pictures of a plan

/// Space between a picture and its greyscale copy.
const GAP: u32 = 10;
/// Small pictures are enlarged up to this, so that names fit.
const ENLARGE: f64 = 4.0;
const OUTLINE_COLOURS: [&str; 10] = [
    "#FFFFFF", "#FFD54A", "#7FE0FF", "#FF9EC7", "#A8F07A", "#FFB26B", "#C9A6FF", "#FF7070",
    "#4FE0B0", "#7FA8FF",
];

/// A picture that is higher than wide has its greyscale copy beside it, others below.
fn area_frame(shown: &PlanPicture) -> (Frame, bool) {
    let corners = shown.outlined.iter().flat_map(|a| &a.outlines);
    let boxes = corners.map(|outline| {
        outline
            .iter()
            .fold([1.0_f64, 1.0, 0.0, 0.0], |all, corner| {
                let (x, y) = (corner[0], corner[1]);
                [all[0].min(x), all[1].min(y), all[2].max(x), all[3].max(y)]
            })
    });
    let frame = Frame::new(&shown.picture, boxes);
    let beside = frame.height >= frame.width;
    let width = if beside {
        (PICTURE_WIDTH - GAP) / 2
    } else {
        PICTURE_WIDTH
    };
    (frame.scaled(width, ENLARGE), beside)
}

/// Outlines and names of the areas in a picture, to be drawn over it.
pub fn area_outlines_svg(shown: &PlanPicture) -> String {
    let (frame, _) = area_frame(shown);
    let (width, height) = frame.size();
    let (across, down) = shown.picture.image.dimensions();
    let place = |corner: &[f64]| {
        [
            (corner[0] * f64::from(across) - f64::from(frame.left)) * frame.scale,
            (corner[1] * f64::from(down) - f64::from(frame.top)) * frame.scale,
        ]
    };
    let mut svg = Svg::default();
    let mut names = Vec::new();
    let mut lines = String::new();
    for (area, colour) in shown.outlined.iter().zip(OUTLINE_COLOURS.iter().cycle()) {
        let shapes: Vec<Vec<[f64; 2]>> = area
            .outlines
            .iter()
            .map(|o| o.iter().map(|c| place(c)).collect())
            .collect();
        let mut path = String::new();
        for line in area.outlines.iter().flat_map(drawn_lines) {
            let (end, corners) = line.split_last().expect("a line has two corners");
            let is_closed = *end == line[0];
            let corners = if is_closed { corners } else { &line[..] };
            for (n, corner) in corners.iter().enumerate() {
                let [x, y] = place(corner);
                let command = if n == 0 { 'M' } else { 'L' };
                write!(path, "{command}{x:.1} {y:.1} ").expect("writing to a string");
            }
            if is_closed {
                path.push_str("Z ");
            }
        }
        let (class, dash, name) = if area.planned {
            ("area", "", area.name.clone())
        } else {
            let dash = r#" stroke-dasharray="9 6""#;
            ("not-planned", dash, format!("{} (not planned)", area.name))
        };
        // Dark edges are drawn below all coloured lines, so that no area hides another's line.
        writeln!(
            svg.body,
            r##"<path d="{path}" fill="none" stroke="#000" stroke-width="5"/>"##
        )
        .expect("writing to a string");
        writeln!(
            lines,
            r#"<path class="{class}" d="{path}" fill="none" stroke="{colour}" stroke-width="2.5"{dash}/>"#
        )
        .expect("writing to a string");
        names.push((name, *colour, widest_place(&shapes)));
    }
    svg.body.push_str(&lines);

    let mut places = Places::new((width, height));
    for (name, colour, place) in names {
        svg.name(places.near(&name, place, 0.0), &name, colour, None);
    }
    svg.finish_on(width as usize, height as usize, "")
}

/// Height of a name on a picture.
const NAME: f64 = 25.0;

/// Finds room for names on a picture, so that they do not cover each other.
struct Places {
    size: [f64; 2],
    taken: Vec<[f64; 4]>,
}

impl Places {
    fn new((width, height): (u32, u32)) -> Self {
        Self {
            size: [f64::from(width), f64::from(height)],
            taken: Vec::new(),
        }
    }

    /// Left, top and width of the free place that is nearest above or below. `more` is width for
    /// what stands beside the name.
    fn near(&mut self, name: &str, [x, y]: [f64; 2], more: f64) -> [f64; 3] {
        let own = (14 + 11 * name.chars().count()) as f64 + more;
        let left = (x - own / 2.0).min(self.size[0] - own).max(0.0);
        let lowest = self.size[1] - NAME;
        let is_free = |top: f64| {
            let free = |t: &[f64; 4]| {
                left + own <= t[0] || left >= t[2] || top + NAME <= t[1] || top >= t[3]
            };
            (0.0..=lowest).contains(&top) && self.taken.iter().all(free)
        };
        let first = (y - NAME / 2.0).clamp(0.0, lowest.max(0.0));
        let top = (0..40)
            .flat_map(|n| [f64::from(n), -f64::from(n)])
            .map(|n| first + n * NAME / 2.0)
            .find(|top| is_free(*top))
            .unwrap_or(first);
        self.taken.push([left, top, left + own, top + NAME]);
        [left, top, own]
    }
}

/// The picture with every point marked and named. The box beside a name has the colour there.
pub fn points_svg(shown: &PointPicture) -> String {
    let frame = point_frame(&shown.picture);
    let (width, height) = frame.size();
    let (across, down) = shown.picture.image.dimensions();
    let mut svg = Svg::default();
    let mut places = Places::new((width, height));
    let mut names = Vec::new();
    for point in &shown.points {
        let [left, top, right, bottom] = shown.picture.area_around(point.at).0;
        let [x, y] = [
            (left + right) / 2.0 * f64::from(across) * frame.scale,
            (top + bottom) / 2.0 * f64::from(down) * frame.scale,
        ];
        let radius = (right - left) * f64::from(across) * frame.scale / 2.0;
        // A dark and a light ring can be seen on any colour.
        for (colour, stroke) in [("#000", 6), ("#FFF", 2)] {
            writeln!(
                svg.body,
                r#"<circle cx="{x:.1}" cy="{y:.1}" r="{radius:.1}" fill="none" stroke="{colour}" stroke-width="{stroke}"/>"#
            )
            .expect("writing to a string");
        }
        places
            .taken
            .push([x - radius, y - radius, x + radius, y + radius]);
        names.push((point, [x, y]));
    }
    for (point, place) in names {
        let at = places.near(&point.name, place, NAME);
        svg.name(at, &point.name, "#FFF", Some(point.colour));
    }
    svg.finish_on(width as usize, height as usize, "")
}

/// The whole picture, so that the place can be recognised.
fn point_frame(picture: &Picture) -> Frame {
    let mut frame = Frame::new(picture, std::iter::empty());
    let longest = f64::from(frame.width.max(frame.height));
    frame.scale = (f64::from(PICTURE_WIDTH) / longest).min(ENLARGE);
    frame
}

/// The picture with every point marked. JPEG.
pub fn point_picture(shown: &PointPicture) -> Result<Vec<u8>, RenderError> {
    let picture = point_frame(&shown.picture).cut(&shown.picture);
    to_jpeg(&draw_over(&picture, &points_svg(shown))?)
}

/// The middle of the widest part of the shapes, where a name fits best.
fn widest_place(shapes: &[Vec<[f64; 2]>]) -> [f64; 2] {
    const LINES: usize = 12;
    let mut widest = (0.0, [0.0, 0.0]);
    for shape in shapes {
        let ys = || shape.iter().map(|c| c[1]);
        let (top, bottom) = (
            ys().fold(f64::INFINITY, f64::min),
            ys().fold(f64::NEG_INFINITY, f64::max),
        );
        for line in 1..LINES {
            let y = top + (bottom - top) * line as f64 / LINES as f64;
            let mut crossings: Vec<f64> = shape
                .iter()
                .zip(shape.iter().cycle().skip(1))
                .filter(|(a, b)| (a[1] <= y) != (b[1] <= y))
                .map(|(a, b)| a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]))
                .collect();
            crossings.sort_by(f64::total_cmp);
            // Slightly wider parts at the edge are no better than the middle.
            let central = 1.0 - (line as f64 / LINES as f64 - 0.5).abs() * 0.5;
            for [from, to] in crossings.as_chunks::<2>().0 {
                let width = (to - from) * central;
                if width > widest.0 {
                    widest = (width, [(from + to) / 2.0, y]);
                }
            }
        }
    }
    widest.1
}

/// The picture with every area outlined, and a greyscale copy. JPEG.
pub fn area_picture(measured: &PlanPicture) -> Result<Vec<u8>, RenderError> {
    let (frame, beside) = area_frame(measured);
    let shown = frame.cut(&measured.picture);
    let (width, height) = shown.dimensions();
    let mut copy = shown.clone();
    for pixel in copy.pixels_mut() {
        pixel.0 = same_lightness(pixel.0);
    }
    let (x, y) = if beside {
        (width + GAP, 0)
    } else {
        (0, height + GAP)
    };
    let mut both = RgbImage::from_pixel(width + x, height + y, image::Rgb([212; 3]));
    let outlined = draw_over(&shown, &area_outlines_svg(measured))?;
    imageops::replace(&mut both, &outlined, 0, 0);
    imageops::replace(&mut both, &copy, i64::from(x), i64::from(y));
    to_jpeg(&both)
}

/// The grey with the lightness of a colour.
fn same_lightness(rgb: [u8; 3]) -> [u8; 3] {
    let [r, g, b] = rgb.map(|v| LINEAR[usize::from(v)]);
    // How bright each channel looks, as defined for sRGB.
    grey_of(0.2126 * r + 0.7152 * g + 0.0722 * b)
}

static LINEAR: LazyLock<[f64; 256]> =
    LazyLock::new(|| std::array::from_fn(|v| linear_rgb(Colour::Rgb([v as u8; 3]).lab())[0]));

/// The nearest grey that is this bright.
fn grey_of(luminance: f64) -> [u8; 3] {
    let lighter = LINEAR.partition_point(|v| *v < luminance).min(255);
    let darker = lighter.saturating_sub(1);
    let nearest = if luminance - LINEAR[darker] < LINEAR[lighter] - luminance {
        darker
    } else {
        lighter
    };
    [nearest as u8; 3]
}

/// A picture in grey, with the lightness of its colours. Areas with a planned colour have the
/// lightness of that one. Where they overlap, the later one lies on top.
pub fn grey_copy(picture: &RgbImage, planned: &[(Lab, &[Outline])]) -> RgbImage {
    let mut copy = picture.clone();
    for pixel in copy.pixels_mut() {
        pixel.0 = same_lightness(pixel.0);
    }
    let size = copy.dimensions();
    for (colour, outlines) in planned {
        let own = grey_of(linear_rgb(grey(*colour))[0]);
        each_pixel(outlines, size, |pixel| {
            let pixel = pixel as u32;
            copy.put_pixel(pixel % size.0, pixel / size.0, image::Rgb(own));
        });
    }
    copy
}

/// A picture in grey, like a primed miniature, whose areas are painted: the grey shines through the
/// paint and gives it light and shadow. Where areas overlap, the later one lies on top.
pub fn painted(picture: &RgbImage, coats: &[(Tones, &[Outline])]) -> RgbImage {
    let primed = grey_copy(picture, &[]);
    let mut copy = primed.clone();
    let size = copy.dimensions();
    let level = |at: u32| usize::from(primed[(at % size.0, at / size.0)].0[0]);
    for (tones, outlines) in coats {
        let mut levels = [0_usize; 256];
        each_pixel(outlines, size, |at| levels[level(at as u32)] += 1);
        let shades = shades(tones, &levels);
        each_pixel(outlines, size, |at| {
            let at = at as u32;
            copy.put_pixel(at % size.0, at / size.0, image::Rgb(shades[level(at)]));
        });
    }
    copy
}

/// The darkest and the lightest part of an area, as shares of its pixels.
const DARKEST: f64 = 0.05;
const LIGHTEST: f64 = 0.95;
/// An area whose lightness differs less than this from its middle is flat, and stays so.
const LEAST_DEPTH: f64 = 18.0;
/// Anything further from the middle is as dark or light as it gets, so that a few black lines do not
/// flatten the rest.
const MOST_DEPTH: f64 = 28.0;
/// The highlight has to be this much lighter than the base to show a shape. A light colour such as
/// white cannot get lighter, so its shape shows only in the shadow.
const LEAST_LIGHT: f64 = 12.0;
/// The most light that the grey gives a colour whose highlight is not planned.
const MOST_LIGHT: f64 = 1.7;

/// The colour for each grey level of an area with this many pixels of each level.
fn shades(tones: &Tones, levels: &[usize; 256]) -> [[u8; 3]; 256] {
    let all: usize = levels.iter().sum();
    let at = |share: f64| {
        let mut left = share * all as f64;
        let found = levels.iter().position(|n| {
            left -= *n as f64;
            left <= 0.0
        });
        LIGHTNESS[found.unwrap_or(255)]
    };
    let lit = |colour: Lab, by: f64| {
        let [r, g, b] = linear_rgb(colour).map(|v| v * by);
        Lab::from_color_unclamped(LinSrgb::new(r, g, b))
    };
    let brightness = |lightness: f64| linear_rgb(Lab::new(lightness, 0.0, 0.0))[0];
    let highlight = tones
        .highlight
        .unwrap_or_else(|| lit(tones.base, MOST_LIGHT));
    let brightest = highlight.l.min(100.0) - tones.base.l;
    let lack = (1.0 - brightest / LEAST_LIGHT).clamp(0.0, 1.0);
    let middle = at(0.5) + lack * (at(LIGHTEST) - at(0.5));
    let dark = (middle - at(DARKEST)).clamp(LEAST_DEPTH, MOST_DEPTH);
    let light = (at(LIGHTEST) - middle).clamp(LEAST_DEPTH, MOST_DEPTH);
    std::array::from_fn(|level| {
        let from_middle = LIGHTNESS[level] - middle;
        let by = LINEAR[level] / brightness(middle).max(LINEAR[1]);
        let through = lit(tones.base, by.min(MOST_LIGHT));
        let planned = |end: Lab, depth: f64| {
            let share = (from_middle.abs() / depth).min(1.0);
            tones.base.mix(end, share)
        };
        screen_rgb(if from_middle < 0.0 {
            match tones.shadow {
                // The planned shadow of a light colour alone hardly shows a shape.
                Some(shadow) => {
                    let planned = planned(shadow, dark);
                    planned.mix(through, if through.l < planned.l { lack } else { 0.0 })
                }
                None => through,
            }
        } else {
            tones.highlight.map_or(through, |end| planned(end, light))
        })
    })
}

/// The lightness of each grey level.
static LIGHTNESS: LazyLock<[f64; 256]> =
    LazyLock::new(|| std::array::from_fn(|v| Colour::Rgb([v as u8; 3]).lab().l));

/// Turns a colour into the one that is drawn.
type Shade = fn(Lab) -> Lab;

const SMALLEST_RADIUS: f64 = 36.0;
const SMALL_BALL: usize = 24;
const BAR: usize = 48;
/// Least number of columns, so that names and notes have room.
const PLAN_COLUMNS: usize = 2;

/// The planned colours of each area, in colour on the left and in greyscale on the right: a bar
/// with the true proportions, then a sphere for each step.
pub fn plan_svg(plan: &PaintPlan) -> String {
    let columns = plan.areas.iter().map(|a| a.steps.len()).max();
    let half = columns.unwrap_or(0).max(PLAN_COLUMNS) * CELL;
    let mut svg = Svg::default();
    let halves: [(usize, Shade); 2] = [(MARGIN, |c| c), (2 * MARGIN + half, grey)];
    for (left, shade) in halves {
        svg.bar(&plan.areas, left, half, shade);
    }
    let mut y = MARGIN + BAR + LINE;
    for text in [
        "The bar shows the base colours in their share of the miniature.",
        "Small spheres: the colour in the picture, given or worked out.",
    ] {
        svg.start(MARGIN, y, 14, "#444444", text);
        y += LINE;
    }
    y += LINE / 2;

    let largest = plan.areas.iter().map(|a| a.share).fold(0.0, f64::max);
    for area in &plan.areas {
        let radius = RADIUS as f64 * (area.share / largest).sqrt();
        let radius = radius.max(SMALLEST_RADIUS).round() as usize;
        let mut heading = Vec::new();
        for (left, _) in halves {
            heading = wrap_at(&area_heading(area), half / 11);
            for (n, line) in heading.iter().enumerate() {
                svg.start(left, y + n * LINE + 12, 19, "#111111", line);
            }
        }
        y += heading.len() * LINE + 8;
        let ball_height = 2 * radius.max(SMALL_BALL) + 24;
        let mut lines = 0;
        for (column, step) in area.steps.iter().enumerate() {
            let x = column * CELL;
            for (left, shade) in halves {
                let (cx, cy) = (left + x + CELL / 2, y + radius.max(SMALL_BALL));
                match step.planned_colour {
                    Some(colour) => svg.ball(cx, cy, radius, shade(colour)),
                    None => svg.unknown_ball(cx, cy, radius),
                }
                if let Some(original) = step.original_colour {
                    let beside = cx + (radius * 3 / 4 + SMALL_BALL + 6).min(CELL / 2 - SMALL_BALL);
                    svg.ball(beside, y + SMALL_BALL, SMALL_BALL, shade(original));
                }
                if step.done {
                    svg.tick(left + x + CELL / 2 - radius, y + 14);
                }
            }
            let (title, text) = step_text(step);
            svg.lines(MARGIN + x, y + ball_height, &title, &text);
            lines = lines.max(text.len());
        }
        y += ball_height + (lines + 1) * LINE + MARGIN;
    }
    svg.finish(3 * MARGIN + 2 * half, y)
}

fn area_heading(area: &AreaPlan) -> String {
    let mut notes = vec![format!("{:.0}%", area.share * 100.0)];
    if area.size == Size::Small {
        notes.push("small".into());
    }
    match area.surface {
        Some(Surface::Textured) => notes.push("textured".into()),
        Some(Surface::Flat) => notes.push("flat".into()),
        None => {}
    }
    format!("{} ({})", area.name, notes.join(", "))
}

fn step_text(step: &PlanStep) -> (String, Vec<String>) {
    let mut title = step.step.name().to_owned();
    title[..1].make_ascii_uppercase();
    if step.optional {
        title += " (optional)";
    }
    if step.done {
        title += " (done)";
    }
    let mut lines = Vec::new();
    if let Wanted::Paint(paint) = &step.result.target.wanted
        && !paint.mixable
    {
        lines.extend(wrap(&paint.label()));
        lines.push(
            if paint.owned {
                "used as it is"
            } else {
                "not owned"
            }
            .into(),
        );
        if step.planned_colour.is_none() {
            lines.push("colour not known".into());
        }
        return (title, lines);
    }
    lines.push(
        match (step.source, step.less_vivid) {
            (Source::Given, _) => "given",
            (Source::Measured, false) => "in the picture",
            (Source::Measured, true) => "less vivid than the picture",
            (Source::WorkedOut, false) => "worked out",
            (Source::WorkedOut, true) => "worked out, less vivid",
        }
        .into(),
    );
    if let Some(recipe) = &step.result.recommended {
        lines.extend(ingredient_lines(&recipe.ingredients));
        lines.push(format!("delta E {:.1}", recipe.delta_e));
    }
    if let Some(suggested) = &step.result.suggested
        && step.result.advice == Advice::Buy
    {
        lines.extend(wrap(&format!("to buy: {}", suggested.paint.label())));
    }
    (title, lines)
}

impl Svg {
    fn start(&mut self, x: usize, y: usize, size: usize, fill: &str, text: &str) {
        let text = escape(text);
        writeln!(
            self.body,
            r#"<text x="{x}" y="{y}" font-size="{size}" text-anchor="start" fill="{fill}">{text}</text>"#
        )
        .expect("writing to a string");
    }

    /// Drawn, because the font has no tick. `x` and `y` are its middle.
    fn tick(&mut self, x: usize, y: usize) {
        writeln!(
            self.body,
            r##"<g class="done"><circle cx="{x}" cy="{y}" r="14" fill="#FFFFFF" stroke="#1B5E20" stroke-width="2"/>
<path d="M{} {} l5 5 l9 -11" fill="none" stroke="#1B5E20" stroke-width="3.5"/></g>"##,
            x - 7,
            y + 1
        )
        .expect("writing to a string");
    }

    fn unknown_ball(&mut self, cx: usize, cy: usize, radius: usize) {
        let base = cy + 9;
        writeln!(
            self.body,
            r##"<circle class="unknown" cx="{cx}" cy="{cy}" r="{radius}" fill="none" stroke="#444444" stroke-width="2" stroke-dasharray="6 5"/>
<text x="{cx}" y="{base}" font-size="26" fill="#444444">?</text>"##
        )
        .expect("writing to a string");
    }

    fn bar(&mut self, areas: &[AreaPlan], left: usize, width: usize, shade: Shade) {
        let all: f64 = areas.iter().map(|a| a.share).sum();
        let mut x = left as f64;
        for area in areas {
            let own = width as f64 * area.share / all;
            let colour = area.base_colour().map(shade);
            let fill = colour.map_or("none".into(), screen_hex);
            writeln!(
                self.body,
                r##"<rect class="bar" x="{x:.2}" y="{MARGIN}" width="{own:.2}" height="{BAR}" fill="{fill}" stroke="#444444"/>"##
            )
            .expect("writing to a string");
            if own > 9.0 * area.name.chars().count() as f64 {
                let ink = match colour {
                    Some(colour) if colour.l < 55.0 => "#FFFFFF",
                    _ => "#111111",
                };
                let (middle, base) = (x + own / 2.0, MARGIN + BAR / 2 + 5);
                let name = escape(&area.name);
                writeln!(
                    self.body,
                    r#"<text x="{middle:.1}" y="{base}" font-size="14" fill="{ink}">{name}</text>"#
                )
                .expect("writing to a string");
            }
            x += own;
        }
    }
}
