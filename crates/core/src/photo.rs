//! Opens a photo, samples areas of it and corrects its light. Knows nothing about paints or files
//! of the application.

use std::{
    fmt::Write as _,
    fs,
    io::{self, Cursor},
    path::Path,
};

use image::{
    DynamicImage, ImageDecoder, ImageFormat, ImageReader, RgbImage, metadata::Orientation,
};
use palette::{FromColor, LinSrgb, Srgb, convert::FromColorUnclamped};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    colour::{Lab, delta_e, linear_rgb},
    message::{AreaProblem, PictureProblem, ReferenceProblem},
};

/// Share of an area that is sampled, so that tilted cards and rough edges do no harm.
const INNER: f64 = 0.6;
pub(crate) const MIN_PIXELS: u32 = 8;
const OVEREXPOSED: u8 = 250;
const OVEREXPOSED_SHARE: f64 = 0.05;
const DARK_PAINT: f64 = 3.0;
const DARK_REFERENCE: f64 = 30.0;
pub(crate) const NEUTRAL_CHROMA: f64 = 10.0;
/// Side of the area measured around a point, as a share of the shorter side of the photo.
const SPOT: f64 = 0.04;
/// Smallest side of that area in pixels, so that its inner part has at least `MIN_PIXELS`.
const MIN_SPOT: f64 = 16.0;
const UNEVEN_LIMIT: f64 = 2.5;
const UNEVEN_LIGHT: f64 = 0.15;

/// `[left, top, right, bottom]` as fractions from 0 to 1 of the upright photo.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Area(pub [f64; 4]);

impl Area {
    pub fn check(&self) -> Result<(), AreaProblem> {
        let [left, top, right, bottom] = self.0;
        let inside = self.0.iter().all(|v| (0.0..=1.0).contains(v));
        if inside && left < right && top < bottom {
            return Ok(());
        }
        Err(AreaProblem::Invalid(*self))
    }

    fn inner(&self) -> Self {
        let [left, top, right, bottom] = self.0;
        let cut = (1.0 - INNER) / 2.0;
        let (x, y) = ((right - left) * cut, (bottom - top) * cut);
        Self([left + x, top + y, right - x, bottom - y])
    }

    fn centre(&self) -> [f64; 2] {
        let [left, top, right, bottom] = self.0;
        [(left + right) / 2.0, (top + bottom) / 2.0]
    }

    fn quarters(&self) -> [Self; 4] {
        let [left, top, right, bottom] = self.0;
        let [x, y] = self.centre();
        [
            Self([left, top, x, y]),
            Self([x, top, right, y]),
            Self([left, y, x, bottom]),
            Self([x, y, right, bottom]),
        ]
    }
}

#[derive(Clone)]
pub struct Picture {
    pub(crate) image: RgbImage,
    /// SHA-256 of the file content.
    pub id: String,
    pub file: String,
    pub(crate) known_profile: bool,
    pub(crate) format: ImageFormat,
    /// The unchanged content of the file.
    pub(crate) bytes: Vec<u8>,
}

impl std::fmt::Debug for Picture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (width, height) = self.image.dimensions();
        write!(f, "Picture({}, {width} × {height})", self.file)
    }
}

/// Uncorrected values of an area.
pub(crate) struct Sample {
    pub raw: [f64; 3],
    pub overexposed: bool,
    quarters: [(Area, [f64; 3]); 4],
}

impl Picture {
    pub fn image(&self) -> &RgbImage {
        &self.image
    }

    /// The unchanged content of the file.
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub fn open(path: &Path) -> Result<Self, PictureProblem> {
        let name = || path.display().to_string();
        let not_opened = |e: io::Error| PictureProblem::NotOpened {
            file: name(),
            detail: e.to_string(),
            linux_path: is_linux_path(path, cfg!(windows)),
        };
        let bytes = fs::read(path).map_err(not_opened)?;
        let reader = ImageReader::new(Cursor::new(&bytes))
            .with_guessed_format()
            .map_err(not_opened)?;
        let format = reader.format().filter(|format| {
            matches!(
                format,
                ImageFormat::Jpeg | ImageFormat::Png | ImageFormat::WebP
            )
        });
        let format = format.ok_or_else(|| PictureProblem::Unsupported { file: name() })?;
        let damaged = |e: image::ImageError| PictureProblem::Unreadable {
            file: name(),
            detail: e.to_string(),
        };
        let mut decoder = reader.into_decoder().map_err(damaged)?;
        let known_profile = decoder
            .icc_profile()
            .map_err(damaged)?
            .is_none_or(|p| is_srgb(&p));
        let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
        let mut image = DynamicImage::from_decoder(decoder).map_err(damaged)?;
        image.apply_orientation(orientation);

        let file = path.file_name().unwrap_or(path.as_os_str());
        Ok(Self {
            image: image.into_rgb8(),
            id: sha256(&bytes),
            file: file.to_string_lossy().into_owned(),
            known_profile,
            format,
            bytes,
        })
    }

    /// Width and height of an upright picture, without decoding it.
    pub fn size_of(path: &Path) -> Option<(u32, u32)> {
        let reader = ImageReader::open(path).ok()?.with_guessed_format().ok()?;
        let mut decoder = reader.into_decoder().ok()?;
        let (width, height) = decoder.dimensions();
        let lies = matches!(
            decoder.orientation().unwrap_or(Orientation::NoTransforms),
            Orientation::Rotate90
                | Orientation::Rotate270
                | Orientation::Rotate90FlipH
                | Orientation::Rotate270FlipH
        );
        Some(if lies {
            (height, width)
        } else {
            (width, height)
        })
    }

    /// The area to measure for a point, given as fractions from 0 to 1. A square, moved inwards at
    /// the edges.
    pub fn area_around(&self, point: [f64; 2]) -> Area {
        let (width, height) = self.image.dimensions();
        let size = [f64::from(width), f64::from(height)];
        let side = (size[0].min(size[1]) * SPOT).max(MIN_SPOT);
        let [x, y] = [0, 1].map(|i| {
            let share = (side / size[i]).min(1.0);
            let start = (point[i] - share / 2.0).clamp(0.0, 1.0 - share);
            [start, (start + share).min(1.0)]
        });
        Area([x[0], y[0], x[1], y[1]])
    }

    /// The colour around a point as it is in the picture, without correction for light.
    pub fn colour_at(&self, point: [f64; 2]) -> Result<Lab, AreaProblem> {
        if !point.iter().all(|v| (0.0..=1.0).contains(v)) {
            let [x, y] = point;
            return Err(AreaProblem::Invalid(Area([x, y, x, y])));
        }
        let raw = self.sample(&self.area_around(point))?.raw;
        let [r, g, b] = raw.map(|v| v / 255.0);
        Ok(Lab::from_color(Srgb::new(r, g, b).into_linear()))
    }

    /// The upright picture, at most `longest` pixels on its longer side.
    pub fn reduced(&self, longest: u32) -> RgbImage {
        let (width, height) = self.image.dimensions();
        if width.max(height) <= longest {
            return self.image.clone();
        }
        let scale = f64::from(longest) / f64::from(width.max(height));
        let side = |v: u32| ((f64::from(v) * scale).round() as u32).max(1);
        image::imageops::thumbnail(&self.image, side(width), side(height))
    }

    pub(crate) fn sample(&self, area: &Area) -> Result<Sample, AreaProblem> {
        area.check()?;
        let inner = area.inner();
        let [x0, y0, x1, y1] = self.pixels(&inner);
        if x1 - x0 < MIN_PIXELS || y1 - y0 < MIN_PIXELS {
            return Err(AreaProblem::TooSmall {
                area: *area,
                width: x1 - x0,
                height: y1 - y0,
            });
        }
        let mut bright = 0;
        for y in y0..y1 {
            for x in x0..x1 {
                let pixel = self.image.get_pixel(x, y).0;
                bright += u32::from(pixel.iter().any(|v| *v >= OVEREXPOSED));
            }
        }
        let share = f64::from(bright) / f64::from((x1 - x0) * (y1 - y0));
        Ok(Sample {
            raw: self.typical(&inner),
            overexposed: share > OVEREXPOSED_SHARE,
            quarters: inner.quarters().map(|q| (q, self.typical(&q))),
        })
    }

    /// Half-open pixel ranges as `[left, top, right, bottom]`.
    pub(crate) fn pixels(&self, area: &Area) -> [u32; 4] {
        let (width, height) = self.image.dimensions();
        let at = |fraction: f64, size: u32| {
            ((fraction * f64::from(size)).round().max(0.0) as u32).min(size)
        };
        let [left, top, right, bottom] = area.0;
        [
            at(left, width),
            at(top, height),
            at(right, width),
            at(bottom, height),
        ]
    }

    /// The mean of the middle half of the values in each channel, so dust and scratches do not
    /// count. Has one decimal.
    fn typical(&self, area: &Area) -> [f64; 3] {
        let [x0, y0, x1, y1] = self.pixels(area);
        let mut counts = [[0_u32; 256]; 3];
        for y in y0..y1 {
            for x in x0..x1 {
                let pixel = self.image.get_pixel(x, y).0;
                for (count, value) in counts.iter_mut().zip(pixel) {
                    count[usize::from(value)] += 1;
                }
            }
        }
        let total = (x1 - x0) * (y1 - y0);
        let (from, to) = (total / 4, total - total / 4);
        counts.map(|count| {
            let (mut seen, mut sum) = (0, 0.0);
            for (value, n) in (0_u32..).zip(count) {
                let used = (seen + n).min(to).saturating_sub(seen.max(from));
                sum += f64::from(value) * f64::from(used);
                seen += n;
            }
            (sum / f64::from(to - from) * 10.0).round() / 10.0
        })
    }
}

/// In hexadecimal digits.
pub(crate) fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .fold(String::new(), |mut text, byte| {
            write!(text, "{byte:02x}").expect("writing to a string");
            text
        })
}

/// A Windows program started from WSL gets paths it cannot open.
fn is_linux_path(path: &Path, windows: bool) -> bool {
    windows && path.to_string_lossy().starts_with('/')
}

fn is_srgb(profile: &[u8]) -> bool {
    let contains = |text: &[u8]| profile.windows(text.len()).any(|part| part == text);
    contains(b"sRGB") || contains(b"s\0R\0G\0B")
}

pub(crate) fn too_dark_to_measure(raw: [f64; 3]) -> bool {
    raw.iter().all(|v| *v <= DARK_PAINT)
}

/// Why a colour cannot serve as the true colour of a reference.
pub(crate) fn reference_problem(colour: Lab) -> Option<ReferenceProblem> {
    let chroma = colour.a.hypot(colour.b);
    if chroma > NEUTRAL_CHROMA {
        return Some(ReferenceProblem::NotNeutral(chroma));
    }
    let darkest = linear(DARK_REFERENCE);
    linear_rgb(colour)
        .iter()
        .any(|v| *v < darkest)
        .then_some(ReferenceProblem::TooDark)
}

/// Why the photo values of a reference cannot be used.
pub(crate) fn reference_photo_problem(sample: &Sample) -> Option<ReferenceProblem> {
    if sample.overexposed {
        Some(ReferenceProblem::OverexposedInPhoto)
    } else if sample.raw.iter().any(|v| *v < DARK_REFERENCE) {
        Some(ReferenceProblem::DarkInPhoto)
    } else {
        None
    }
}

/// A colour as it would look if the other one were white. Both are uncorrected values.
pub(crate) fn compared_with_white(own: [f64; 3], white: [f64; 3]) -> Lab {
    let rgb: [f64; 3] = std::array::from_fn(|i| linear(own[i]) / linear(white[i].max(1.0)));
    Lab::from_color_unclamped(LinSrgb::from(rgb))
}

fn linear(value: f64) -> f64 {
    let v = value / 255.0;
    Srgb::new(v, v, v).into_linear().red
}

/// How strong the light is at each place of a photo, in linear values for each channel.
#[derive(Clone, Debug)]
pub(crate) struct Light {
    centre: [f64; 2],
    channels: [Channel; 3],
}

#[derive(Clone, Copy, Debug)]
struct Channel {
    middle: f64,
    slope: [f64; 2],
    lowest: f64,
    highest: f64,
}

impl Light {
    /// The light at reference areas with their uncorrected values and true colours. There is at
    /// least one, and all true colours have passed `reference_problem`.
    pub fn new(references: &[(Area, [f64; 3], Lab)]) -> Self {
        let count = references.len() as f64;
        let places: Vec<_> = references.iter().map(|(area, ..)| area.centre()).collect();
        let centre = [0, 1].map(|i| places.iter().map(|p| p[i]).sum::<f64>() / count);
        let offsets: Vec<_> = places
            .iter()
            .map(|p| [p[0] - centre[0], p[1] - centre[1]])
            .collect();
        let channels = [0, 1, 2].map(|channel| {
            let values: Vec<_> = references
                .iter()
                .map(|(_, raw, colour)| linear(raw[channel]) / linear_rgb(*colour)[channel])
                .collect();
            let middle = values.iter().sum::<f64>() / count;
            Channel {
                middle,
                slope: slope(&offsets, &values, middle),
                lowest: values.iter().copied().fold(f64::INFINITY, f64::min),
                highest: values.iter().copied().fold(0.0, f64::max),
            }
        });
        Self { centre, channels }
    }

    pub fn is_uneven(&self) -> bool {
        let mut channels = self.channels.iter();
        channels.any(|c| c.highest / c.lowest > 1.0 + UNEVEN_LIGHT)
    }

    fn at(&self, [x, y]: [f64; 2]) -> [f64; 3] {
        let (x, y) = (x - self.centre[0], y - self.centre[1]);
        self.channels.map(|channel| {
            let light = channel.middle + channel.slope[0] * x + channel.slope[1] * y;
            // Outside the references the light is unknown, so stay within what they show.
            light.clamp(channel.lowest, channel.highest)
        })
    }

    pub fn correct(&self, area: &Area, raw: [f64; 3]) -> Lab {
        let light = self.at(area.centre());
        let rgb: [f64; 3] = std::array::from_fn(|i| linear(raw[i]) / light[i]);
        let lab = Lab::from_color_unclamped(LinSrgb::from(rgb));
        Lab::new(lab.l.clamp(0.0, 100.0), lab.a, lab.b)
    }

    /// Corrects each pixel of a picture that shows this part of the photo.
    pub fn correct_picture(&self, picture: &mut RgbImage, part: &Area) {
        const STEPS: usize = 4096;
        let linear: Vec<f64> = (0..=255).map(|v| linear(f64::from(v))).collect();
        let screen: Vec<u8> = (0..=STEPS)
            .map(|v| {
                let v = v as f64 / STEPS as f64;
                Srgb::<u8>::from_linear(LinSrgb::new(v, v, v)).red
            })
            .collect();
        let (width, height) = picture.dimensions();
        let [left, top, right, bottom] = part.0;
        for (px, py, pixel) in picture.enumerate_pixels_mut() {
            let share = |v: u32, size: u32| (f64::from(v) + 0.5) / f64::from(size);
            let x = left + (right - left) * share(px, width);
            let y = top + (bottom - top) * share(py, height);
            for (value, light) in pixel.0.iter_mut().zip(self.at([x, y])) {
                let corrected = (linear[usize::from(*value)] / light).min(1.0);
                *value = screen[(corrected * STEPS as f64).round() as usize];
            }
        }
    }

    pub fn is_tile_uneven(&self, sample: &Sample) -> bool {
        let colours = sample.quarters.map(|(area, raw)| self.correct(&area, raw));
        let mut pairs = colours
            .iter()
            .flat_map(|a| colours.iter().map(move |b| (a, b)));
        pairs.any(|(a, b)| delta_e(*a, *b) > UNEVEN_LIMIT)
    }
}

/// Least-squares slope of a plane. It is flat in a direction in which the places hardly differ.
fn slope(offsets: &[[f64; 2]], values: &[f64], middle: f64) -> [f64; 2] {
    const SMALLEST_SPREAD: f64 = 0.05;
    let sum = |f: &dyn Fn(&[f64; 2], f64) -> f64| -> f64 {
        offsets.iter().zip(values).map(|(o, v)| f(o, *v)).sum()
    };
    let xx = sum(&|o, _| o[0] * o[0]);
    let xy = sum(&|o, _| o[0] * o[1]);
    let yy = sum(&|o, _| o[1] * o[1]);
    let angle = 0.5 * (2.0 * xy).atan2(xx - yy);
    let mut slope = [0.0; 2];
    for axis in [[angle.cos(), angle.sin()], [-angle.sin(), angle.cos()]] {
        let along = |o: &[f64; 2]| o[0] * axis[0] + o[1] * axis[1];
        let spread = sum(&|o, _| along(o).powi(2));
        if spread > SMALLEST_SPREAD.powi(2) * offsets.len() as f64 {
            let steepness = sum(&|o, v| along(o) * (v - middle)) / spread;
            slope[0] += steepness * axis[0];
            slope[1] += steepness * axis[1];
        }
    }
    slope
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explains_linux_paths_to_a_windows_program() {
        let path = Path::new("/home/me/card.jpg");
        assert!(is_linux_path(path, true));
        assert!(!is_linux_path(path, false));
        assert!(!is_linux_path(Path::new(r"C:\card.jpg"), true));
        let problem = PictureProblem::NotOpened {
            file: "/home/me/card.jpg".into(),
            detail: "not found".into(),
            linux_path: true,
        };
        assert!(problem.to_string().contains("wslpath -w"));
    }
}
