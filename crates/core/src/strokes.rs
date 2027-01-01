//! Places on a picture that were brushed or outlined: where an effect shows, or where a highlight
//! does not.

use std::ops::Range;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{
    model::{cores, on_threads},
    plan::Step,
    reference::{Outline, each_span},
};

/// Share of a brush that fades out at its border.
const SOFT: f64 = 0.2;
/// Points closer than this to the line between others say nothing new.
const STRAIGHT: f64 = 0.0004;
const RADIUS: [f64; 2] = [0.001, 0.2];
/// For a stroke whose width was not said.
pub const USUAL_RADIUS: f64 = 0.02;

/// Later strokes lie on top of earlier ones.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(into = "Saved", try_from = "Saved")]
pub struct Stroke {
    pub form: Form,
    /// Takes away what is below.
    pub erases: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Form {
    Line {
        /// `[x, y]` as fractions of the picture.
        points: Vec<[f64; 2]>,
        /// As a fraction of the longer side.
        radius: f64,
    },
    Shape(Outline),
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Saved {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    points: Option<Vec<[f64; 2]>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    radius: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    shape: Option<Outline>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    erase: bool,
}

/// A line that is drawn with a brush.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Line {
    /// One or more points [x, y] as fractions from 0 to 1 of the upright picture.
    pub points: Vec<[f64; 2]>,
    /// Half the width of the brush, as a share of the longer side of the picture, from 0.001 to 0.2.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radius: Option<f64>,
}

impl From<Stroke> for Saved {
    fn from(stroke: Stroke) -> Self {
        let (points, radius, shape) = match stroke.form {
            Form::Line { points, radius } => (Some(points), Some(radius), None),
            Form::Shape(shape) => (None, None, Some(shape)),
        };
        Self {
            points,
            radius,
            shape,
            erase: stroke.erases,
        }
    }
}

impl TryFrom<Saved> for Stroke {
    type Error = String;

    fn try_from(saved: Saved) -> Result<Self, String> {
        let form = match (saved.points, saved.radius, saved.shape) {
            (Some(points), Some(radius), None) => Form::Line { points, radius },
            (None, None, Some(shape)) => Form::Shape(shape),
            _ => return Err("it needs points and radius, or shape".into()),
        };
        form.check()?;
        Ok(Self {
            form,
            erases: saved.erase,
        })
    }
}

impl Form {
    fn check(&self) -> Result<(), String> {
        let on_picture = |p: &[f64]| p.len() == 2 && p.iter().all(|v| (0.0..=1.0).contains(v));
        match self {
            Self::Line { points, radius } => {
                if points.is_empty() || !points.iter().all(|p| on_picture(p)) {
                    return Err("points needs at least 1 point [x, y] from 0 to 1".into());
                }
                let [least, most] = RADIUS;
                if !(least..=most).contains(radius) {
                    return Err(format!("radius must be from {least} to {most}"));
                }
            }
            Self::Shape(shape) => {
                if shape.len() < 3 || !shape.iter().all(|p| on_picture(p)) {
                    return Err("shape needs at least 3 corners [x, y] from 0 to 1".into());
                }
            }
        }
        Ok(())
    }
}

fn rounded(v: f64) -> f64 {
    (v * 1e4).round() / 1e4
}

/// A part of a picture, without its right and lower border.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub left: u32,
    pub top: u32,
    pub right: u32,
    pub bottom: u32,
}

impl Rect {
    pub fn whole((width, height): (u32, u32)) -> Self {
        Self {
            left: 0,
            top: 0,
            right: width,
            bottom: height,
        }
    }

    pub fn is_empty(self) -> bool {
        self.left >= self.right || self.top >= self.bottom
    }

    pub fn width(self) -> u32 {
        self.right.saturating_sub(self.left)
    }

    pub fn height(self) -> u32 {
        self.bottom.saturating_sub(self.top)
    }

    /// The smallest one around both.
    #[must_use]
    pub fn with(self, other: Self) -> Self {
        match (self.is_empty(), other.is_empty()) {
            (true, _) => other,
            (_, true) => self,
            _ => Self {
                left: self.left.min(other.left),
                top: self.top.min(other.top),
                right: self.right.max(other.right),
                bottom: self.bottom.max(other.bottom),
            },
        }
    }

    fn common(self, other: Self) -> Self {
        Self {
            left: self.left.max(other.left),
            top: self.top.max(other.top),
            right: self.right.min(other.right),
            bottom: self.bottom.min(other.bottom),
        }
    }
}

impl Stroke {
    /// A line of the brush, without points that are not needed.
    pub fn line(points: &[[f64; 2]], radius: f64, erases: bool) -> Result<Self, String> {
        let inside = |p: &[f64; 2]| p.map(|v| v.clamp(0.0, 1.0));
        let points: Vec<_> = points.iter().map(inside).collect();
        let mut kept = Vec::new();
        if let [first, .., last] = points.as_slice() {
            kept.push(*first);
            thin(&points, &mut kept);
            kept.push(*last);
        } else {
            kept.clone_from(&points);
        }
        let form = Form::Line {
            points: kept.into_iter().map(|p| p.map(rounded)).collect(),
            radius: rounded(radius),
        };
        form.check()?;
        Ok(Self { form, erases })
    }

    /// Over everything in a picture.
    pub(crate) fn whole() -> Self {
        let corners = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
        Self {
            form: Form::Shape(corners.map(|c| c.to_vec()).to_vec()),
            erases: false,
        }
    }

    pub fn shape(outline: &Outline, erases: bool) -> Result<Self, String> {
        let corner = |p: &Vec<f64>| p.iter().map(|v| rounded(*v)).collect();
        let form = Form::Shape(outline.iter().map(corner).collect());
        form.check()?;
        Ok(Self { form, erases })
    }

    /// The part of a picture of this size that it can change.
    pub fn bounds(&self, size: (u32, u32)) -> Rect {
        let (width, height) = (f64::from(size.0), f64::from(size.1));
        let (around, points): (f64, Vec<[f64; 2]>) = match &self.form {
            Form::Line { points, radius } => (radius * width.max(height), points.clone()),
            Form::Shape(shape) => (0.0, shape.iter().map(|p| [p[0], p[1]]).collect()),
        };
        let low = |i: usize, by: f64| {
            let least = points.iter().map(|p| p[i] * by).fold(by, f64::min);
            (least - around).floor().max(0.0) as u32
        };
        let high = |i: usize, by: f64| {
            let most = points.iter().map(|p| p[i] * by).fold(0.0, f64::max);
            (most + around).ceil().min(by) as u32
        };
        Rect {
            left: low(0, width),
            top: low(1, height),
            right: high(0, width),
            bottom: high(1, height),
        }
    }
}

/// Keeps the points between the first and the last that are needed for the line.
fn thin(points: &[[f64; 2]], kept: &mut Vec<[f64; 2]>) {
    let (Some(first), Some(last)) = (points.first(), points.last()) else {
        return;
    };
    let away = |p: &[f64; 2]| from_line(*p, *first, *last);
    let inner = points.iter().enumerate().skip(1);
    let inner = inner.take(points.len().saturating_sub(2));
    let Some((at, most)) = inner
        .map(|(i, p)| (i, away(p)))
        .max_by(|a, b| a.1.total_cmp(&b.1))
    else {
        return;
    };
    if most > STRAIGHT {
        thin(&points[..=at], kept);
        kept.push(points[at]);
        thin(&points[at..], kept);
    }
}

/// How far a point is from the line between two others.
fn from_line(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (along, to) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
    let length = along[0] * along[0] + along[1] * along[1];
    let share = if length > 0.0 {
        ((to[0] * along[0] + to[1] * along[1]) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let away = [to[0] - share * along[0], to[1] - share * along[1]];
    (away[0] * away[0] + away[1] * away[1]).sqrt()
}

/// The columns of a row that can be closer than `radius` to the endless line through two points,
/// and with that to the piece between them.
fn columns_near(a: [f64; 2], b: [f64; 2], radius: f64, middle: f64) -> Range<u32> {
    let along = [b[0] - a[0], b[1] - a[1]];
    if along[1].abs() < 1e-6 {
        return 0..u32::MAX;
    }
    let centre = a[0] + (middle - a[1]) / along[1] * along[0];
    let reach = radius * along[0].hypot(along[1]) / along[1].abs() + 1.0;
    (centre - reach).floor() as u32..(centre + reach).ceil() as u32
}

/// The part of a picture that any of them can change.
pub(crate) fn bounds(strokes: &[Stroke], size: (u32, u32)) -> Rect {
    let none = Rect {
        right: 0,
        bottom: 0,
        ..Rect::whole(size)
    };
    strokes
        .iter()
        .map(|s| s.bounds(size))
        .fold(none, Rect::with)
}

/// Whether anything can be seen of strokes, and not all was erased again.
pub fn leaves_any(strokes: &[Stroke]) -> bool {
    if !strokes.iter().any(|s| s.erases) {
        return adds_any(strokes);
    }
    const SIDE: u32 = 500;
    let all = Rect::whole((SIDE, SIDE));
    let cover = Cover::of(strokes, (SIDE, SIDE), all);
    (0..SIDE).any(|y| (0..SIDE).any(|x| cover.at(x, y) >= 0.5))
}

/// Whether anything was brushed on. What was erased completely still counts.
pub fn adds_any(strokes: &[Stroke]) -> bool {
    strokes.iter().any(|s| !s.erases)
}

/// Where highlights are not painted, in the picture of the area.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LeaveOut {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub highlight: Vec<Stroke>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dry_brush: Vec<Stroke>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub edges: Vec<Stroke>,
}

impl LeaveOut {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Empty for a step that is no highlight.
    pub fn of(&self, step: Step) -> &[Stroke] {
        match step {
            Step::Highlight => &self.highlight,
            Step::DryBrush => &self.dry_brush,
            Step::Edges => &self.edges,
            _ => &[],
        }
    }

    /// # Panics
    ///
    /// If the step is no highlight.
    pub fn of_mut(&mut self, step: Step) -> &mut Vec<Stroke> {
        match step {
            Step::Highlight => &mut self.highlight,
            Step::DryBrush => &mut self.dry_brush,
            Step::Edges => &mut self.edges,
            _ => panic!("{} is no highlight", step.name()),
        }
    }
}

/// How much is brushed on each pixel of a part of a picture.
#[derive(Clone, Debug)]
pub struct Cover {
    part: Rect,
    /// From 0 to 255.
    values: Vec<u8>,
}

impl Cover {
    /// Of a picture with this size, for the pixels in `part`.
    pub fn of(strokes: &[Stroke], size: (u32, u32), part: Rect) -> Self {
        /// Strokes are drawn in bands of this many rows, several at once.
        const ROWS: u32 = 64;
        let part = part.common(Rect::whole(size));
        let strokes: Vec<_> = strokes
            .iter()
            .map(|s| (s, s.bounds(size).common(part)))
            .filter(|(_, own)| !own.is_empty())
            .collect();
        let bands: Vec<_> = (part.top..part.bottom)
            .step_by(ROWS as usize)
            .map(|top| Self {
                part: Rect {
                    top,
                    bottom: (top + ROWS).min(part.bottom),
                    ..part
                },
                values: Vec::new(),
            })
            .collect();
        let draw = |band: &Self| {
            let mut band = Self {
                part: band.part,
                values: vec![0; band.part.width() as usize * band.part.height() as usize],
            };
            for (stroke, own) in &strokes {
                band.put_on(stroke, size, own.common(band.part));
            }
            band.values
        };
        let threads = if strokes.is_empty() { 1 } else { cores() };
        Self {
            part,
            values: on_threads(&bands, threads, draw).concat(),
        }
    }

    /// `own` is the part of this cover that the stroke can change.
    fn put_on(&mut self, stroke: &Stroke, size: (u32, u32), own: Rect) {
        if own.is_empty() {
            return;
        }
        match &stroke.form {
            Form::Line { points, radius } => {
                self.draw(points, *radius, size, own, stroke.erases);
            }
            Form::Shape(shape) => each_span(shape, size, own.top..own.bottom, |y, span| {
                let value = if stroke.erases { 0 } else { 255 };
                self.row(y, span.start.max(own.left)..span.end.min(own.right))
                    .fill(value);
            }),
        }
    }

    fn draw(
        &mut self,
        points: &[[f64; 2]],
        radius: f64,
        size: (u32, u32),
        own: Rect,
        erases: bool,
    ) {
        let (width, height) = (f64::from(size.0), f64::from(size.1));
        // A brush narrower than a pixel would fall between them.
        let radius = (radius * width.max(height)).max(0.75);
        let points: Vec<_> = points
            .iter()
            .map(|p| [p[0] * width, p[1] * height])
            .collect();
        let pairs = points
            .iter()
            .zip(points.iter().skip(1).chain(points.last()));
        for (a, b) in pairs {
            let near = Rect {
                left: (a[0].min(b[0]) - radius).floor().max(0.0) as u32,
                top: (a[1].min(b[1]) - radius).floor().max(0.0) as u32,
                right: (a[0].max(b[0]) + radius).ceil() as u32,
                bottom: (a[1].max(b[1]) + radius).ceil() as u32,
            }
            .common(own);
            for y in near.top..near.bottom {
                let middle = f64::from(y) + 0.5;
                let columns = columns_near(*a, *b, radius, middle);
                let from = near.left.max(columns.start);
                let to = near.right.min(columns.end);
                let done = if erases { 0 } else { 255 };
                for (x, value) in (from..to).zip(self.row(y, from..to)) {
                    if *value == done {
                        continue;
                    }
                    let centre = [f64::from(x) + 0.5, middle];
                    let inside = (radius - from_line(centre, *a, *b)) / (radius * SOFT);
                    if inside <= 0.0 {
                        continue;
                    }
                    let brushed = (inside.min(1.0) * 255.0).round() as u8;
                    *value = if erases {
                        (*value).min(255 - brushed)
                    } else {
                        (*value).max(brushed)
                    };
                }
            }
        }
    }

    /// A part of a row, which must lie inside the cover. Empty if it ends before it starts.
    fn row(&mut self, y: u32, columns: Range<u32>) -> &mut [u8] {
        if columns.is_empty() {
            return &mut [];
        }
        let before = (y - self.part.top) as usize * self.part.width() as usize;
        let at = |x: u32| before + (x - self.part.left) as usize;
        &mut self.values[at(columns.start)..at(columns.end)]
    }

    fn place(&self, x: u32, y: u32) -> Option<usize> {
        let (x, y) = (
            x.checked_sub(self.part.left)?,
            y.checked_sub(self.part.top)?,
        );
        let is_inside = x < self.part.width() && y < self.part.height();
        is_inside.then(|| y as usize * self.part.width() as usize + x as usize)
    }

    /// From 0 to 1.
    pub fn at(&self, x: u32, y: u32) -> f32 {
        self.place(x, y)
            .map_or(0.0, |at| f32::from(self.values[at]) / 255.0)
    }
}
