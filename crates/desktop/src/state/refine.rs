//! Refining colours with a photo: its neutral areas, its paints, and what is asked next.

use std::sync::Arc;

use image::RgbImage;
use paint_core::{
    catalogue::ResolvedPaint,
    colour::Colour,
    measure::{Measurement, Outcome as TileOutcome, ReferenceInput, Tile, TileInput},
    message::{MeasureWarning, PictureProblem, Problem, SheetProblem},
    photo::{Area, Picture},
    projects::DataError,
    sheet::found::{BoxState, FoundSheet},
    swatches::{Photo, Reference},
};

use super::Place;
use crate::work::{Draft, Opened, Outcome, PaintId};

/// Colours that are assumed for things without a known one.
const WHITE: &str = "#F0F0F0";
const GREY: &str = "#808080";
/// How they are named in the file. The app shows them translated.
pub const WHITE_LABEL: &str = "white paper";
pub const GREY_LABEL: &str = "looks grey";

/// What a neutral area shows.
#[derive(Clone, Debug, PartialEq)]
pub enum Neutral {
    Paint(PaintId),
    White,
    Grey,
    /// Something that the agent described, such as a grey card.
    Other {
        colour: Colour,
        label: Option<String>,
        estimated: Option<bool>,
    },
}

impl Neutral {
    pub fn of(reference: &Reference) -> Self {
        if let Some(paint) = &reference.paint {
            return Self::Paint(PaintId {
                vendor: paint.vendor.clone(),
                code: paint.code.clone(),
            });
        }
        let is = |kind: &Self| {
            let input = kind.input(reference.area);
            (&input.colour, &input.label, &input.estimated)
                == (&reference.colour, &reference.label, &reference.estimated)
        };
        let known = [Self::White, Self::Grey].into_iter().find(is);
        known.unwrap_or_else(|| Self::Other {
            colour: reference.colour.clone().expect("a paint or a colour"),
            label: reference.label.clone(),
            estimated: reference.estimated,
        })
    }

    fn input(&self, area: Area) -> ReferenceInput {
        let guessed = |colour: &str, label: &str| ReferenceInput {
            colour: Some(Colour::Hex(colour.into())),
            label: Some(label.into()),
            estimated: Some(true),
            area,
            ..Default::default()
        };
        match self {
            Self::Paint(paint) => ReferenceInput {
                paint: Some(paint.to_ref()),
                area,
                ..Default::default()
            },
            Self::White => guessed(WHITE, WHITE_LABEL),
            Self::Grey => guessed(GREY, GREY_LABEL),
            Self::Other {
                colour,
                label,
                estimated,
            } => ReferenceInput {
                paint: None,
                colour: Some(colour.clone()),
                label: label.clone(),
                estimated: *estimated,
                area,
            },
        }
    }

    pub fn is_guess(&self) -> bool {
        match self {
            Self::Paint(_) => false,
            Self::White | Self::Grey => true,
            Self::Other { estimated, .. } => *estimated == Some(true),
        }
    }
}

/// The choice of what a neutral area shows. Which paint it is comes from the typed name.
#[derive(Clone, Debug, PartialEq)]
pub enum Choice {
    Paint,
    Is(Neutral),
}

impl Choice {
    fn of(neutral: &Neutral) -> Self {
        match neutral {
            Neutral::Paint(_) => Self::Paint,
            other => Self::Is(other.clone()),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct NeutralPlace {
    pub area: Area,
    pub what: Neutral,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PaintPlace {
    pub area: Area,
    pub paint: PaintId,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Places {
    pub neutral: Vec<NeutralPlace>,
    pub paints: Vec<PaintPlace>,
}

impl Places {
    fn of(photo: &Photo) -> Self {
        let neutral = photo.references.iter().map(|r| NeutralPlace {
            area: r.area,
            what: Neutral::of(r),
        });
        let paints = photo.readings.iter().map(|r| PaintPlace {
            area: r.area,
            paint: PaintId {
                vendor: r.vendor.clone(),
                code: r.code.clone(),
            },
        });
        Self {
            neutral: neutral.collect(),
            paints: paints.collect(),
        }
    }
}

/// A box of the printed page in the photo.
#[derive(Clone, Debug, PartialEq)]
pub struct SheetBox {
    pub place: PaintPlace,
    pub state: BoxState,
}

/// What the next click in the photo or the next answer is about.
#[derive(Clone, Debug, PartialEq)]
pub enum Task {
    /// Something neutral has to be clicked.
    Neutral,
    ChangeNeutral(usize),
    /// A paint has to be clicked.
    Paint,
    /// Which paint is at this place? With its number if it was answered before.
    Which(Area, Option<usize>),
}

/// What has to be done after a change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[must_use]
pub enum Next {
    Nothing,
    Measure,
    /// The light changed, so the picture has to be drawn again too.
    Correct,
}

#[derive(Clone, Debug)]
pub enum RefineProblem {
    Picture(PictureProblem),
    Data(Arc<DataError>),
    /// The choice of a file could not be shown.
    NoDialog(String),
    /// "A paint" is chosen, but not which one.
    WhichNeutral,
    /// The neutral area shows a paint that is measured in the same photo.
    AlreadyMeasured(PaintId),
    IsNeutral,
}

/// Where the user wanted to go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Goal {
    Place(Place),
    Search,
    Close,
}

#[derive(Debug)]
pub struct Refine {
    /// Only this paint is measured, so nobody asks which one it is.
    pub only: Option<PaintId>,
    pub is_opening: bool,
    pub photo: Option<OpenPhoto>,
    pub problem: Option<RefineProblem>,
    /// Asks what to do with measurements that are not saved.
    pub leaving: Option<Goal>,
    pub is_saving: bool,
}

#[derive(Debug)]
pub struct OpenPhoto {
    pub picture: Arc<Picture>,
    /// Reduced and not corrected.
    pub view: Arc<RgbImage>,
    pub places: Places,
    /// The boxes of the printed page, if the photo shows one.
    pub sheet: Option<Vec<SheetBox>>,
    /// Why the page in the photo cannot be used.
    sheet_problem: Option<SheetProblem>,
    /// What is saved from this photo.
    saved: Places,
    pub revision: Option<String>,
    /// The neutral areas that worked last.
    working: Vec<NeutralPlace>,
    pub task: Task,
    pub choice: Choice,
    /// The paint that was the neutral area last.
    pub last_paint: Option<PaintId>,
    /// What the agent described last, as a further choice.
    pub other: Option<Neutral>,
    pub measurement: Option<Measurement>,
    number: u64,
    answered: u64,
}

impl Refine {
    pub fn new(only: Option<PaintId>) -> Self {
        Self {
            only,
            is_opening: false,
            photo: None,
            problem: None,
            leaving: None,
            is_saving: false,
        }
    }

    pub fn is_waiting(&self) -> bool {
        let is_measuring = |p: &OpenPhoto| p.number != p.answered;
        self.is_opening || self.is_saving || self.photo.as_ref().is_some_and(is_measuring)
    }

    pub fn is_unsaved(&self) -> bool {
        self.photo.as_ref().is_some_and(OpenPhoto::is_unsaved)
    }

    pub fn opened(&mut self, opened: Result<Opened, PictureProblem>) -> Next {
        self.is_opening = false;
        match opened {
            Ok(opened) => {
                let photo = OpenPhoto::new(opened, self.only.as_ref());
                let photo = self.photo.insert(photo);
                photo.next()
            }
            Err(problem) => {
                self.problem = Some(RefineProblem::Picture(problem));
                Next::Nothing
            }
        }
    }

    /// A press on a place of the photo. `neutral` is what the choice says.
    pub fn press(&mut self, point: [f64; 2], neutral: Option<Neutral>) -> Next {
        self.problem = None;
        let Some(photo) = &mut self.photo else {
            return Next::Nothing;
        };
        if let Some(at) = photo
            .places
            .paints
            .iter()
            .position(|p| is_in(&p.area, point))
        {
            photo.task = Task::Which(photo.places.paints[at].area, Some(at));
            return Next::Nothing;
        }
        if let Some(at) = photo
            .places
            .neutral
            .iter()
            .position(|p| is_in(&p.area, point))
        {
            photo.choice = Choice::of(&photo.places.neutral[at].what);
            photo.task = Task::ChangeNeutral(at);
            return Next::Nothing;
        }
        if photo.task != Task::Neutral
            && let Some(place) = photo.unused_box(point)
        {
            return self.take_box(&place);
        }
        let area = photo.picture.area_around(point);
        if photo.task != Task::Neutral {
            photo.task = Task::Which(area, None);
            return Next::Measure;
        }
        let Some(what) = neutral else {
            self.problem = Some(RefineProblem::WhichNeutral);
            return Next::Nothing;
        };
        if let Some(problem) = photo.is_measured(&what) {
            self.problem = Some(problem);
            return Next::Nothing;
        }
        photo.places.neutral.push(NeutralPlace { area, what });
        photo.task = Task::Paint;
        Next::Correct
    }

    /// Changes what the opened neutral area shows, if one is opened.
    pub fn is_neutral(&mut self, what: Neutral) -> Next {
        self.problem = None;
        let Some(photo) = &mut self.photo else {
            return Next::Nothing;
        };
        let Task::ChangeNeutral(at) = photo.task else {
            return Next::Nothing;
        };
        if let Some(problem) = photo.is_measured(&what) {
            self.problem = Some(problem);
            return Next::Nothing;
        }
        photo.places.neutral[at].what = what;
        Next::Correct
    }

    /// Answers which paint is at the opened place.
    pub fn is_paint(&mut self, paint: PaintId) -> Next {
        self.problem = None;
        let Some(photo) = &mut self.photo else {
            return Next::Nothing;
        };
        let Task::Which(area, at) = photo.task.clone() else {
            return Next::Nothing;
        };
        let own = Neutral::Paint(paint.clone());
        if photo.places.neutral.iter().any(|n| n.what == own) {
            self.problem = Some(RefineProblem::IsNeutral);
            return Next::Nothing;
        }
        let place = PaintPlace { area, paint };
        let Some(at) = at else {
            return self.add(place);
        };
        if let Some(own) = photo.box_at(&area) {
            own.place.paint = place.paint.clone();
        }
        photo.places.paints[at] = place;
        photo.task = Task::Paint;
        Next::Measure
    }

    fn add(&mut self, place: PaintPlace) -> Next {
        let Some(photo) = &mut self.photo else {
            return Next::Nothing;
        };
        if self.only.is_some() {
            // Pressed again because the place before was wrong. Saved ones stay.
            let saved = &photo.saved.paints;
            let keep = |p: &PaintPlace| p.paint != place.paint || saved.contains(p);
            photo.places.paints.retain(keep);
        }
        photo.places.paints.push(place);
        photo.rest();
        Next::Measure
    }

    /// This box of the printed page is painted, with the paint that is printed beside it.
    pub fn take_box(&mut self, place: &PaintPlace) -> Next {
        self.problem = None;
        self.add(place.clone())
    }

    /// Removes the opened place, or forgets it if it was never answered.
    pub fn drop_place(&mut self) -> Next {
        self.problem = None;
        let Some(photo) = &mut self.photo else {
            return Next::Nothing;
        };
        let next = match photo.task {
            Task::Which(_, at) => {
                if let Some(at) = at {
                    let removed = photo.places.paints.remove(at);
                    if let Some(own) = photo.box_at(&removed.area) {
                        own.state = BoxState::Empty;
                    }
                }
                Next::Measure
            }
            Task::ChangeNeutral(at) => {
                photo.places.neutral.remove(at);
                Next::Correct
            }
            Task::Neutral | Task::Paint => Next::Nothing,
        };
        photo.rest();
        next
    }

    /// Asks for a further neutral area.
    pub fn add_neutral(&mut self) {
        self.problem = None;
        if let Some(photo) = &mut self.photo {
            photo.task = Task::Neutral;
        }
    }

    /// Back to the clicks, without changing the opened place.
    pub fn rest(&mut self) -> Next {
        self.problem = None;
        let Some(photo) = &mut self.photo else {
            return Next::Nothing;
        };
        let had_new = matches!(photo.task, Task::Which(_, None));
        photo.rest();
        if had_new {
            Next::Measure
        } else {
            Next::Nothing
        }
    }

    /// Takes over an answer. One to an older question is dropped.
    pub fn measured(&mut self, number: u64, outcome: Outcome<Box<Measurement>>) -> Next {
        let Some(photo) = self.photo.as_mut().filter(|p| p.number == number) else {
            return Next::Nothing;
        };
        photo.answered = number;
        match outcome {
            Ok(measurement) => {
                photo.working.clone_from(&photo.places.neutral);
                photo.measurement = Some(*measurement);
                if let (Some(paint), Task::Which(area, None)) = (&self.only, &photo.task)
                    && photo.tile(area).is_some_and(|t| t.colour.is_some())
                {
                    return self.is_paint(paint.clone());
                }
                Next::Nothing
            }
            Err(error) => {
                let refused = matches!(&*error, DataError::Request(Problem::Reference { .. }));
                self.problem = Some(RefineProblem::Data(error));
                if !refused || photo.places.neutral == photo.working {
                    return Next::Nothing;
                }
                photo.places.neutral.clone_from(&photo.working);
                photo.task = Task::Neutral;
                photo.next()
            }
        }
    }

    /// Continues from what is saved by now, and keeps the user's own new places.
    pub fn load(&mut self, saved: Option<&Photo>) -> Next {
        self.problem = None;
        let Some(photo) = &mut self.photo else {
            return Next::Nothing;
        };
        let new = saved.map(Places::of).unwrap_or_default();
        let old = std::mem::replace(&mut photo.saved, new.clone());
        let own = std::mem::replace(&mut photo.places, new);
        let places = &mut photo.places;
        for place in own.neutral {
            let is_known = places.neutral.iter().any(|p| p.area == place.area);
            if !is_known && (!old.neutral.contains(&place) || saved.is_none()) {
                places.neutral.push(place);
            }
        }
        for place in own.paints {
            let is_known = places.paints.iter().any(|p| p.area == place.area);
            if !is_known && !old.paints.contains(&place) {
                places.paints.push(place);
            }
        }
        photo.revision = saved.map(Photo::revision);
        photo.rest();
        photo.next()
    }

    /// Whether someone else changed what is saved from this photo.
    pub fn is_changed_elsewhere(&self) -> bool {
        match &self.problem {
            Some(RefineProblem::Data(error)) => {
                matches!(&**error, DataError::Request(Problem::PhotoChanged(_)))
            }
            _ => false,
        }
    }
}

impl OpenPhoto {
    fn new(opened: Opened, only: Option<&PaintId>) -> Self {
        let saved = opened.saved.as_ref().map(Places::of).unwrap_or_default();
        let mut places = saved.clone();
        let (mut sheet, mut sheet_problem) = (None, None);
        match &opened.sheet {
            Ok(Some(found)) => {
                places.neutral = neutral_of(found);
                if places.neutral.is_empty() {
                    sheet_problem = Some(SheetProblem::NoPrimer);
                }
                let boxes = boxes_of(found, only);
                let painted = boxes.iter().filter(|b| b.state == BoxState::Painted);
                // The list shows the last one first.
                places.paints = painted.rev().map(|b| b.place.clone()).collect();
                sheet = Some(boxes);
            }
            Ok(None) => {}
            Err(problem) => sheet_problem = Some(*problem),
        }
        let last = opened.last.as_ref().map(Neutral::of);
        let choice = last.as_ref().map(Choice::of);
        let mut photo = Self {
            picture: opened.picture,
            view: opened.view,
            saved,
            places,
            sheet,
            sheet_problem,
            revision: opened.saved.as_ref().map(Photo::revision),
            working: Vec::new(),
            task: Task::Neutral,
            choice: choice.unwrap_or(Choice::Is(Neutral::White)),
            last_paint: match &last {
                Some(Neutral::Paint(paint)) => Some(paint.clone()),
                _ => None,
            },
            other: last.filter(|n| matches!(n, Neutral::Other { .. })),
            measurement: None,
            number: 0,
            answered: 0,
        };
        photo.rest();
        photo
    }

    fn rest(&mut self) {
        self.task = if self.places.neutral.is_empty() {
            Task::Neutral
        } else {
            Task::Paint
        };
    }

    fn next(&self) -> Next {
        if self.places.neutral.is_empty() {
            Next::Nothing
        } else {
            Next::Correct
        }
    }

    fn is_measured(&self, what: &Neutral) -> Option<RefineProblem> {
        let Neutral::Paint(paint) = what else {
            return None;
        };
        let mut own = self.places.paints.iter();
        own.any(|p| p.paint == *paint)
            .then(|| RefineProblem::AlreadyMeasured(paint.clone()))
    }

    /// Without a neutral area nothing is measured, so there is nothing to save.
    fn is_unsaved(&self) -> bool {
        let is_measured = !self.places.paints.is_empty() && !self.places.neutral.is_empty();
        self.places != self.saved && (is_measured || self.is_emptied())
    }

    fn box_at(&mut self, area: &Area) -> Option<&mut SheetBox> {
        let mut boxes = self.sheet.iter_mut().flatten();
        boxes.find(|b| b.place.area == *area)
    }

    fn unused_boxes(&self) -> impl Iterator<Item = &SheetBox> {
        let is_used = |b: &&SheetBox| self.places.paints.iter().any(|p| p.area == b.place.area);
        self.sheet.iter().flatten().filter(move |b| !is_used(b))
    }

    fn unused_box(&self, point: [f64; 2]) -> Option<PaintPlace> {
        let mut boxes = self.unused_boxes();
        let own = boxes.find(|b| is_in(&b.place.area, point));
        own.map(|b| b.place.clone())
    }

    /// The boxes that the user has to say something about.
    pub fn unsure(&self) -> impl Iterator<Item = &PaintPlace> {
        let boxes = self.unused_boxes();
        boxes
            .filter(|b| b.state == BoxState::Unsure)
            .map(|b| &b.place)
    }

    /// The boxes that are not painted, or were left out.
    pub fn not_painted(&self) -> impl Iterator<Item = &PaintId> {
        let boxes = self.unused_boxes();
        let boxes = boxes.filter(|b| b.state != BoxState::Unsure);
        boxes.map(|b| &b.place.paint)
    }

    /// Why the page in the photo cannot be used, until the user goes on without it.
    pub fn sheet_problem(&self) -> Option<SheetProblem> {
        self.sheet_problem
            .filter(|_| self.places.neutral.is_empty())
    }

    /// Everything that was saved from the photo is removed here.
    pub fn is_emptied(&self) -> bool {
        self.places.paints.is_empty() && !self.saved.paints.is_empty()
    }

    /// What is measured next. `None` without a neutral area.
    pub fn ask(&mut self, redraw: bool) -> Option<Draft> {
        self.number += 1;
        if self.places.neutral.is_empty() {
            self.answered = self.number;
            self.working.clear();
            self.measurement = None;
        }
        self.draft(redraw)
    }

    /// The places as they are now. `None` without a neutral area.
    pub fn draft(&self, redraw: bool) -> Option<Draft> {
        if self.places.neutral.is_empty() {
            return None;
        }
        let neutral = self.places.neutral.iter();
        let mut paints: Vec<_> = self.places.paints.iter().collect();
        // In the order of the page, as the agent saves them.
        let boxes = || self.sheet.iter().flatten();
        paints.sort_by_key(|p| {
            let on_page = boxes().position(|b| b.place.area == p.area);
            on_page.unwrap_or(usize::MAX)
        });
        let mut tiles: Vec<_> = paints
            .into_iter()
            .map(|p| TileInput {
                paint: Some(p.paint.to_ref()),
                area: p.area,
                ..Default::default()
            })
            .collect();
        if let Task::Which(area, None) = self.task {
            tiles.push(TileInput {
                area,
                ..Default::default()
            });
        }
        Some(Draft {
            number: self.number,
            picture: self.picture.clone(),
            view: self.view.clone(),
            references: neutral.map(|n| n.what.input(n.area)).collect(),
            tiles,
            redraw,
        })
    }

    /// What was measured at a place.
    pub fn tile(&self, area: &Area) -> Option<&Tile> {
        let tiles = &self.measurement.as_ref()?.tiles;
        tiles.iter().find(|t| t.area == *area)
    }

    /// How many colours can be saved.
    pub fn ready(&self) -> usize {
        let paints = self.places.paints.iter();
        let is_ready = |p: &&PaintPlace| {
            let tile = self.tile(&p.area);
            tile.is_none_or(|t| t.outcome != TileOutcome::NotMeasured)
        };
        paints.filter(is_ready).count()
    }

    pub fn warnings(&self) -> &[MeasureWarning] {
        let measurement = self.measurement.as_ref();
        measurement.map_or(&[], |m| m.warnings.as_slice())
    }

    /// Whether the colour of a neutral area is only a guess, or known only from such photos.
    pub fn is_rough(&self, paints: &[ResolvedPaint]) -> bool {
        self.places.neutral.iter().any(|n| match &n.what {
            Neutral::Paint(id) => id.find(paints).is_some_and(|p| p.rough),
            other => other.is_guess(),
        })
    }
}

fn neutral_of(sheet: &FoundSheet) -> Vec<NeutralPlace> {
    let primer = PaintId {
        vendor: sheet.primer.vendor.clone(),
        code: sheet.primer.code.clone(),
    };
    let places = sheet.primer_places.iter().map(|area| NeutralPlace {
        area: *area,
        what: Neutral::Paint(primer.clone()),
    });
    places.collect()
}

fn boxes_of(sheet: &FoundSheet, only: Option<&PaintId>) -> Vec<SheetBox> {
    let boxes = sheet.boxes.iter().map(|own| SheetBox {
        place: PaintPlace {
            area: own.area,
            paint: PaintId {
                vendor: own.paint.vendor.clone(),
                code: own.paint.code.clone(),
            },
        },
        state: own.state,
    });
    boxes
        .filter(|b| only.is_none_or(|only| b.place.paint == *only))
        .collect()
}

fn is_in(Area([left, top, right, bottom]): &Area, [x, y]: [f64; 2]) -> bool {
    (*left..=*right).contains(&x) && (*top..=*bottom).contains(&y)
}
