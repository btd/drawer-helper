//! Where everything is on a page, and how it is drawn. Places are in millimetres from the top left
//! corner of an A4 page.

use std::{fmt::Write as _, ops::Range};

use image::GrayImage;
use qrcodegen::{QrCode, QrCodeEcc};
use resvg::tiny_skia;

use super::{
    SwatchSheet,
    code::{self, Printed},
};
use crate::{
    advice::Ingredient,
    catalogue::ResolvedPaint,
    render::{RenderError, escape, tree, wrap_at},
    swatches::{PaintId, Part},
};

pub(crate) const PAGE: [f64; 2] = [210.0, 297.0];
/// Pixels for 300 dots per inch.
const PIXELS: [u32; 2] = [2480, 3508];

const COLUMNS: usize = 6;
const ROWS: usize = 6;
pub(crate) const BOX: f64 = 24.0;
const FIRST_BOX: [f64; 2] = [13.8, 54.0];
const BOX_TO_BOX: [f64; 2] = [31.68, 39.0];
/// Of the grid, for the primer.
const CORNERS: [usize; 4] = [0, COLUMNS - 1, COLUMNS * (ROWS - 1), COLUMNS * ROWS - 1];
/// Paints and mixes on one page.
pub const MOST: usize = COLUMNS * ROWS - CORNERS.len();

/// Left, top and side of the code.
pub(crate) const CODE: [f64; 3] = [158.0, 12.0, 36.0];
/// Middles of the discs: top right, which is the one beside the code, top left, bottom right and
/// bottom left.
pub(crate) const DISCS: [[f64; 2]; 4] = [[202.0, 8.0], [8.0, 8.0], [202.0, 289.0], [8.0, 289.0]];
pub(crate) const DISC: f64 = 3.0;

const NOTE: [f64; 2] = [14.0, 16.0];
const NOTE_WIDTH: f64 = 136.0;
const NOTE_LINES: usize = 7;
/// Sizes of the note, the largest that fits is used.
const NOTE_SIZES: [f64; 4] = [4.4, 3.8, 3.2, 2.7];
const NAME: f64 = 3.1;
const ARTICLE: f64 = 2.7;
/// Width of a letter as a share of the size of the text, with some room.
const LETTER: f64 = 0.56;
/// For the text below a box.
const TEXT_WIDTH: f64 = BOX_TO_BOX[0] - 1.5;
const TEXT_HEIGHT: f64 = BOX_TO_BOX[1] - BOX - 1.8;
/// Letters in a line of a mix. Longer ones would be too small to read.
const MIX_LETTERS: usize = 27;
/// In the code of a page with mixes. Photos of 12 megapixels show a longer one not clearly enough.
const MOST_LETTERS: usize = 230;

fn middle(cell: usize) -> [f64; 2] {
    let at = [cell % COLUMNS, cell / COLUMNS];
    [0, 1].map(|i| FIRST_BOX[i] + at[i] as f64 * BOX_TO_BOX[i] + BOX / 2.0)
}

/// Middles of the places for the primer.
pub(crate) fn primer_boxes() -> [[f64; 2]; 4] {
    CORNERS.map(middle)
}

/// Middles of the boxes for paints and mixes, in their order.
pub(crate) fn content_boxes() -> impl Iterator<Item = [f64; 2]> {
    (0..COLUMNS * ROWS)
        .filter(|cell| !CORNERS.contains(cell))
        .map(middle)
}

/// Lines of a note and their size. `None` if it is too long.
pub(super) fn note_lines(note: &str) -> Option<(Vec<String>, f64)> {
    NOTE_SIZES.iter().find_map(|size| {
        let lines = wrap_at(note, (NOTE_WIDTH / (size * LETTER)) as usize);
        let fits = lines.len() <= NOTE_LINES && lines.len() as f64 * size * 1.35 < BOX + 12.0;
        fits.then_some((lines, *size))
    })
}

/// The size of a text below a box, at most `size`.
fn fitting(text: &str, size: f64) -> f64 {
    let letters = text.chars().count().max(1) as f64;
    size.min(TEXT_WIDTH / (letters * LETTER))
}

struct Drawing(String);

impl Drawing {
    fn text(&mut self, [x, y]: [f64; 2], size: f64, anchor: &str, text: &str) {
        let text = escape(text);
        writeln!(
            self.0,
            r#"<text x="{x:.2}" y="{y:.2}" font-size="{size:.2}" text-anchor="{anchor}">{text}</text>"#
        )
        .expect("writing to a string");
    }

    /// Returns where the text below it starts.
    fn outline(&mut self, [x, y]: [f64; 2]) -> f64 {
        let (left, top) = (x - BOX / 2.0, y - BOX / 2.0);
        writeln!(
            self.0,
            r##"<rect x="{left:.2}" y="{top:.2}" width="{BOX}" height="{BOX}" fill="none" stroke="#999" stroke-width="0.3"/>"##
        )
        .expect("writing to a string");
        top + BOX + 0.8
    }

    fn paint(&mut self, at: [f64; 2], paint: &ResolvedPaint) {
        let (x, mut base) = (at[0], self.outline(at) + NAME);
        let lines = wrap_at(&paint.name, (TEXT_WIDTH / (NAME * LETTER)) as usize);
        for line in &lines {
            self.text([x, base], fitting(line, NAME), "middle", line);
            base += NAME + 0.6;
        }
        let article = format!("{} {}", paint.vendor, paint.code);
        self.text([x, base], fitting(&article, ARTICLE), "middle", &article);
    }

    fn mix(&mut self, at: [f64; 2], mix: &[Ingredient]) {
        let line = |i: &Ingredient| format!("{} {} {}", i.drops, i.paint.name, i.paint.code);
        let lines: Vec<_> = (mix.iter())
            .flat_map(|i| wrap_at(&line(i), MIX_LETTERS))
            .collect();
        let highest = TEXT_HEIGHT / lines.len() as f64 - 0.6;
        let sizes = lines.iter().map(|line| fitting(line, NAME));
        let size = sizes.fold(highest, f64::min);
        let (x, mut base) = (at[0], self.outline(at) + size);
        for line in &lines {
            self.text([x, base], size, "middle", line);
            base += size + 0.6;
        }
    }

    fn code(&mut self, text: &str) -> Result<(), RenderError> {
        let code = QrCode::encode_text(text, QrCodeEcc::Medium)
            .map_err(|e| RenderError::new(e.to_string()))?;
        let [left, top, side] = CODE;
        let one = side / f64::from(code.size());
        let mut path = String::new();
        for y in 0..code.size() {
            for x in (0..code.size()).filter(|x| code.get_module(*x, y)) {
                let (x, y) = (left + f64::from(x) * one, top + f64::from(y) * one);
                write!(path, "M{x:.3} {y:.3}h{one:.3}v{one:.3}h-{one:.3}z")
                    .expect("writing to a string");
            }
        }
        writeln!(self.0, r#"<path d="{path}" shape-rendering="crispEdges"/>"#)
            .expect("writing to a string");
        Ok(())
    }
}

impl SwatchSheet {
    /// At least one, also without paints.
    pub fn pages(&self) -> usize {
        self.boxes_of_pages().len()
    }

    /// The boxes of each page, numbered through the paints and then the mixes.
    fn boxes_of_pages(&self) -> Vec<Range<usize>> {
        let all = self.paints.len() + self.mixes.len();
        let fits = |boxes: &Range<usize>| {
            let (_, mixes) = self.boxes(boxes);
            boxes.len() <= MOST
                && (mixes.is_empty() || self.printed(boxes).chars().count() <= MOST_LETTERS)
        };
        let mut pages = Vec::new();
        let mut from = 0;
        while from < all {
            let longer = (from + 1..all).take_while(|last| fits(&(from..last + 1)));
            let to = longer.last().unwrap_or(from) + 1;
            pages.push(from..to);
            from = to;
        }
        if pages.is_empty() {
            pages.push(0..0);
        }
        pages
    }

    fn boxes(&self, numbers: &Range<usize>) -> (&[ResolvedPaint], &[Vec<Ingredient>]) {
        let count = self.paints.len();
        let paints = numbers.start.min(count)..numbers.end.min(count);
        let mixes = numbers.start.saturating_sub(count)..numbers.end.saturating_sub(count);
        (&self.paints[paints], &self.mixes[mixes])
    }

    /// The text in the code of a page with these boxes.
    fn printed(&self, numbers: &Range<usize>) -> String {
        let (paints, mixes) = self.boxes(numbers);
        code::write(&Printed {
            primer: PaintId::of(&self.primer),
            paints: paints.iter().map(PaintId::of).collect(),
            mixes: (mixes.iter())
                .map(|mix| mix.iter().map(Part::of).collect())
                .collect(),
        })
    }

    fn svg(&self, page: usize) -> Result<String, RenderError> {
        let pages = self.boxes_of_pages();
        let numbers = pages.get(page).cloned().unwrap_or(0..0);
        let (paints, mixes) = self.boxes(&numbers);
        let mut drawing = Drawing(String::new());
        drawing.code(&self.printed(&numbers))?;
        for [x, y] in DISCS {
            writeln!(drawing.0, r#"<circle cx="{x}" cy="{y}" r="{DISC}"/>"#)
                .expect("writing to a string");
        }
        let (lines, size) = note_lines(&self.note).unwrap_or_default();
        for (n, line) in lines.iter().enumerate() {
            let y = NOTE[1] + size + n as f64 * size * 1.35;
            drawing.text([NOTE[0], y], size, "start", line);
        }
        if pages.len() > 1 {
            let number = format!("{} / {}", page + 1, pages.len());
            drawing.text([PAGE[0] / 2.0, DISCS[2][1] + 1.0], NAME, "middle", &number);
        }
        for place in primer_boxes() {
            drawing.paint(place, &self.primer);
        }
        let mut places = content_boxes();
        for (paint, place) in paints.iter().zip(&mut places) {
            drawing.paint(place, paint);
        }
        for (mix, place) in mixes.iter().zip(&mut places) {
            drawing.mix(place, mix);
        }
        let ([wide, high], [width, height]) = (PAGE, PIXELS);
        Ok(format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {wide} {high}" width="{width}" height="{height}" preserveAspectRatio="none" font-family="Noto Sans"><rect width="{wide}" height="{high}" fill="#fff"/>
{}</svg>"##,
            drawing.0
        ))
    }

    /// A page as it is printed, counted from 0.
    pub fn page(&self, page: usize) -> Result<GrayImage, RenderError> {
        let [width, height] = PIXELS;
        let mut image = tiny_skia::Pixmap::new(width, height)
            .ok_or_else(|| RenderError::new("it is too large".into()))?;
        let nothing_moved = tiny_skia::Transform::identity();
        resvg::render(&tree(&self.svg(page)?)?, nothing_moved, &mut image.as_mut());
        // Everything on the page is grey, so one channel is enough.
        let grey = image.pixels().iter().map(|p| p.red()).collect();
        Ok(GrayImage::from_raw(width, height, grey).expect("one value for each pixel"))
    }
}
