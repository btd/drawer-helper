//! What the surface of a paint looks like, and how it is drawn.

use std::fmt::Write as _;

use image::RgbImage;
use resvg::tiny_skia;
use serde::{Deserialize, Serialize};

use crate::{
    catalogue::ProductType,
    colour::{Lab, screen_rgb},
    render::{RenderError, tree},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Look {
    Metal,
    Wet,
    Glow,
    Rough,
    #[default]
    Flat,
}

impl Look {
    pub const ALL: [Self; 5] = [Self::Metal, Self::Wet, Self::Glow, Self::Rough, Self::Flat];

    pub fn name(self) -> &'static str {
        match self {
            Self::Metal => "metal",
            Self::Wet => "wet",
            Self::Glow => "glow",
            Self::Rough => "rough",
            Self::Flat => "flat",
        }
    }

    /// That of a paint for which nothing else is known.
    pub fn of(product_type: ProductType) -> Self {
        match product_type {
            ProductType::Metallic => Self::Metal,
            _ => Self::Flat,
        }
    }

    pub fn is_flat(&self) -> bool {
        *self == Self::Flat
    }
}

/// A colour on its way to black (0) or white (255), by a share from 0 to 1.
fn towards(own: [u8; 3], end: u8, share: f64) -> String {
    let [r, g, b] = own.map(|v| {
        let v = f64::from(v);
        (v + (f64::from(end) - v) * share).round() as u8
    });
    format!("#{r:02X}{g:02X}{b:02X}")
}

/// Grains for a square. A wide field gets more of them, of the same size.
const GRAINS: f64 = 55.0;

/// The same places every time.
struct Places(u64);

impl Places {
    fn next(&mut self) -> f64 {
        const LARGEST: u64 = 2_147_483_647;
        self.0 = self.0 * 16_807 % LARGEST;
        self.0 as f64 / LARGEST as f64
    }
}

/// A field of a paint. At least half of it has exactly the given colour, and all sizes follow the
/// shorter side. `id` must be different for each field of a picture.
pub(crate) fn field(look: Look, colour: Lab, [width, height]: [f64; 2], id: &str) -> String {
    let own = screen_rgb(colour);
    let light = (colour.l / 100.0).clamp(0.0, 1.0);
    let side = width.min(height);
    let [x, y] = [width / 2.0, height / 2.0];
    let same = towards(own, 0, 0.0);
    let plain = format!(r#"<rect width="{width}" height="{height}" fill="{same}"/>"#);
    let filled = format!(r#"<rect width="{width}" height="{height}" fill="url(#{id})"/>"#);
    match look {
        Look::Flat => plain,
        Look::Metal => {
            let dark = towards(own, 0, 0.45);
            let bright = towards(own, 255, 0.45 + 0.4 * (1.0 - light).clamp(0.2, 0.8));
            let after = towards(own, 255, 0.25);
            let [x0, x1] = [x - side * 0.5, x + side * 0.5];
            let [y0, y1] = [y - side * 0.35, y + side * 0.35];
            format!(
                r#"<linearGradient id="{id}" gradientUnits="userSpaceOnUse" x1="{x0}" y1="{y0}" x2="{x1}" y2="{y1}">
<stop offset=".29" stop-color="{same}"/><stop offset=".39" stop-color="{dark}"/><stop offset=".48" stop-color="{bright}"/><stop offset=".53" stop-color="{after}"/><stop offset=".61" stop-color="{same}"/>
</linearGradient>{filled}"#
            )
        }
        Look::Wet => {
            // On a light colour, the wet edge below the highlight is what shows.
            let shade = towards(own, 0, 0.35);
            let bright = towards(own, 255, 0.88);
            let [x, y] = [side * 0.33, side * 0.24];
            let [rx, ry] = [side * 0.17, side * 0.06];
            let below = y + side * 0.025;
            let [dot_x, dot_y, dot] = [side * 0.57, side * 0.17, side * 0.03];
            format!(
                r#"{plain}<g transform="rotate(-20 {x} {y})"><ellipse cx="{x}" cy="{below}" rx="{rx}" ry="{ry}" fill="{shade}"/><ellipse cx="{x}" cy="{y}" rx="{rx}" ry="{ry}" fill="{bright}"/></g><circle cx="{dot_x}" cy="{dot_y}" r="{dot}" fill="{bright}"/>"#
            )
        }
        Look::Glow => {
            let middle = towards(own, 255, 0.9);
            let edge = towards(own, 0, 0.5);
            let radius = height * 0.71;
            let wider = width / height;
            format!(
                r#"<radialGradient id="{id}" gradientUnits="userSpaceOnUse" cx="0" cy="0" r="{radius}" gradientTransform="translate({x} {y}) scale({wider} 1)">
<stop offset="0" stop-color="{middle}"/><stop offset=".3" stop-color="{same}"/><stop offset=".8" stop-color="{same}"/><stop offset="1" stop-color="{edge}"/>
</radialGradient>{filled}"#
            )
        }
        Look::Rough => {
            let mut places = Places(7);
            let mut all = plain;
            for _ in 0..(GRAINS * width * height / (side * side)) as usize {
                let [x, y] = [places.next() * width, places.next() * height];
                let size = places.next();
                let end = if places.next() > 0.5 { 255 } else { 0 };
                let fill = towards(own, end, 0.22 + 0.25 * size);
                let radius = side * (0.018 + 0.03 * size);
                write!(
                    all,
                    r#"<circle cx="{x:.2}" cy="{y:.2}" r="{radius:.2}" fill="{fill}"/>"#
                )
                .expect("writing to a string");
            }
            all
        }
    }
}

/// A field of a paint as pixels.
pub fn picture(look: Look, colour: Lab, size: [u32; 2]) -> Result<RgbImage, RenderError> {
    let [width, height] = size.map(|side| side.max(1));
    let drawn = field(look, colour, [width, height].map(f64::from), "look");
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}">{drawn}</svg>"#
    );
    let mut drawing = tiny_skia::Pixmap::new(width, height)
        .ok_or_else(|| RenderError::new("it is too large".into()))?;
    resvg::render(
        &tree(&svg)?,
        tiny_skia::Transform::identity(),
        &mut drawing.as_mut(),
    );
    let pixels = drawing.pixels();
    Ok(RgbImage::from_fn(width, height, |x, y| {
        let pixel = pixels[(y * width + x) as usize];
        image::Rgb([pixel.red(), pixel.green(), pixel.blue()])
    }))
}
