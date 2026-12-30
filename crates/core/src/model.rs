//! Draws a model from any side, as a picture and as the shape that is seen in it. Needs no graphics
//! card, so every client gets the same picture. Knows nothing about projects or paints.

use std::{
    io::Cursor,
    num::NonZero,
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
    thread,
};

use image::{
    ExtendedColorType, ImageEncoder, ImageFormat, RgbImage, RgbaImage,
    codecs::png::{CompressionType, FilterType, PngEncoder},
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{
    colour::{Colour, delta_e},
    message::ModelProblem,
    photo::{Picture, sha256},
    stl::{Direction, Model, Part, Point, Triangle, cross, dot, minus},
};

/// Longer side of a saved picture, and of the shape beside it, in pixels.
pub const PICTURE_SIDE: u32 = 2400;
pub const SHAPE_SIDE: u32 = 1400;
/// Space around the model, as a share of its longer side.
const MARGIN: f32 = 0.02;
/// The shorter side of a view is at least this share of the longer one.
const NARROWEST: f32 = 0.1;
const LARGEST_ZOOM: f64 = 20.0;
/// From how many degrees above or below a view is called "top" or "bottom".
const STEEP: f64 = 60.0;

const GROUND: [u8; 3] = [30, 32, 36];
const GREY: [u8; 3] = [214, 214, 214];
/// To the light, seen by the viewer: right, up, towards the viewer.
const LIGHT: Point = [-0.40, 0.60, 0.69];
/// Brightness of a surface that no light reaches, and what a soft light from the viewer adds, so that
/// folds are seen in the shade too.
const DARKEST: f32 = 0.22;
const SOFT: f32 = 0.20;
/// The drawing of a saved picture has this many pixels for each one, along each side.
const SMOOTH: u32 = 2;

/// Parts of a pixel in which the depth of a shape is counted.
const DEPTH_STEPS: f32 = 8.0;
const CHUNK: usize = 40_000;

/// How a model is looked at. Checked and rounded, so that the same view always gives the same
/// picture.
#[derive(Clone, Debug, PartialEq)]
pub struct View {
    pub folder: PathBuf,
    /// File names, if not all of the folder were chosen.
    pub files: Option<Vec<String>>,
    /// File names of parts.
    pub hidden: Vec<String>,
    pub up: Direction,
    /// Degrees around the upright axis from the usual front.
    pub front: f64,
    /// `[around, above]` in degrees from the front.
    pub turn: [f64; 2],
    pub zoom: f64,
    /// The middle of an enlarged view, as fractions of the view at zoom 1.
    pub centre: [f64; 2],
    pub part_colours: bool,
}

/// The view of a saved picture.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelView {
    pub folder: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub files: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hidden: Vec<String>,
    pub up: Direction,
    pub front: f64,
    pub turn: [f64; 2],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zoom: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub centre: Option<[f64; 2]>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub part_colours: bool,
    /// SHA-256 of the shape file.
    pub shape: String,
}

impl Serialize for Direction {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.name())
    }
}

impl<'de> Deserialize<'de> for Direction {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let name = String::deserialize(deserializer)?;
        let known = || format!("up must be one of {}", Self::NAMES.join(", "));
        Self::named(&name).ok_or_else(|| serde::de::Error::custom(known()))
    }
}

impl JsonSchema for Direction {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "Direction".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({ "type": "string", "enum": Self::NAMES })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    Front,
    FrontLeft,
    Left,
    BackLeft,
    Back,
    BackRight,
    Right,
    FrontRight,
    Top,
    Bottom,
}

impl Side {
    pub const ALL: [Self; 10] = [
        Self::Front,
        Self::FrontLeft,
        Self::Left,
        Self::BackLeft,
        Self::Back,
        Self::BackRight,
        Self::Right,
        Self::FrontRight,
        Self::Top,
        Self::Bottom,
    ];

    pub fn turn(self) -> [f64; 2] {
        match self {
            Self::Front => [0.0, 0.0],
            Self::FrontLeft => [45.0, 0.0],
            Self::Left => [90.0, 0.0],
            Self::BackLeft => [135.0, 0.0],
            Self::Back => [180.0, 0.0],
            Self::BackRight => [-135.0, 0.0],
            Self::Right => [-90.0, 0.0],
            Self::FrontRight => [-45.0, 0.0],
            Self::Top => [0.0, 90.0],
            Self::Bottom => [0.0, -90.0],
        }
    }

    pub fn of([around, above]: [f64; 2]) -> Self {
        if above.abs() >= STEEP {
            return if above > 0.0 { Self::Top } else { Self::Bottom };
        }
        Self::ALL[(around / 45.0).round().rem_euclid(8.0) as usize]
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Front => "front",
            Self::FrontLeft => "front left",
            Self::Left => "left",
            Self::BackLeft => "back left",
            Self::Back => "back",
            Self::BackRight => "back right",
            Self::Right => "right",
            Self::FrontRight => "front right",
            Self::Top => "top",
            Self::Bottom => "bottom",
        }
    }
}

/// A model and a view of it, from STL files on the user's computer.
#[derive(Clone, Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ModelInput {
    /// Full path of the folder with the STL files. If the project already has a picture of a model,
    /// it may be left out: then folder, files, hidden parts, up and front are those of the newest
    /// one, unless they are given.
    #[serde(default)]
    pub folder: Option<PathBuf>,
    /// Only these files of the folder.
    #[serde(default)]
    pub files: Option<Vec<String>>,
    /// Names of parts to leave out. Not together with only.
    #[serde(default)]
    pub hide: Option<Vec<String>>,
    /// Names of the only parts to show.
    #[serde(default)]
    pub only: Option<Vec<String>>,
    /// The direction of the model that points up. Without it, the one in which it stands.
    #[serde(default)]
    pub up: Option<Direction>,
    /// Degrees to turn the front around the upright axis. Default 0.
    #[serde(default)]
    pub front: Option<f64>,
    /// The left side is the left of the miniature, not of the viewer.
    #[serde(default)]
    pub side: Option<Side>,
    /// Instead of side: [around, above] in degrees from the front. Around from -180 to 180, positive
    /// towards the left side. Above from -90 to 90.
    #[serde(default)]
    pub turn: Option<[f64; 2]>,
    /// From 1 to 20. At 1 all shown parts fit.
    #[serde(default)]
    pub zoom: Option<f64>,
    /// The middle of an enlarged view: [x, y] as fractions of the view at zoom 1.
    #[serde(default)]
    pub centre: Option<[f64; 2]>,
    /// true gives each part its own colour, to tell them apart.
    #[serde(default)]
    pub part_colours: Option<bool>,
}

impl ModelInput {
    /// Takes what is not given from a saved view.
    pub fn with_known(&self, known: Option<&ModelView>) -> Self {
        let mut input = self.clone();
        let Some(known) = known else { return input };
        let same_folder = match &input.folder {
            None => true,
            Some(folder) => folder.as_os_str() == known.folder.as_str(),
        };
        if input.files.is_none() && same_folder {
            input.files.clone_from(&known.files);
        }
        input.folder.get_or_insert_with(|| (&known.folder).into());
        if input.hide.is_none() && input.only.is_none() {
            input.hide = Some(known.hidden.clone());
        }
        input.up.get_or_insert(known.up);
        input.front.get_or_insert(known.front);
        input
    }

    pub fn open(&self) -> Result<Model, ModelProblem> {
        let folder = self.folder.as_ref().ok_or_else(|| {
            ModelProblem::Input(
                "folder is missing. Give the full path of the folder with the STL files".into(),
            )
        })?;
        Model::open(folder, self.files.as_deref())
    }

    /// The view, or the front if no side is given.
    pub fn view(&self, model: &Model) -> Result<View, ModelProblem> {
        let problem = |text: &str| Err(ModelProblem::Input(text.into()));
        let mut view = View::new(self.folder.clone().unwrap_or_default(), model);
        view.files.clone_from(&self.files);
        match (&self.hide, &self.only) {
            (Some(_), Some(_)) => return problem("give hide or only, not both"),
            (Some(hide), None) => {
                for part in hide {
                    view.hide(model, model.part(part)?, true);
                }
            }
            (None, Some(only)) => {
                let shown: Result<Vec<_>, _> = only.iter().map(|p| model.part(p)).collect();
                let shown = shown?;
                for part in 0..model.parts.len() {
                    view.hide(model, part, !shown.contains(&part));
                }
            }
            (None, None) => {}
        }
        view.turn = match (self.side, self.turn) {
            (Some(_), Some(_)) => return problem("give side or turn, not both"),
            (Some(side), None) => side.turn(),
            (None, turn) => turn.unwrap_or_default(),
        };
        view.up = self.up.unwrap_or(view.up);
        view.front = self.front.unwrap_or_default();
        view.zoom = self.zoom.unwrap_or(1.0);
        view.centre = self.centre.unwrap_or([0.5; 2]);
        view.part_colours = self.part_colours.unwrap_or_default();
        view.check().map_err(ModelProblem::Input)?;
        view.tidy();
        if view.shown(model).is_empty() {
            return Err(ModelProblem::AllHidden);
        }
        Ok(view)
    }
}

fn rounded(value: f64, decimals: i32) -> f64 {
    let unit = 10_f64.powi(decimals);
    // Adding 0 turns -0 into 0.
    (value * unit).round() / unit + 0.0
}

impl View {
    /// All parts from the front.
    pub fn new(folder: PathBuf, model: &Model) -> Self {
        Self {
            folder,
            files: None,
            hidden: Vec::new(),
            up: model.up,
            front: 0.0,
            turn: [0.0; 2],
            zoom: 1.0,
            centre: [0.5; 2],
            part_colours: false,
        }
    }

    fn check(&self) -> Result<(), String> {
        let within = |value: f64, from: f64, to: f64| (from..=to).contains(&value);
        if !within(self.turn[0], -180.0, 180.0) || !within(self.turn[1], -90.0, 90.0) {
            return Err(
                "turn must be [around, above], around from -180 to 180 and above from -90 to 90"
                    .into(),
            );
        }
        if !within(self.zoom, 1.0, LARGEST_ZOOM) {
            return Err(format!("zoom must be from 1 to {LARGEST_ZOOM}"));
        }
        if !self.centre.iter().all(|v| within(*v, 0.0, 1.0)) {
            return Err("centre must be [x, y] from 0 to 1".into());
        }
        if !self.front.is_finite() {
            return Err("front must be a number of degrees".into());
        }
        Ok(())
    }

    /// Brings every value into its range.
    pub fn tidy(&mut self) {
        self.front = rounded(self.front, 1).rem_euclid(360.0);
        let around = rounded(self.turn[0], 1).rem_euclid(360.0);
        self.turn[0] = rounded(
            if around > 180.0 {
                around - 360.0
            } else {
                around
            },
            1,
        );
        self.turn[1] = rounded(self.turn[1].clamp(-90.0, 90.0), 1);
        self.zoom = rounded(self.zoom.clamp(1.0, LARGEST_ZOOM), 2);
        let edge = 0.5 / self.zoom;
        self.centre = self.centre.map(|v| rounded(v.clamp(edge, 1.0 - edge), 4));
        self.hidden.sort();
        self.hidden.dedup();
    }

    pub fn side(&self) -> Side {
        Side::of(self.turn)
    }

    pub fn is_hidden(&self, part: &Part) -> bool {
        part.files.iter().any(|f| self.hidden.contains(f))
    }

    pub fn hide(&mut self, model: &Model, part: usize, hides: bool) {
        let part = &model.parts[part];
        self.hidden.retain(|f| !part.files.contains(f));
        if hides {
            self.hidden.push(part.files[0].clone());
            self.hidden.sort();
        }
    }

    fn shown(&self, model: &Model) -> Vec<usize> {
        let all = 0..model.parts.len();
        all.filter(|p| !self.is_hidden(&model.parts[*p])).collect()
    }

    /// Makes the side in view the front.
    pub fn set_front(&mut self) {
        self.front += self.turn[0];
        self.turn[0] = 0.0;
        self.tidy();
    }

    /// The right, the top and the viewer's direction, in directions of the model.
    fn axes(&self) -> [[f64; 3]; 3] {
        let axis = |axis: usize, value: f64| {
            let mut to = [0.0; 3];
            to[axis] = value;
            to
        };
        let sign = if self.up.negative { -1.0 } else { 1.0 };
        let up = axis(self.up.axis, sign);
        let front = if self.up.axis == 2 {
            axis(1, -1.0)
        } else {
            axis(2, 1.0)
        };
        let right = [
            up[1] * front[2] - up[2] * front[1],
            up[2] * front[0] - up[0] * front[2],
            up[0] * front[1] - up[1] * front[0],
        ];
        let mix = |a: [f64; 3], share: f64, b: [f64; 3], other: f64| {
            [0, 1, 2].map(|i| a[i] * share + b[i] * other)
        };
        let (sin, cos) = (self.front + self.turn[0]).to_radians().sin_cos();
        let to_viewer = mix(front, cos, right, sin);
        let right = mix(right, cos, front, -sin);
        let (sin, cos) = self.turn[1].to_radians().sin_cos();
        [
            right,
            mix(up, cos, to_viewer, -sin),
            mix(to_viewer, cos, up, sin),
        ]
    }
}

impl ModelView {
    fn of(view: &View, shape: &[u8]) -> Self {
        let is_whole = view.zoom <= 1.0;
        Self {
            folder: view.folder.to_string_lossy().into_owned(),
            files: view.files.clone(),
            hidden: view.hidden.clone(),
            up: view.up,
            front: view.front,
            turn: view.turn,
            zoom: (!is_whole).then_some(view.zoom),
            centre: (!is_whole).then_some(view.centre),
            part_colours: view.part_colours,
            shape: sha256(shape),
        }
    }

    pub fn side(&self) -> Side {
        Side::of(self.turn)
    }

    /// Names of hidden parts, without their endings.
    pub fn hidden_parts(&self) -> Vec<&str> {
        let stem = |file: &'_ str| {
            file.rsplit_once('.')
                .map_or(file.len(), |(stem, _)| stem.len())
        };
        self.hidden.iter().map(|f| &f[..stem(f)]).collect()
    }

    pub fn check(&self) -> Result<(), String> {
        let view = View {
            folder: (&self.folder).into(),
            files: None,
            hidden: Vec::new(),
            up: self.up,
            front: self.front,
            turn: self.turn,
            zoom: self.zoom.unwrap_or(1.0),
            centre: self.centre.unwrap_or([0.5; 2]),
            part_colours: false,
        };
        view.check()?;
        if self.folder.trim().is_empty() {
            return Err("folder is empty".into());
        }
        if !(0.0..360.0).contains(&self.front) {
            return Err("front must be from 0 to below 360".into());
        }
        if self.files.as_ref().is_some_and(Vec::is_empty) {
            return Err("files is empty".into());
        }
        if self.shape.len() != 64 || !self.shape.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("shape must be the SHA-256 of the shape file".into());
        }
        Ok(())
    }
}

/// A view that is ready to be saved.
#[derive(Clone, Debug)]
pub struct Drawn {
    pub picture: Picture,
    pub view: ModelView,
    /// The content of the shape file.
    pub shape: Vec<u8>,
}

/// What is seen at one pixel.
#[derive(Clone, Copy)]
struct Seen {
    /// Towards the viewer, in pixels.
    depth: f32,
    /// Direction of the surface: right, up, towards the viewer.
    normal: Point,
    part: u16,
}

const NOTHING: Seen = Seen {
    depth: f32::MIN,
    normal: [0.0; 3],
    part: 0,
};

/// From places of the model to pixels.
struct Camera {
    axes: [Point; 3],
    scale: f32,
    /// What lies in the middle of the view.
    middle: [f32; 2],
    width: usize,
    height: usize,
}

impl Camera {
    /// Right, down and towards the viewer, in pixels.
    fn place(&self, point: Point) -> Point {
        let [right, up, near] = self.axes.map(|axis| dot(axis, point));
        [
            (right - self.middle[0]) * self.scale + self.width as f32 / 2.0,
            (self.middle[1] - up) * self.scale + self.height as f32 / 2.0,
            near * self.scale,
        ]
    }
}

fn cores() -> usize {
    thread::available_parallelism().map_or(1, NonZero::get)
}

/// Works on all items with several threads. The results keep their order.
fn on_threads<T: Sync, R: Send>(
    items: &[T],
    threads: usize,
    work: impl Fn(&T) -> R + Sync,
) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let one = || {
        let mut done = Vec::new();
        while let Some((index, item)) = {
            let index = next.fetch_add(1, Ordering::Relaxed);
            items.get(index).map(|item| (index, item))
        } {
            done.push((index, work(item)));
        }
        done
    };
    let mut all: Vec<(usize, R)> = thread::scope(|scope| {
        let threads: Vec<_> = (0..threads.max(1)).map(|_| scope.spawn(one)).collect();
        let done = threads.into_iter().map(|t| t.join());
        done.flat_map(|d| d.expect("drawing does not fail"))
            .collect()
    });
    all.sort_by_key(|(index, _)| *index);
    all.into_iter().map(|(_, result)| result).collect()
}

/// The first pixel whose middle is not left of `from`, and the one after the last not right of `to`.
fn middles(from: f32, to: f32, size: usize) -> std::ops::Range<usize> {
    let first = (from - 0.5).ceil().max(0.0) as usize;
    let last = (to - 0.5).floor();
    if last < 0.0 {
        return 0..0;
    }
    first..(last as usize + 1).min(size)
}

/// A turned triangle and its part.
type Turned = (Triangle, u16);

fn range(corners: &Triangle, axis: usize) -> (f32, f32) {
    let [a, b, c] = corners.map(|corner| corner[axis]);
    (a.min(b).min(c), a.max(b).max(c))
}

impl Model {
    fn chunks(&self, view: &View) -> Vec<(u16, &[Triangle])> {
        let parts = view.shown(self).into_iter();
        parts
            .flat_map(|p| {
                self.parts[p]
                    .triangles
                    .chunks(CHUNK)
                    .map(move |c| (p as u16, c))
            })
            .collect()
    }

    fn camera(&self, view: &View, longest: u32, threads: usize) -> Camera {
        let axes = view.axes().map(|axis| axis.map(|v| v as f32));
        let chunks = self.chunks(view);
        let ranges = on_threads(&chunks, threads, |(_, triangles)| {
            let mut range = [[f32::MAX, f32::MIN]; 2];
            for corner in triangles.iter().flatten() {
                for (range, axis) in range.iter_mut().zip(axes) {
                    let value = dot(axis, *corner);
                    *range = [range[0].min(value), range[1].max(value)];
                }
            }
            range
        });
        let [across, along] = [0, 1].map(|i| {
            let low = ranges.iter().map(|r| r[i][0]).fold(f32::MAX, f32::min);
            [low, ranges.iter().map(|r| r[i][1]).fold(f32::MIN, f32::max)]
        });
        let sides = [across[1] - across[0], along[1] - along[0]];
        let longer = sides[0].max(sides[1]).max(f32::MIN_POSITIVE);
        let sides = sides.map(|s| s.max(longer * NARROWEST) + 2.0 * MARGIN * longer);
        let whole = longest as f32 / sides[0].max(sides[1]);
        let pixels = sides.map(|s| ((s * whole).round() as usize).max(1));
        let off = [0, 1].map(|i| (view.centre[i] - 0.5) as f32 * sides[i]);
        Camera {
            axes,
            scale: whole * view.zoom as f32,
            middle: [
                f32::midpoint(across[0], across[1]) + off[0],
                f32::midpoint(along[0], along[1]) - off[1],
            ],
            width: pixels[0],
            height: pixels[1],
        }
    }

    /// Draws the view in bands of rows. `finish` turns the pixels of a band into the result. Where
    /// two surfaces are equally near, the first one is seen, so the number of threads does not
    /// matter.
    fn draw_bands<T: Send>(
        &self,
        view: &View,
        camera: &Camera,
        threads: usize,
        finish: impl Fn(&[Seen]) -> Vec<T> + Sync,
    ) -> Vec<T> {
        let (width, height) = (camera.width, camera.height);
        let rows = height
            .div_ceil(threads * 4)
            .max(16)
            .next_multiple_of(SMOOTH as usize);
        let bands: Vec<usize> = (0..height.div_ceil(rows)).collect();
        let sorted: Vec<Vec<Vec<Turned>>> =
            on_threads(&self.chunks(view), threads, |(part, triangles)| {
                let mut own = vec![Vec::new(); bands.len()];
                for triangle in *triangles {
                    let turned = triangle.map(|corner| camera.place(corner));
                    let (left, right) = range(&turned, 0);
                    let (top, bottom) = range(&turned, 1);
                    let down = middles(top, bottom, height);
                    if middles(left, right, width).is_empty() || down.is_empty() {
                        continue;
                    }
                    for band in &mut own[down.start / rows..=(down.end - 1) / rows] {
                        band.push((turned, *part));
                    }
                }
                own
            });
        let parts = on_threads(&bands, threads, |band| {
            let top = band * rows;
            let mut seen = vec![NOTHING; width * rows.min(height - top)];
            for (triangle, part) in sorted.iter().flat_map(|own| &own[*band]) {
                fill(&mut seen, width, top, triangle, *part);
            }
            finish(&seen)
        });
        parts.into_iter().flatten().collect()
    }

    fn colours_for(&self, view: &View) -> Vec<[u8; 3]> {
        if view.part_colours {
            self.part_colours()
        } else {
            vec![GREY; self.parts.len()]
        }
    }

    /// The view as large as the screen needs it.
    pub fn draw(&self, view: &View, longest: u32) -> RgbImage {
        self.draw_with(view, longest, cores())
    }

    /// The number of threads changes only the time it takes.
    pub fn draw_with(&self, view: &View, longest: u32, threads: usize) -> RgbImage {
        let camera = self.camera(view, longest, threads);
        let colours = self.colours_for(view);
        let pixels = self.draw_bands(view, &camera, threads, |seen| {
            seen.iter().flat_map(|s| lit(s, &colours)).collect()
        });
        image(camera.width, camera.height, pixels)
    }

    /// The picture of a view and its shape.
    pub fn picture(&self, view: &View) -> Drawn {
        self.picture_with(view, cores())
    }

    pub fn picture_with(&self, view: &View, threads: usize) -> Drawn {
        let mut camera = self.camera(view, PICTURE_SIDE, threads);
        let (width, height) = (camera.width, camera.height);
        let smooth = SMOOTH as usize;
        camera.width *= smooth;
        camera.height *= smooth;
        camera.scale *= SMOOTH as f32;
        let colours = self.colours_for(view);
        let pixels = self.draw_bands(view, &camera, threads, |seen| {
            let rows = seen.len() / camera.width / smooth;
            let mut pixels = Vec::with_capacity(rows * width * 3);
            for y in 0..rows {
                for x in 0..width {
                    let mut sum = [0_u32; 3];
                    for (down, right) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
                        let at = (y * smooth + down) * camera.width + x * smooth + right;
                        for (sum, value) in sum.iter_mut().zip(lit(&seen[at], &colours)) {
                            *sum += u32::from(value);
                        }
                    }
                    pixels.extend(sum.map(|s| ((s + 2) / 4) as u8));
                }
            }
            pixels
        });
        let picture = image(width, height, pixels);
        let shape = self.shape(view, threads);
        let bytes = png(&picture, width, height, ExtendedColorType::Rgb8);
        Drawn {
            picture: Picture {
                id: sha256(&bytes),
                file: "model.png".into(),
                image: picture,
                known_profile: true,
                format: ImageFormat::Png,
                bytes,
            },
            view: ModelView::of(view, &shape),
            shape,
        }
    }

    /// The shape file of a view.
    fn shape(&self, view: &View, threads: usize) -> Vec<u8> {
        let camera = self.camera(view, SHAPE_SIDE, threads);
        let seen = self.draw_bands(view, &camera, threads, <[Seen]>::to_vec);
        let nearest = seen.iter().map(|s| s.depth).fold(f32::MIN, f32::max);
        let pixels: Vec<u8> = seen
            .iter()
            .flat_map(|seen| {
                if seen.depth == f32::MIN {
                    return [0; 4];
                }
                let [right, up, _] = seen.normal.map(|v| ((v + 1.0) * 127.0).round() as u8);
                let far = ((nearest - seen.depth) * DEPTH_STEPS).round();
                let [high, low] = (far.min(65_534.0) as u16 + 1).to_be_bytes();
                [right, up, high, low]
            })
            .collect();
        png(
            &pixels,
            camera.width,
            camera.height,
            ExtendedColorType::Rgba8,
        )
    }

    /// A colour for each part. Those of parts that may touch are clearly different.
    pub fn part_colours(&self) -> Vec<[u8; 3]> {
        const COLOURS: [[u8; 3]; 14] = [
            [231, 111, 97],
            [92, 173, 226],
            [241, 199, 74],
            [126, 200, 120],
            [178, 131, 219],
            [240, 157, 80],
            [84, 201, 194],
            [226, 130, 185],
            [168, 184, 72],
            [120, 134, 219],
            [201, 162, 122],
            [235, 235, 225],
            [146, 98, 78],
            [122, 146, 158],
        ];
        let labs = COLOURS.map(|c| Colour::Rgb(c).lab());
        let mut chosen: Vec<usize> = Vec::new();
        for part in &self.parts {
            let score = |colour: usize| {
                let near = self.parts.iter().zip(&chosen);
                let near = near.filter(|(other, _)| touch(part.bounds, other.bounds));
                let closest = near.map(|(_, c)| delta_e(labs[colour], labs[*c]));
                let used = chosen.iter().filter(|c| **c == colour).count();
                // Beyond this, two colours are different enough and the least used one is better.
                closest.fold(40.0, f64::min) - 10.0 * used as f64
            };
            let best = (0..COLOURS.len()).rev();
            let best = best.max_by(|a, b| score(*a).total_cmp(&score(*b)));
            chosen.extend(best);
        }
        chosen.into_iter().map(|c| COLOURS[c]).collect()
    }
}

fn touch(a: [Point; 2], b: [Point; 2]) -> bool {
    (0..3).all(|axis| a[0][axis] <= b[1][axis] && b[0][axis] <= a[1][axis])
}

/// Draws a triangle into a band whose first row is `top`.
fn fill(seen: &mut [Seen], width: usize, top: usize, triangle: &Triangle, part: u16) {
    /// Pixels on a border belong to both triangles, whatever the rounding.
    const BORDER: f64 = -1e-9;
    let [a, b, c] = triangle.map(|corner| corner.map(f64::from));
    let (bx, by, cx, cy) = (b[0] - a[0], b[1] - a[1], c[0] - a[0], c[1] - a[1]);
    let area = bx * cy - by * cx;
    if area == 0.0 {
        return;
    }
    let [from, over, down] = *triangle;
    let normal = cross(minus(over, from), minus(down, from));
    let length = dot(normal, normal).sqrt();
    if length == 0.0 {
        return;
    }
    // Rows count downwards. A surface seen from behind is drawn like one from the front.
    let facing = if normal[2] < 0.0 { -1.0 } else { 1.0 };
    let normal = [normal[0], -normal[1], normal[2]].map(|v| v * facing / length);
    let (first, last) = range(triangle, 1);
    let rows = middles(first, last, top + seen.len() / width);
    let (left, right) = range(triangle, 0);
    let columns = middles(left, right, width);
    for y in rows.start.max(top)..rows.end {
        let py = y as f64 + 0.5 - a[1];
        for x in columns.clone() {
            let px = x as f64 + 0.5 - a[0];
            let along = (px * cy - py * cx) / area;
            let across = (bx * py - by * px) / area;
            if along < BORDER || across < BORDER || along + across > 1.0 - BORDER {
                continue;
            }
            let depth = a[2] + along * (b[2] - a[2]) + across * (c[2] - a[2]);
            let own = &mut seen[(y - top) * width + x];
            if depth as f32 > own.depth {
                *own = Seen {
                    depth: depth as f32,
                    normal,
                    part,
                };
            }
        }
    }
}

fn lit(seen: &Seen, colours: &[[u8; 3]]) -> [u8; 3] {
    if seen.depth == f32::MIN {
        return GROUND;
    }
    let light =
        DARKEST + SOFT * seen.normal[2] + (1.0 - DARKEST - SOFT) * dot(seen.normal, LIGHT).max(0.0);
    colours[usize::from(seen.part)].map(|v| (f32::from(v) * light).round().min(255.0) as u8)
}

fn image(width: usize, height: usize, pixels: Vec<u8>) -> RgbImage {
    RgbImage::from_raw(width as u32, height as u32, pixels).expect("every pixel is drawn")
}

fn png(pixels: &[u8], width: usize, height: usize, kind: ExtendedColorType) -> Vec<u8> {
    let mut bytes = Cursor::new(Vec::new());
    PngEncoder::new_with_quality(&mut bytes, CompressionType::Fast, FilterType::Adaptive)
        .write_image(pixels, width as u32, height as u32, kind)
        .expect("writing to memory does not fail");
    bytes.into_inner()
}

/// What is seen in a picture of a model, read from its shape file.
#[derive(Clone, Debug)]
pub struct Shape {
    pub width: usize,
    pub height: usize,
    /// Direction of the surface: right, up, towards the viewer.
    pub normals: Vec<Point>,
    /// Distance behind the nearest place, in pixels. `None` where nothing is.
    pub depths: Vec<Option<f32>>,
}

impl Shape {
    pub fn read(bytes: &[u8]) -> Result<Self, String> {
        let image = image::load_from_memory_with_format(bytes, ImageFormat::Png);
        let image: RgbaImage = image.map_err(|e| e.to_string())?.into_rgba8();
        let (mut normals, mut depths) = (Vec::new(), Vec::new());
        for pixel in image.pixels() {
            let [right, up, high, low] = pixel.0;
            let far = u16::from_be_bytes([high, low]).checked_sub(1);
            depths.push(far.map(|far| f32::from(far) / DEPTH_STEPS));
            let [right, up] = [right, up].map(|v| f32::from(v) / 127.0 - 1.0);
            let near = (1.0 - right * right - up * up).max(0.0).sqrt();
            normals.push([right, up, near]);
        }
        Ok(Self {
            width: image.width() as usize,
            height: image.height() as usize,
            normals,
            depths,
        })
    }
}
