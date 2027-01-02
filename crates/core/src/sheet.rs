//! A sheet to print, with a box for each paint to swatch and places for a neutral primer.

use std::{
    fs::{self, OpenOptions},
    io::{self, Write as _},
    path::PathBuf,
};

use image::{DynamicImage, GrayImage};

use crate::{
    advice::{Ingredient, in_drops},
    catalogue::{Lookup, PaintRef, ProductType, ResolvedPaint, look_up},
    file::DataError,
    measure::{as_written, read_mix},
    message::ReferenceProblem,
    project::OwnIngredient,
    projects::{ProjectMix, ProjectStore},
    render::RenderError,
    shelf::{ShelfError, ShelfStore, no_match},
    swatches::{PaintId, Part, Reference, Swatches, Truth, mix_key},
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

/// Instead of `NOTE`, if there are mixes.
pub const NOTE_WITH_MIXES: &str = "Paint each box so that no paper shows through. Mix the drops of a box well, and do not thin them. Let it dry. Take a photo of the whole page in even light.";

/// What is in a box.
#[derive(Clone, Debug, PartialEq)]
pub enum Content {
    Paint(PaintId),
    Mix(Vec<Part>),
}

/// What is printed.
#[derive(Clone, Debug)]
pub struct SwatchSheet {
    pub primer: ResolvedPaint,
    pub paints: Vec<ResolvedPaint>,
    /// Their boxes come after those of the paints.
    pub mixes: Vec<Vec<Ingredient>>,
    /// Those of the paints that have a box because of a mix.
    pub added: Vec<PaintId>,
    /// The text at the top.
    pub note: String,
}

impl SwatchSheet {
    /// Paints of the mixes that have no box although nobody measured them.
    pub fn not_measured(&self) -> Vec<&ResolvedPaint> {
        let on_it = |paint: &ResolvedPaint| {
            let mut all = self.paints.iter().chain([&self.primer]);
            all.any(|p| p.is_same(&paint.vendor, &paint.code))
        };
        let mut missing: Vec<&ResolvedPaint> = Vec::new();
        for paint in self.mixes.iter().flatten().map(|i| &i.paint) {
            let is_new = !missing
                .iter()
                .any(|p| p.is_same(&paint.vendor, &paint.code));
            if is_new && !paint.is_measured() && !on_it(paint) {
                missing.push(paint);
            }
        }
        missing
    }

    fn add_paints_of_mixes(&mut self) {
        let missing: Vec<_> = self.not_measured().into_iter().cloned().collect();
        self.added.extend(missing.iter().map(PaintId::of));
        self.paints.extend(missing);
    }
}

/// What a caller wants to print. What is left out has a default.
#[derive(Clone, Debug, Default)]
pub struct SheetRequest {
    /// With a list, also an empty one, the sheet has exactly what is asked for.
    pub paints: Option<Vec<PaintRef>>,
    pub mixes: Vec<Vec<OwnIngredient>>,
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

    /// Checks what is wanted and adds what is left out. Without paints and mixes, those that are
    /// worth a swatch for the projects. Without paints, also those of the mixes that nobody measured.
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
        for wanted in request.paints.iter().flatten() {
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
        let mut mixes: Vec<Vec<Ingredient>> = Vec::new();
        let key = |mix: &[Ingredient]| mix_key(&mix.iter().map(Part::of).collect::<Vec<_>>());
        for wanted in &request.mixes {
            let mix = read_mix(wanted, &paints)
                .map_err(|(problem, _)| refused(format!("{}: {problem}", as_written(wanted))))?;
            if let Some(other) = mix.iter().find(|i| !i.paint.owned) {
                return Err(refused(format!(
                    "{} is not owned. Only mixes of owned paints can be on a sheet",
                    other.paint.label()
                )));
            }
            if mixes.iter().any(|own| key(own) == key(&mix)) {
                return Err(refused(format!("{} is given twice", in_drops(&mix))));
            }
            mixes.push(mix);
        }
        if request.paints.is_none() && mixes.is_empty() {
            let worth = projects.worth_a_swatch(&paints)?;
            chosen = worth.into_iter().map(|w| w.paint).collect();
            chosen.retain(|p| !p.is_same(&primer.vendor, &primer.code));
            let own = projects.mixes(&paints)?;
            let proposed = ProjectMix::proposed(&own).map(|at| own[at].ingredients.clone());
            mixes.extend(proposed);
            if chosen.is_empty() && mixes.is_empty() {
                return Err(refused(
                    "no paint or mix is worth a swatch for the projects now. Name the paints for the sheet"
                        .into(),
                ));
            }
        }

        let default_note = if mixes.is_empty() {
            NOTE
        } else {
            NOTE_WITH_MIXES
        };
        let note = request.note.as_deref().unwrap_or(default_note);
        let note = note.trim().to_owned();
        if page::note_lines(&note).is_none() {
            return Err(refused(
                "the note is too long for the page. Use at most 300 letters".into(),
            ));
        }
        let mut sheet = SwatchSheet {
            primer: primer.clone(),
            paints: chosen,
            mixes,
            added: Vec::new(),
            note,
        };
        if request.paints.is_none() {
            sheet.add_paints_of_mixes();
        }
        Ok(sheet)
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
