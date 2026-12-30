//! Reads the parts of a model from STL files. Knows nothing about views, projects or paints.

use std::{
    collections::HashMap,
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
};

use crate::{
    message::{ModelProblem, StlProblem, Unread},
    photo::sha256,
};

pub const MOST_TRIANGLES: u64 = 10_000_000;
pub const MOST_BYTES: u64 = 1_000_000_000;

/// Bytes before the first triangle of a binary file, and of each triangle.
const HEADER: usize = 84;
const RECORD: usize = 50;
/// How flat and how low the ground of a standing model is, as shares.
const LEVEL: f32 = 0.95;
const LOWEST: f32 = 0.004;
/// How much larger the ground must be for a direction that is less usual.
const CLEARLY_LARGER: f64 = 1.01;
/// Fewest parts that can tell files for printing from others, and how close to the plate of the
/// printer each of them begins, as a share of its largest side.
const PARTS_TO_TELL: usize = 3;
const ON_PLATE: f32 = 0.005;

pub type Point = [f32; 3];
pub type Triangle = [Point; 3];

/// The shape in one file, or in several with the same content.
#[derive(Clone, Debug)]
pub struct Part {
    /// The name of the first file without its ending.
    pub name: String,
    pub files: Vec<String>,
    pub triangles: Vec<Triangle>,
    /// The lowest and highest value on each axis.
    pub bounds: [Point; 2],
}

/// The STL files of a model, before they are read.
#[derive(Clone, Debug)]
pub struct Files {
    pub folder: PathBuf,
    /// Names, sorted.
    pub names: Vec<String>,
    /// Whether these are all STL files of the folder.
    pub all: bool,
    sizes: Vec<u64>,
}

/// A direction of the model.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Direction {
    /// 0, 1 or 2 for x, y or z.
    pub axis: usize,
    pub negative: bool,
}

/// In the order that "Stand upright" goes through, the usual ones first.
pub const DIRECTIONS: [Direction; 6] = {
    const fn to(axis: usize, negative: bool) -> Direction {
        Direction { axis, negative }
    }
    [
        to(2, false),
        to(1, false),
        to(1, true),
        to(2, true),
        to(0, false),
        to(0, true),
    ]
};

impl Direction {
    pub const NAMES: [&str; 6] = ["x", "-x", "y", "-y", "z", "-z"];

    pub fn name(self) -> &'static str {
        Self::NAMES[self.axis * 2 + usize::from(self.negative)]
    }

    pub fn named(name: &str) -> Option<Self> {
        let index = Self::NAMES.iter().position(|n| *n == name)?;
        Some(Self {
            axis: index / 2,
            negative: index % 2 == 1,
        })
    }
}

#[derive(Clone, Debug)]
pub struct Model {
    pub parts: Vec<Part>,
    pub unread: Vec<Unread>,
    /// The direction in which it stands on the largest flat ground.
    pub up: Direction,
    /// Most parts stand in the same place, as in files for printing.
    pub for_printing: bool,
}

fn is_stl(path: &Path) -> bool {
    path.extension()
        .is_some_and(|end| end.eq_ignore_ascii_case("stl"))
}

fn stl_files(folder: &Path) -> Vec<String> {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    let files = entries
        .map(|e| e.path())
        .filter(|p| is_stl(p) && p.is_file());
    files.filter_map(|p| name_of(&p)).collect()
}

fn name_of(path: &Path) -> Option<String> {
    Some(path.file_name()?.to_string_lossy().into_owned())
}

/// `C:\models` as WSL names it, or `/mnt/c/models` as Windows does.
fn on_other_system(folder: &str) -> Option<String> {
    let mut letters = folder.chars();
    if let (Some(drive), Some(':')) = (letters.next(), letters.next()) {
        let rest = letters.as_str().replace('\\', "/");
        let drive = drive.to_ascii_lowercase();
        return (!cfg!(windows)).then(|| format!("/mnt/{drive}{rest}"));
    }
    let rest = folder.strip_prefix("/mnt/").filter(|_| cfg!(windows))?;
    let (drive, rest) = rest.split_at_checked(1)?;
    Some(format!(
        "{}:{}",
        drive.to_uppercase(),
        rest.replace('/', "\\")
    ))
}

impl Files {
    /// Finds the files and checks their size. Without `wanted`, all STL files of the folder.
    pub fn find(folder: &Path, wanted: Option<&[String]>) -> Result<Self, ModelProblem> {
        let shown = folder.display().to_string();
        let other = on_other_system(&shown);
        if !folder.is_absolute() && other.is_none() {
            return Err(ModelProblem::NotFullPath(shown));
        }
        let entries = fs::read_dir(folder).map_err(|e| ModelProblem::Folder {
            folder: shown.clone(),
            detail: e.to_string(),
            other,
        })?;
        let mut names = stl_files(folder);
        names.sort();
        if names.is_empty() {
            let mut kinds = Vec::new();
            let mut below = Vec::new();
            for path in entries.flatten().map(|e| e.path()) {
                if path.is_dir() {
                    let count = stl_files(&path).len();
                    below.extend(name_of(&path).filter(|_| count > 0).map(|n| (n, count)));
                } else if let Some(end) = path.extension() {
                    kinds.push(end.to_string_lossy().to_lowercase());
                }
            }
            kinds.sort();
            kinds.dedup();
            below.sort();
            return Err(ModelProblem::NoStl {
                folder: shown,
                kinds,
                below,
            });
        }
        let known = names.len();
        if let Some(wanted) = wanted {
            let is = |name: &str, wanted: &str| {
                let stem = Path::new(name).file_stem().unwrap_or_default();
                name.eq_ignore_ascii_case(wanted) || stem.eq_ignore_ascii_case(wanted)
            };
            for file in wanted {
                if !names.iter().any(|n| is(n, file.trim())) {
                    return Err(ModelProblem::UnknownFile {
                        file: file.clone(),
                        known: names,
                    });
                }
            }
            names.retain(|n| wanted.iter().any(|w| is(n, w.trim())));
        }
        let size = |name: &String| fs::metadata(folder.join(name)).map_or(0, |m| m.len());
        let sizes: Vec<u64> = names.iter().map(size).collect();
        let files = Self {
            folder: folder.to_owned(),
            all: names.len() == known,
            names,
            sizes,
        };
        let bytes = files.sizes.iter().sum();
        let triangles = files.triangles();
        if bytes > MOST_BYTES || triangles > MOST_TRIANGLES {
            return Err(ModelProblem::TooLarge { bytes, triangles });
        }
        Ok(files)
    }

    /// As the binary files say. Text files are not counted.
    fn triangles(&self) -> u64 {
        let count = |(name, size): (&String, &u64)| {
            let mut header = [0; HEADER];
            let mut file = File::open(self.folder.join(name)).ok()?;
            file.read_exact(&mut header).ok()?;
            let count = u64::from(count_in(&header));
            (count * RECORD as u64 + HEADER as u64 == *size).then_some(count)
        };
        self.names.iter().zip(&self.sizes).filter_map(count).sum()
    }

    /// Reads one file after the other. `None` if `goes_on`, which is told how many are read, says to
    /// stop.
    pub fn read(&self, goes_on: impl Fn(usize) -> bool) -> Option<Result<Model, ModelProblem>> {
        let mut parts: Vec<Part> = Vec::new();
        let mut unread = Vec::new();
        let mut known: HashMap<String, usize> = HashMap::new();
        for (index, (name, size)) in self.names.iter().zip(&self.sizes).enumerate() {
            if !goes_on(index) {
                return None;
            }
            let bytes = match fs::read(self.folder.join(name)) {
                Ok(bytes) => bytes,
                Err(e) => {
                    unread.push(Unread {
                        file: name.clone(),
                        problem: StlProblem::NotOpened(e.to_string()),
                    });
                    continue;
                }
            };
            // Only files of the same size can have the same content.
            let may_be_same = self.sizes.iter().filter(|s| *s == size).count() > 1;
            let content = may_be_same.then(|| sha256(&bytes));
            if let Some(same) = content.as_ref().and_then(|c| known.get(c)) {
                parts[*same].files.push(name.clone());
                continue;
            }
            match triangles(&bytes) {
                Ok(triangles) => {
                    known.extend(content.map(|c| (c, parts.len())));
                    let stem = Path::new(name).file_stem().unwrap_or_default();
                    parts.push(Part {
                        name: stem.to_string_lossy().into_owned(),
                        files: vec![name.clone()],
                        bounds: bounds(&triangles),
                        triangles,
                    });
                }
                Err(problem) => unread.push(Unread {
                    file: name.clone(),
                    problem,
                }),
            }
        }
        if parts.is_empty() {
            return Some(Err(ModelProblem::NothingReadable(unread)));
        }
        Some(Ok(Model {
            up: up(&parts),
            for_printing: is_for_printing(&parts),
            parts,
            unread,
        }))
    }
}

impl Model {
    pub fn open(folder: &Path, files: Option<&[String]>) -> Result<Self, ModelProblem> {
        let files = Files::find(folder, files)?;
        files.read(|_| true).expect("nobody stops it")
    }

    pub fn triangles(&self) -> usize {
        self.parts.iter().map(|p| p.triangles.len()).sum()
    }

    /// The part with this name, with or without the ending.
    pub fn part(&self, name: &str) -> Result<usize, ModelProblem> {
        let name = name.trim();
        let is = |file: &String| {
            let stem = Path::new(file).file_stem().unwrap_or_default();
            file.eq_ignore_ascii_case(name) || stem.eq_ignore_ascii_case(name)
        };
        let part = self.parts.iter().position(|p| p.files.iter().any(is));
        part.ok_or_else(|| ModelProblem::UnknownPart {
            part: name.to_owned(),
            known: self.parts.iter().map(|p| p.name.clone()).collect(),
        })
    }
}

fn count_in(header: &[u8]) -> u32 {
    let count = header[HEADER - 4..HEADER].try_into();
    u32::from_le_bytes(count.expect("a count has 4 bytes"))
}

fn triangles(bytes: &[u8]) -> Result<Vec<Triangle>, StlProblem> {
    if bytes.is_empty() {
        return Err(StlProblem::Empty);
    }
    let count = (bytes.len() >= HEADER).then(|| count_in(bytes) as usize);
    let end = count.map(|count| count.saturating_mul(RECORD).saturating_add(HEADER));
    // Some binary files begin with the word of text files, so the size decides.
    let fits = end == Some(bytes.len());
    let looks_like_text = || {
        let start = bytes.trim_ascii_start();
        start
            .get(..5)
            .is_some_and(|w| w.eq_ignore_ascii_case(b"solid"))
            && str::from_utf8(bytes).is_ok()
    };
    let triangles = if !fits && looks_like_text() {
        text(str::from_utf8(bytes).expect("it was checked"))?
    } else {
        match end {
            None => return Err(StlProblem::NotStl),
            Some(end) if end > bytes.len() => return Err(StlProblem::CutOff),
            Some(end) => binary(&bytes[HEADER..end]),
        }
    };
    if triangles.is_empty() {
        return Err(StlProblem::Empty);
    }
    let is_number = |t: &Triangle| t.iter().flatten().all(|v| v.is_finite());
    if !triangles.iter().all(is_number) {
        return Err(StlProblem::NotNumbers);
    }
    Ok(triangles)
}

fn binary(records: &[u8]) -> Vec<Triangle> {
    let corner = |record: &[u8], corner: usize| {
        [0, 1, 2].map(|axis| {
            // A direction of the surface comes first. It is often missing or wrong.
            let at = 12 + corner * 12 + axis * 4;
            f32::from_le_bytes([record[at], record[at + 1], record[at + 2], record[at + 3]])
        })
    };
    let records = records.as_chunks::<RECORD>().0.iter();
    records.map(|r| [0, 1, 2].map(|c| corner(r, c))).collect()
}

fn text(text: &str) -> Result<Vec<Triangle>, StlProblem> {
    let mut corners: Vec<Point> = Vec::new();
    let mut words = text.split_ascii_whitespace();
    let mut ends = false;
    while let Some(word) = words.next() {
        if word.eq_ignore_ascii_case("vertex") {
            let mut corner = [0.0; 3];
            for value in &mut corner {
                let word = words.next().ok_or(StlProblem::CutOff)?;
                *value = word.parse().map_err(|_| StlProblem::NotNumbers)?;
            }
            corners.push(corner);
        }
        ends |= word.eq_ignore_ascii_case("endsolid");
    }
    if !ends {
        return Err(StlProblem::CutOff);
    }
    let (triangles, rest) = corners.as_chunks::<3>();
    if !rest.is_empty() {
        return Err(StlProblem::CutOff);
    }
    Ok(triangles.to_vec())
}

fn bounds(triangles: &[Triangle]) -> [Point; 2] {
    let mut bounds = [[f32::MAX; 3], [f32::MIN; 3]];
    for corner in triangles.iter().flatten() {
        for axis in 0..3 {
            bounds[0][axis] = bounds[0][axis].min(corner[axis]);
            bounds[1][axis] = bounds[1][axis].max(corner[axis]);
        }
    }
    bounds
}

/// The bounds of several parts together.
fn around(parts: &[Part]) -> [Point; 2] {
    let corners = parts.iter().flat_map(|p| p.bounds);
    bounds(&corners.map(|c| [c; 3]).collect::<Vec<_>>())
}

/// The direction with the largest flat ground below. Without any ground, the usual one.
fn up(parts: &[Part]) -> Direction {
    let [low, high] = around(parts);
    let size = (0..3).map(|a| high[a] - low[a]).fold(0.0, f32::max);
    let mut grounds = [0.0_f64; 6];
    for [a, b, c] in parts.iter().flat_map(|p| &p.triangles) {
        let normal = cross(minus(*b, *a), minus(*c, *a));
        let length = dot(normal, normal).sqrt();
        for (ground, to) in grounds.iter_mut().zip(DIRECTIONS) {
            let axis = to.axis;
            let (end, sign) = if to.negative {
                (high[axis], 1.0)
            } else {
                (low[axis], -1.0)
            };
            let is_low = [a, b, c]
                .iter()
                .all(|p| (p[axis] - end).abs() < size * LOWEST);
            if is_low && normal[axis] * sign > LEVEL * length {
                *ground += f64::from(length) / 2.0;
            }
        }
    }
    let mut best = 0;
    for (index, ground) in grounds.iter().enumerate() {
        if *ground > grounds[best] * CLEARLY_LARGER {
            best = index;
        }
    }
    DIRECTIONS[best]
}

/// Whether most parts stand in the same place: for more than half of all pairs, the boxes around the
/// two begin at the same height and share more than half of the smaller one.
fn is_for_printing(parts: &[Part]) -> bool {
    if parts.len() < PARTS_TO_TELL {
        return false;
    }
    let volume = |[low, high]: [Point; 2]| -> f64 {
        let sides = [0, 1, 2].map(|a| f64::from((high[a] - low[a]).max(0.0)));
        sides.iter().product()
    };
    let largest = |[low, high]: [Point; 2]| (0..3).map(|a| high[a] - low[a]).fold(0.0, f32::max);
    let (mut pairs, mut same) = (0, 0);
    for (index, a) in parts.iter().enumerate() {
        for b in &parts[..index] {
            let [low, high] = [0, 1].map(|end| {
                [0, 1, 2].map(|axis| {
                    let (a, b) = (a.bounds[end][axis], b.bounds[end][axis]);
                    if end == 0 { a.max(b) } else { a.min(b) }
                })
            });
            let smaller = volume(a.bounds).min(volume(b.bounds));
            pairs += 1;
            if volume([low, high]) > smaller / 2.0 {
                let close = largest(a.bounds).min(largest(b.bounds)) * ON_PLATE;
                // The height of a printer is z.
                same += usize::from((a.bounds[0][2] - b.bounds[0][2]).abs() <= close);
            }
        }
    }
    same * 2 > pairs
}

pub(crate) fn minus(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub(crate) fn dot(a: Point, b: Point) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(crate) fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
