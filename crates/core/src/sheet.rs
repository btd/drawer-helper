//! A sheet to print, with a box for each paint to swatch and places for a neutral primer.

use std::{
    fs::{self, OpenOptions},
    io::{self, Write as _},
    path::PathBuf,
};

use image::{DynamicImage, GrayImage};

use crate::{
    catalogue::{Lookup, PaintRef, ProductType, ResolvedPaint, look_up},
    file::DataError,
    message::ReferenceProblem,
    projects::ProjectStore,
    render::RenderError,
    shelf::{ShelfError, ShelfStore, no_match},
    swatches::{PaintId, Reference, Swatches, Truth},
};

pub mod code;
pub mod find;
pub mod found;
mod page;
mod pdf;

pub use page::MOST;

/// A box with a lighter primer could not be told from an empty one.
const LIGHTEST_PRIMER: f64 = 85.0;
/// Little light comes back from a darker one, so a small error in the photo changes every colour.
const DARKEST_PRIMER: f64 = 25.0;
const FOLDER: &str = "swatch-sheets";
pub const NOTE: &str = "Paint each box so that no paper shows through. Let it dry. Take a photo of the whole page in even light.";

/// What is printed.
#[derive(Clone, Debug)]
pub struct SwatchSheet {
    pub primer: ResolvedPaint,
    pub paints: Vec<ResolvedPaint>,
    /// The text at the top.
    pub note: String,
}

/// What a caller wants to print. What is left out has a default.
#[derive(Clone, Debug, Default)]
pub struct SheetRequest {
    pub paints: Vec<PaintRef>,
    pub primer: Option<PaintRef>,
    pub note: Option<String>,
}

/// Why a paint cannot show the light on a sheet.
fn primer_problem(paint: &ResolvedPaint, truth: &Truth<'_>) -> Option<String> {
    if !matches!(
        paint.product_type,
        ProductType::Primer | ProductType::Matte | ProductType::Satin
    ) {
        return Some("is not a matt paint".into());
    }
    let reference = Reference::of_paint(PaintId::of(paint));
    match truth.of(&reference) {
        Ok((colour, _)) if colour.l >= LIGHTEST_PRIMER => {
            Some("is too light: a box with it looks like an empty one".into())
        }
        Ok((colour, _)) if colour.l >= DARKEST_PRIMER => None,
        Ok(_) | Err(ReferenceProblem::TooDark) => Some("is too dark to show the light".into()),
        Err(problem) => Some(problem.to_string()),
    }
}

/// The owned paints that can show the light, primers first, and the one to propose.
fn primers<'a>(
    paints: &'a [ResolvedPaint],
    swatches: &Swatches,
) -> (Vec<&'a ResolvedPaint>, Option<&'a ResolvedPaint>) {
    let truth = Truth::new(swatches, paints);
    let owned = paints.iter().filter(|p| p.owned);
    let mut fitting: Vec<_> = owned
        .filter(|p| primer_problem(p, &truth).is_none())
        .collect();
    fitting.sort_by_key(|p| p.product_type != ProductType::Primer);
    let last = swatches.photos.last().and_then(|photo| {
        let used = photo.references.iter().filter_map(|r| r.paint.as_ref());
        let mut used = used.filter_map(|id| {
            let mut fitting = fitting.iter().copied();
            fitting.find(|p| p.is_same(&id.vendor, &id.code))
        });
        used.next()
    });
    let mut real = fitting
        .iter()
        .copied()
        .filter(|p| p.product_type == ProductType::Primer);
    let only = real.next().filter(|_| real.next().is_none());
    (fitting, last.or(only))
}

impl ShelfStore {
    /// The owned paints that can show the light on a sheet, and the one to propose.
    pub fn sheet_primers(&self) -> Result<(Vec<ResolvedPaint>, Option<ResolvedPaint>), ShelfError> {
        let shelf = self.read()?;
        let swatches = self.read_swatches(&shelf)?;
        let paints = self.resolve(&shelf, &swatches)?;
        let (fitting, proposed) = primers(&paints, &swatches);
        let fitting = fitting.into_iter().cloned().collect();
        Ok((fitting, proposed.cloned()))
    }

    /// Checks what is wanted and adds what is left out. Without paints, those that are worth a
    /// swatch for the projects.
    pub fn sheet(
        &self,
        request: &SheetRequest,
        projects: &ProjectStore,
    ) -> Result<SwatchSheet, ShelfError> {
        let shelf = self.read()?;
        let swatches = self.read_swatches(&shelf)?;
        let paints = self.resolve(&shelf, &swatches)?;
        let refused = |text: String| ShelfError::Request(text.into());
        let owned = |wanted: &PaintRef| match look_up(&paints, wanted) {
            Lookup::One(paint) if paint.owned => Ok(paint),
            Lookup::One(paint) => Err(refused(format!(
                "{} is not owned. Only owned paints can be on a sheet",
                paint.label()
            ))),
            other => Err(ShelfError::Request(no_match(wanted, &other).into())),
        };

        let primer = match &request.primer {
            Some(wanted) => {
                let paint = owned(wanted)?;
                if let Some(why) = primer_problem(paint, &Truth::new(&swatches, &paints)) {
                    let name = paint.label();
                    return Err(refused(format!(
                        "{name} cannot be the primer of a sheet: it {why}. A neutral grey one is needed"
                    )));
                }
                paint
            }
            None => {
                let proposed = primers(&paints, &swatches).1;
                proposed.ok_or_else(|| refused(no_primer(&paints, &swatches)))?
            }
        };

        let mut chosen: Vec<ResolvedPaint> = Vec::new();
        for wanted in &request.paints {
            let paint = owned(wanted)?;
            let is_same = |p: &ResolvedPaint| p.is_same(&paint.vendor, &paint.code);
            if is_same(primer) {
                let name = paint.label();
                return Err(refused(format!(
                    "{name} is the primer of the sheet already. Leave it out of paints"
                )));
            }
            if chosen.iter().any(is_same) {
                return Err(refused(format!("{} is given twice", paint.label())));
            }
            chosen.push(paint.clone());
        }
        if request.paints.is_empty() {
            let worth = projects.worth_a_swatch(&paints)?;
            chosen = worth.into_iter().map(|w| w.paint).collect();
            chosen.retain(|p| !p.is_same(&primer.vendor, &primer.code));
            if chosen.is_empty() {
                return Err(refused(
                    "no paint is worth a swatch for the projects now. Name the paints for the sheet"
                        .into(),
                ));
            }
        }

        let note = request.note.as_deref().unwrap_or(NOTE).trim().to_owned();
        if page::note_lines(&note).is_none() {
            return Err(refused(
                "the note is too long for the page. Use at most 300 letters".into(),
            ));
        }
        Ok(SwatchSheet {
            primer: primer.clone(),
            paints: chosen,
            note,
        })
    }

    /// Writes a new file in the data folder.
    pub fn save_sheet(&self, sheet: &SwatchSheet) -> Result<PathBuf, ShelfError> {
        let pages: Result<Vec<_>, _> = (0..sheet.pages()).map(|p| sheet.page(p)).collect();
        let pages = pages.map_err(|e| ShelfError::Request(e.to_string().into()))?;
        let folder = self.folder().join(FOLDER);
        let not_saved = |source: io::Error| DataError::Save {
            file: folder.display().to_string(),
            content: "sheets are",
            source,
        };
        fs::create_dir_all(&folder).map_err(not_saved)?;
        let day = jiff::ZonedDateTime::now().date();
        for number in 1.. {
            let more = if number == 1 {
                String::new()
            } else {
                format!("-{number}")
            };
            let path = folder.join(format!("swatch-sheet-{day}{more}.pdf"));
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(mut file) => {
                    file.write_all(&pdf::write(&pages)).map_err(not_saved)?;
                    return Ok(path);
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
                Err(e) => return Err(not_saved(e)),
            }
        }
        unreachable!("there is always another number")
    }
}

fn no_primer(paints: &[ResolvedPaint], swatches: &Swatches) -> String {
    let (fitting, _) = primers(paints, swatches);
    if !fitting.is_empty() {
        let names: Vec<_> = fitting.iter().map(|p| p.label()).collect();
        return format!(
            "which paint shows the light? Ask the user, and name one as primer: {}",
            names.join("; ")
        );
    }
    let truth = Truth::new(swatches, paints);
    let mut text =
        "a sheet needs an owned neutral grey primer, to see the light in the photo".to_owned();
    let own = paints
        .iter()
        .filter(|p| p.owned && p.product_type == ProductType::Primer);
    for paint in own {
        if let Some(why) = primer_problem(paint, &truth) {
            text += &format!(". {} {why}", paint.label());
        }
    }
    text
}

/// Height in pixels at which a page is shown.
pub const PREVIEW: u32 = 1400;

/// A page in this height, to look at.
pub fn preview(page: &GrayImage, highest: u32) -> GrayImage {
    let (width, height) = page.dimensions();
    let wide = (f64::from(width) * f64::from(highest) / f64::from(height)).round() as u32;
    image::imageops::resize(page, wide, highest, image::imageops::FilterType::Triangle)
}

pub fn to_png(page: &GrayImage) -> Result<Vec<u8>, RenderError> {
    let mut bytes = io::Cursor::new(Vec::new());
    DynamicImage::ImageLuma8(page.clone())
        .write_to(&mut bytes, image::ImageFormat::Png)
        .map_err(|e| RenderError::new(e.to_string()))?;
    Ok(bytes.into_inner())
}
