//! What can go wrong or needs attention, as values with their English text. Clients in another
//! language match on the values.

use std::fmt::{Display, Formatter, Result};

use serde::Serialize;

use crate::{
    colour::Direction,
    photo::{Area, MIN_PIXELS, NEUTRAL_CHROMA},
    solver::{MAX_DROPS, MAX_PAINTS},
};

/// Why a picture cannot be used. `detail` is what the system or the decoder reports.
#[derive(Clone, Debug, PartialEq)]
pub enum PictureProblem {
    NotOpened {
        file: String,
        detail: String,
        /// A Windows program got a Linux path.
        linux_path: bool,
    },
    Unsupported {
        file: String,
    },
    Unreadable {
        file: String,
        detail: String,
    },
    CopyChanged {
        file: String,
    },
    CopyMissing {
        file: String,
        detail: String,
    },
    /// The file with the shape in a picture of a model. Without detail, it was changed.
    ShapeMissing {
        file: String,
        detail: Option<String>,
    },
    /// Nobody asked for it.
    Skipped,
}

impl Display for PictureProblem {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        match self {
            Self::NotOpened {
                file,
                detail,
                linux_path,
            } => {
                write!(f, "cannot open {file}: {detail}")?;
                if *linux_path {
                    f.write_str(
                        ". This is a Windows program. In WSL, convert the path with wslpath -w first",
                    )?;
                }
                Ok(())
            }
            Self::Unsupported { file } => write!(
                f,
                "{file} is not in a supported format. Use JPEG, PNG or WebP. Export a HEIC photo as JPEG first"
            ),
            Self::Unreadable { file, detail } => {
                write!(f, "cannot read the picture in {file}: {detail}")
            }
            Self::CopyChanged { file } => write!(
                f,
                "{file} was changed or damaged. Adding the original file again repairs it"
            ),
            Self::CopyMissing { file, detail } => write!(
                f,
                "cannot open {file}: {detail}. Adding the original file again repairs it"
            ),
            Self::ShapeMissing { file, detail } => {
                match detail {
                    Some(detail) => write!(f, "cannot open {file}: {detail}")?,
                    None => write!(f, "{file} was changed or damaged")?,
                }
                f.write_str(". Adding the same view of the model again repairs it. Until then, outlines still work, but places do not")
            }
            Self::Skipped => f.write_str("it was not opened"),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum AreaProblem {
    Invalid(Area),
    TooSmall { area: Area, width: u32, height: u32 },
}

impl Display for AreaProblem {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        match self {
            Self::Invalid(area) => write!(
                f,
                "area {:?} is not valid. Give [left, top, right, bottom] as fractions from 0 to 1 of the upright photo, for example [0.41, 0.49, 0.56, 0.55]",
                area.0
            ),
            Self::TooSmall {
                area,
                width,
                height,
            } => write!(
                f,
                "area {:?} is too small. Its inner part must have at least {MIN_PIXELS} × {MIN_PIXELS} pixels, but has {width} × {height}",
                area.0
            ),
        }
    }
}

/// Why a photo cannot be measured as a printed swatch sheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SheetProblem {
    NoSheet,
    CornerMissing,
    SeveralSheets,
    NewerSheet,
    /// It is a sheet, but its code cannot be read.
    Unreadable,
    /// None of the places for the primer can be used.
    NoPrimer,
}

impl Display for SheetProblem {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        f.write_str(match self {
            Self::NoSheet => {
                "no printed swatch sheet was found in the photo. Name the places instead, with references and tiles. Example of a tile: {\"paint\": {\"vendor\": \"Vallejo\", \"code\": \"72.021\"}, \"area\": [0.41, 0.49, 0.56, 0.55]}"
            }
            Self::CornerMissing => {
                "one corner of the sheet is not in the photo, or its black disc is covered. Take the photo again with the whole page"
            }
            Self::SeveralSheets => "there are several sheets in the photo. Take one photo of each",
            Self::NewerSheet => {
                "the sheet was made by a newer version of this program. Update the program"
            }
            Self::Unreadable => {
                "the code of the sheet cannot be read. Take the photo again from closer and in focus"
            }
            Self::NoPrimer => {
                "no place for the primer on the sheet can be used. Paint one of the corner boxes with it, or give something neutral in the photo as a reference"
            }
        })
    }
}

/// Why something cannot serve as the neutral reference of a photo.
#[derive(Clone, Debug, PartialEq)]
pub enum ReferenceProblem {
    Area(AreaProblem),
    NoMatch(NoMatch),
    OverexposedInPhoto,
    DarkInPhoto,
    NoColour,
    /// With its chroma.
    NotNeutral(f64),
    TooDark,
    /// The call itself is wrong.
    Input(&'static str),
}

impl ReferenceProblem {
    /// Whether the text is a sentence of its own, and not one about the reference.
    fn stands_alone(&self) -> bool {
        matches!(self, Self::Area(_) | Self::NoMatch(_) | Self::Input(_))
    }
}

impl Display for ReferenceProblem {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        match self {
            Self::Area(problem) => problem.fmt(f),
            Self::NoMatch(problem) => problem.fmt(f),
            Self::OverexposedInPhoto => f.write_str(
                "is overexposed. Take the photo with less light or a shorter exposure",
            ),
            Self::DarkInPhoto => {
                f.write_str("is too dark in the photo. Take the photo with more light")
            }
            Self::NoColour => f.write_str(
                "has no colour value. Give colour instead of paint, or set its measured_colour with shelf_update",
            ),
            Self::NotNeutral(chroma) => write!(
                f,
                "is not neutral: its chroma is {chroma:.1}, and at most {NEUTRAL_CHROMA} is allowed. Use a grey, white or black area"
            ),
            Self::TooDark => f.write_str("is too dark. Use a lighter neutral area"),
            Self::Input(text) => f.write_str(text),
        }
    }
}

/// Why a saved reading cannot be used.
#[derive(Clone, Debug, PartialEq)]
pub struct ReadingProblem {
    /// Name of the reference that cannot be used.
    pub reference: String,
    pub problem: ReferenceProblem,
}

impl Display for ReadingProblem {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        write!(f, "the reference {} {}", self.reference, self.problem)
    }
}

/// A paint that was asked for and is not exactly one known paint.
#[derive(Clone, Debug, PartialEq)]
pub enum NoMatch {
    Several {
        wanted: String,
        paints: Vec<String>,
    },
    /// With the most similar paints.
    Unknown {
        wanted: String,
        closest: Vec<String>,
    },
}

impl Display for NoMatch {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        match self {
            Self::Several { wanted, paints } => write!(
                f,
                "\"{wanted}\" matches {} paints: {}. Give the code",
                paints.len(),
                paints.join("; ")
            ),
            Self::Unknown { wanted, closest } if closest.is_empty() => write!(
                f,
                "no paint matches \"{wanted}\". Search with paint_search, or add it with shelf_add and details"
            ),
            Self::Unknown { wanted, closest } => write!(
                f,
                "no paint matches \"{wanted}\". Closest: {}. To add a paint that is not in the catalogue, use shelf_add with details",
                closest.join("; ")
            ),
        }
    }
}

/// Why a tile was not measured, or why it is not settled which paint it is.
#[derive(Clone, Debug, PartialEq)]
pub enum TileProblem {
    Area(AreaProblem),
    Overexposed,
    TooDark,
    IsReference,
    NoMatch(NoMatch),
    Mix(MixProblem),
}

/// Why drops of paints are not a mix that can be measured.
#[derive(Clone, Debug, PartialEq)]
pub enum MixProblem {
    PaintToo,
    /// With the number of paints.
    Paints(usize),
    Twice(String),
    Drops,
    /// Why they do not belong together.
    Series(String),
    NotMixable {
        paint: String,
        product_type: &'static str,
    },
    NoColour(String),
}

impl Display for MixProblem {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        match self {
            Self::PaintToo => f.write_str("a tile is either a paint or a mix. Give one of them"),
            Self::Paints(1) => f.write_str(
                "a mix has at least 2 paints. Give a single paint as paint, without drops",
            ),
            Self::Paints(count) => {
                write!(
                    f,
                    "the mix has {count} paints, but a mix has at most {MAX_PAINTS}"
                )
            }
            Self::Twice(paint) => write!(f, "{paint} is in the mix twice. Add its drops together"),
            Self::Drops => write!(
                f,
                "drops are whole numbers from 1, and a mix has at most {MAX_DROPS} in all. Give the smallest drops with the same proportions"
            ),
            Self::Series(why) => f.write_str(why),
            Self::NotMixable {
                paint,
                product_type,
            } => write!(
                f,
                "{paint} is {product_type} and cannot be mixed. Measure what it looks like alone"
            ),
            Self::NoColour(paint) => write!(
                f,
                "{paint} has no colour value. Measure it first, it can be in the same photo"
            ),
        }
    }
}

impl Display for TileProblem {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        match self {
            Self::Area(problem) => problem.fmt(f),
            Self::Overexposed => {
                f.write_str("overexposed. Take the photo with less light, or avoid the glare")
            }
            Self::TooDark => {
                f.write_str("too dark in the photo to measure. Take the photo with more light")
            }
            Self::IsReference => {
                f.write_str("this paint is a reference of the photo, so it cannot be measured here")
            }
            Self::NoMatch(problem) => problem.fmt(f),
            Self::Mix(problem) => problem.fmt(f),
        }
    }
}

/// What to know about the colours measured in a photo.
#[derive(Clone, Debug, PartialEq)]
pub enum MeasureWarning {
    OtherProfile,
    /// The colour of this reference is only known from its chart.
    ChartReference(String),
    EstimatedReference(String),
    UnevenLight,
    OneReference,
    /// Most colours differ from their chart in the same direction.
    Drift {
        direction: Direction,
        /// Paints that moved that way.
        moved: usize,
        paints: usize,
        /// Names of the references.
        reference: String,
    },
}

impl Display for MeasureWarning {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        match self {
            Self::OtherProfile => f.write_str(
                "The photo has another colour profile than sRGB, so colours can be off. Export it as sRGB next time.",
            ),
            Self::ChartReference(name) => write!(
                f,
                "The colour of {name} is only known from its chart. Measure it with a grey card, or set its measured_colour."
            ),
            Self::EstimatedReference(name) => write!(
                f,
                "The colour of the reference ({name}) is an estimate. A reference with a known colour helps next time."
            ),
            Self::UnevenLight => f.write_str(
                "The light is uneven across the card. Turn the card or move the lamp away next time.",
            ),
            Self::OneReference => f.write_str(
                "With one reference area, light that changes across the card is not seen. Name one at each end next time.",
            ),
            Self::Drift {
                direction,
                moved,
                paints,
                reference,
            } => write!(
                f,
                "{moved} of {paints} colours are {} than their chart. The reference ({reference}) may have another colour than assumed. Compare a dry swatch with the image before saving.",
                direction.name()
            ),
        }
    }
}

/// A detail that is needed to add a paint that is not in the catalogue.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Missing {
    Vendor,
    Code,
    Name,
    ProductType,
    ChartColour,
}

impl Display for Missing {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        f.write_str(match self {
            Self::Vendor => "vendor",
            Self::Code => "code",
            Self::Name => "name",
            Self::ProductType => "product_type",
            Self::ChartColour => "chart_colour",
        })
    }
}

/// Why a file of a model cannot be shown.
#[derive(Clone, Debug, PartialEq)]
pub enum StlProblem {
    NotOpened(String),
    Empty,
    /// It is neither a binary nor a text STL.
    NotStl,
    /// It ends before the last triangle.
    CutOff,
    NotNumbers,
}

impl Display for StlProblem {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        match self {
            Self::NotOpened(detail) => write!(f, "it cannot be opened: {detail}"),
            Self::Empty => f.write_str("it has no surfaces"),
            Self::NotStl => f.write_str("it is not an STL file"),
            Self::CutOff => f.write_str("it is damaged: it ends too early"),
            Self::NotNumbers => f.write_str("it is damaged: some corners are not numbers"),
        }
    }
}

/// A file of a model that is left out, and why.
#[derive(Clone, Debug, PartialEq)]
pub struct Unread {
    pub file: String,
    pub problem: StlProblem,
}

/// Why a model or a view of it cannot be shown.
#[derive(Clone, Debug, PartialEq)]
pub enum ModelProblem {
    Folder {
        folder: String,
        detail: String,
        /// The same folder as this system would name it, if it has a path of the other one.
        other: Option<String>,
    },
    NotFullPath(String),
    NoStl {
        folder: String,
        /// Endings of other files there, such as "3mf".
        kinds: Vec<String>,
        /// Folders in it with STL files, and how many.
        below: Vec<(String, usize)>,
    },
    /// The folder has no such STL file.
    UnknownFile {
        file: String,
        known: Vec<String>,
    },
    TooLarge {
        bytes: u64,
        triangles: u64,
    },
    NothingReadable(Vec<Unread>),
    UnknownPart {
        part: String,
        known: Vec<String>,
    },
    AllHidden,
    /// Only a call by an agent can cause it.
    Input(String),
}

impl Display for ModelProblem {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        match self {
            Self::Folder {
                folder,
                detail,
                other,
            } => {
                write!(f, "cannot open the folder {folder}: {detail}")?;
                match other {
                    Some(other) => write!(f, ". On this system it may be {other}"),
                    None => Ok(()),
                }
            }
            Self::NotFullPath(folder) => {
                write!(f, "{folder} is not a full path of a folder")
            }
            Self::NoStl {
                folder,
                kinds,
                below,
            } => {
                write!(f, "there are no STL files in {folder}")?;
                if !kinds.is_empty() {
                    write!(
                        f,
                        ". It has .{} files, but only STL can be read",
                        kinds.join(", .")
                    )?;
                }
                if !below.is_empty() {
                    let below = below
                        .iter()
                        .map(|(name, count)| format!("{name} ({count})"));
                    let below: Vec<_> = below.collect();
                    write!(
                        f,
                        ". These folders in it have STL files: {}",
                        below.join(", ")
                    )?;
                }
                Ok(())
            }
            Self::UnknownFile { file, known } => write!(
                f,
                "there is no STL file \"{file}\". The folder has: {}",
                known.join(", ")
            ),
            Self::TooLarge { bytes, triangles } => write!(
                f,
                "the model is too large: {:.1} GB and {:.1} million triangles, and at most {} GB and {} million can be shown. Name fewer files with files",
                *bytes as f64 / 1e9,
                *triangles as f64 / 1e6,
                crate::stl::MOST_BYTES / 1_000_000_000,
                crate::stl::MOST_TRIANGLES / 1_000_000
            ),
            Self::NothingReadable(files) => {
                let files = files.iter().map(|u| format!("{}: {}", u.file, u.problem));
                let files: Vec<_> = files.collect();
                write!(f, "no file can be read. {}", files.join(". "))
            }
            Self::UnknownPart { part, known } => write!(
                f,
                "there is no part \"{part}\". The parts are: {}",
                known.join(", ")
            ),
            Self::AllHidden => f.write_str("all parts are hidden. Show at least one"),
            Self::Input(text) => f.write_str(text),
        }
    }
}

impl From<ModelProblem> for String {
    fn from(problem: ModelProblem) -> Self {
        problem.to_string()
    }
}

/// Why a request was refused. Nothing was changed then.
#[derive(Clone, Debug, PartialEq)]
pub enum Problem {
    Picture(PictureProblem),
    Reference {
        /// Number in the request, from 1.
        number: usize,
        name: Option<String>,
        problem: ReferenceProblem,
    },
    NoMatch(NoMatch),
    Sheet(SheetProblem),
    /// With the reason for each tile.
    NoTileMeasured(String),
    NothingToSave(String),
    /// A project was changed since it was read.
    ProjectChanged(String),
    /// There is no change of this project that could be taken back.
    NothingToUndo(String),
    /// Taking a change back would give a project a name that another one has now.
    FormerNameUsed(String),
    /// What is saved from this photo changed since it was read.
    PhotoChanged(String),
    /// Only a call by an agent can cause it.
    Call(String),
}

impl Display for Problem {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        match self {
            Self::Picture(problem) => problem.fmt(f),
            Self::Reference {
                number,
                name,
                problem,
            } => {
                write!(f, "reference {number}")?;
                if let Some(name) = name {
                    write!(f, " ({name})")?;
                }
                let between = if problem.stands_alone() { ":" } else { "" };
                write!(f, "{between} {problem}")
            }
            Self::NoMatch(problem) => problem.fmt(f),
            Self::Sheet(problem) => problem.fmt(f),
            Self::NoTileMeasured(reasons) => write!(f, "no tile can be measured.\n{reasons}"),
            Self::NothingToSave(reasons) => {
                write!(f, "nothing to save, and nothing was changed. {reasons}")
            }
            Self::ProjectChanged(name) => write!(
                f,
                "\"{name}\" was changed since it was read, or the revision is wrong. Nothing was changed. Open it again with project_open"
            ),
            Self::NothingToUndo(name) => write!(
                f,
                "\"{name}\" has nothing to take back. Only its last change can be taken back, and only if it was made with this program"
            ),
            Self::FormerNameUsed(name) => write!(
                f,
                "before the last change the project was called \"{name}\", and another project has this name now. Nothing was changed. Rename the other one first"
            ),
            Self::PhotoChanged(file) => write!(
                f,
                "what is saved from {file} was changed since it was read, or its revision is missing. Nothing was saved. Look at the saved state with swatch_list and photo first, then send its revision"
            ),
            Self::Call(text) => f.write_str(text),
        }
    }
}

impl From<String> for Problem {
    fn from(text: String) -> Self {
        Self::Call(text)
    }
}

impl From<&str> for Problem {
    fn from(text: &str) -> Self {
        Self::Call(text.into())
    }
}

impl From<PictureProblem> for Problem {
    fn from(problem: PictureProblem) -> Self {
        Self::Picture(problem)
    }
}

impl From<NoMatch> for Problem {
    fn from(problem: NoMatch) -> Self {
        Self::NoMatch(problem)
    }
}

impl From<PictureProblem> for String {
    fn from(problem: PictureProblem) -> Self {
        problem.to_string()
    }
}

impl From<AreaProblem> for String {
    fn from(problem: AreaProblem) -> Self {
        problem.to_string()
    }
}
