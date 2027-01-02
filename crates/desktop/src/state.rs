//! What is shown: places, choices and messages. Knows no window and no files.

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    sync::Arc,
};

use paint_core::{
    advice::Wanted,
    catalogue::{
        Lookup, PaintRef, ProductType, ResolvedPaint, by_last_digits, in_use_only, look_up,
        search_with,
    },
    colour::delta_e,
    edit::Did,
    effects::Effect,
    learning::Fit,
    message::{Missing, Problem},
    plan::{AreaPlan, PlanStep, Step},
    project::{Owner, ProjectArea, ProjectPicture, StepAt},
    projects::{DataError, Deleted, Listing, Stored},
    shelf::{AddOutcome, Updated},
    swatches::{MixReading, PaintReadings, Removed, Restored, SavedPhoto, Saving},
};

use crate::{
    memory::MemoryProblem,
    work::{Changed, Loaded, OfPaint, Outcome, PaintId, Planned, Touched},
};

mod colour;
mod correct;
mod create;
mod draft;
mod effect;
mod mixing;
mod model;
mod offers;
mod outline;
mod refine;
mod replace;
mod shopping;
mod step;
mod swatch_sheet;

pub use colour::*;
pub use correct::*;
pub use create::*;
pub use draft::*;
pub use effect::*;
pub use mixing::*;
pub use model::*;
pub use offers::offer_change;
pub use outline::*;
pub use refine::*;
pub use replace::*;
pub use shopping::*;
pub use step::*;
pub use swatch_sheet::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Place {
    #[default]
    Projects,
    /// A new project.
    Create,
    Project,
    /// A 3D model is turned, and pictures are taken of it.
    Model,
    /// An area is outlined.
    Outline,
    /// An effect is brushed on.
    Effect,
    /// Name, note and areas of the open project.
    Settings,
    /// The recipes and the colour of one step.
    Step,
    /// A mix is put together.
    Mixing,
    /// What to buy.
    Shopping,
    Shelf,
    /// Recipes for any colour, without a project.
    Colour,
    /// Colours are measured in a photo.
    Refine,
    /// A sheet for swatches is put together.
    Sheet,
}

/// A message that stays until it is closed, or until it no longer applies.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Notice {
    RecipeChanged { area: String, steps: Vec<Step> },
    AreaGone(String),
    ProjectGone(String),
    LastProjectGone,
    ProjectDeleted(Deleted),
    MemoryDamaged(MemoryProblem),
    MemoryNotSaved(MemoryProblem),
    ShelfNotSaved(Failure),
    ProjectNotSaved(Failure),
}

/// Why something failed. Equal only to itself.
#[derive(Clone, Debug)]
pub struct Failure(pub Arc<DataError>);

impl PartialEq for Failure {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for Failure {}

/// What saved mixes are good for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mixed {
    /// Every recipe with these paints uses them.
    Recipes(Vec<String>),
    /// No strength of the paints explains them.
    OnlyThisRecipe,
}

/// What happened last on the shelf.
#[derive(Clone, Debug, PartialEq)]
pub enum Said {
    Added(String),
    AlreadyOwned(String),
    /// Can be undone.
    Removed(PaintId, String),
    /// Can be undone.
    Measured {
        paints: usize,
        mixes: usize,
        mixed: Option<Mixed>,
        saving: Box<Saving>,
    },
    SavingUndone,
    /// Can be undone.
    Corrected(Box<Updated>),
    CorrectionUndone(String),
    /// Someone else changed the paint since it was corrected.
    CorrectionStays(String),
    /// Can be undone.
    ReadingsRemoved(Box<Removed>),
    Restored,
    /// These paints have a newer measurement from the photo.
    NotRestored(Vec<String>),
}

/// What the app itself changed last in the open project.
#[derive(Debug)]
pub struct Last {
    pub did: Vec<Did>,
    pub undone: bool,
    /// The project after it.
    stored: Arc<Stored>,
}

/// What is wrong with a paint that is not in the catalogue.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FormProblem {
    Missing(Vec<Missing>),
    InvalidColour,
    /// The code belongs to another paint.
    Taken(String),
    /// Someone else changed the same of this paint in the meantime.
    Changed(String),
}

/// What is opened beside the list of paints.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Side {
    Paint(PaintId),
    New(Option<FormProblem>),
    /// The paint is corrected.
    Correct(PaintId, Option<FormProblem>),
}

impl Side {
    /// The paint that is opened.
    pub fn paint(&self) -> Option<&PaintId> {
        match self {
            Self::Paint(paint) | Self::Correct(paint, _) => Some(paint),
            Self::New(_) => None,
        }
    }
}

#[derive(Debug, Default)]
pub struct ShelfView {
    pub paints: Option<Outcome<Arc<Vec<ResolvedPaint>>>>,
    pub for_sheet: ForSheet,
    pub query: String,
    /// Only paints of the open project.
    pub only_project: bool,
    pub side: Option<Side>,
    pub said: Option<Said>,
    /// What photos say about the opened one.
    pub readings: Option<(PaintId, Box<OfPaint>)>,
    /// The opened paint as it was when the user started to correct it.
    pub seen: Option<Box<ResolvedPaint>>,
    /// The correction that is being saved takes the last one back.
    takes_back: bool,
    /// A change is being saved.
    pub is_saving: bool,
}

/// The paints that fit the search.
#[derive(Debug, Default)]
pub struct Found<'a> {
    /// Owned ones by type, in the order of their codes.
    pub groups: Vec<(ProductType, Vec<&'a ResolvedPaint>)>,
    pub not_owned: Vec<&'a ResolvedPaint>,
    /// How many others fit, but are of types that the user does not use.
    pub left_out: usize,
}

/// The paint that a typed code or name means.
#[derive(Debug)]
pub enum Named<'a> {
    Nothing,
    One(&'a ResolvedPaint),
    Several(Vec<&'a ResolvedPaint>),
    Unknown,
}

#[derive(Debug, Default)]
pub struct Open {
    /// Name of its folder.
    pub folder: String,
    pub loaded: Option<Loaded>,
    /// Why it cannot be shown at the moment.
    pub error: Option<Arc<DataError>>,
    last: Option<Last>,
    offers: Option<offers::Offers>,
    area: Option<String>,
    /// The picture the user picked instead of that of the area.
    picked: Option<String>,
    /// The user looks at the colours of all areas together.
    overview: bool,
    /// Opened by the app at the start, not by the user.
    from_last_time: bool,
}

/// How the picture of a project is shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shade {
    /// In grey like a primed miniature, with paint on the areas. As it is as long as nothing is
    /// painted in it.
    #[default]
    Painted,
    Original,
    /// In black and white.
    Grey,
    /// In black and white, with the planned colours in the areas.
    Planned,
}

/// What is asked and refused while the user looks after a project.
#[derive(Debug, Default)]
pub struct Keeping {
    /// Whether to delete the project.
    pub asks_delete: bool,
    /// A picture that stays, because these areas are outlined in it.
    pub refused: Option<(String, Vec<String>)>,
    /// Why no picture was added.
    pub file_problem: Option<FileProblem>,
}

#[derive(Debug, Default)]
pub struct State {
    pub place: Place,
    /// What is typed also finds paints of types that the user does not use. Ends with the next text.
    pub all_kinds: bool,
    pub list: Option<Outcome<Listing>>,
    pub open: Option<Open>,
    pub create: Option<Create>,
    /// Areas that are being outlined, also those that the user left without saving.
    outlinings: HashMap<OutliningKey, Outlining>,
    /// The one that is shown.
    outlined: Option<OutliningKey>,
    /// Effects that are being brushed on, also those that the user left without saving.
    brushings: HashMap<BrushingKey, Brushing>,
    /// The one that is shown.
    brushed: Option<BrushingKey>,
    /// Effects can be chosen to add one.
    pub adds_effect: bool,
    /// The pictures of the project are shown without effects.
    pub is_clean: bool,
    /// The step that is shown, also while the user looks at the shelf in between.
    pub step: Option<StepView>,
    /// It was opened because the project has no areas, not by the user.
    is_first_area: bool,
    /// The shopping list, also while the user looks at the shelf in between.
    pub shopping: Option<Shopping>,
    /// A paint that the user cannot get, at the place where they said so.
    pub replacing: Option<Replacing>,
    pub keeping: Keeping,
    pub shade: Shade,
    pub shelf: ShelfView,
    /// Any colour that is mixed without a project. Stays while the app runs.
    pub any: Option<AnyColour>,
    pub refine: Option<Refine>,
    pub sheet: SheetView,
    pub model: Option<ModelPlace>,
    pub taking: Option<Taking>,
    pub notices: Vec<Notice>,
    /// Texts of the open project that are being changed.
    pub drafts: Vec<Draft>,
    /// What the changes touch that are being saved, by their numbers.
    saving: BTreeMap<u64, Vec<Touched>>,
    asked: u64,
}

impl Open {
    /// Gone as soon as someone else changes the project.
    pub fn last(&self) -> Option<&Last> {
        let now = &self.loaded.as_ref()?.stored.revision;
        self.last.as_ref().filter(|l| l.stored.revision == *now)
    }

    /// The state to take back.
    pub fn to_undo(&self) -> Option<&Arc<Stored>> {
        self.last().filter(|l| !l.undone).map(|l| &l.stored)
    }

    /// Takes over a change of the app itself, which is no news for the user.
    fn change(&mut self, changed: Changed) {
        for did in &changed.did {
            if let Did::AreaRenamed { former, name } = did
                && self.area.as_ref() == Some(former)
            {
                self.area = Some(name.clone());
            }
            if let Did::PictureChanged { former, label, .. } = did
                && self.picked.as_ref() == Some(former)
            {
                self.picked = Some(label.clone());
            }
        }
        if !offers::keeps_recipes(&changed.did) {
            self.offers = None;
        }
        self.last = Some(Last {
            did: changed.did,
            undone: changed.undone,
            stored: changed.loaded.stored.clone(),
        });
        self.loaded = Some(changed.loaded);
        self.error = None;
    }

    pub fn areas(&self) -> &[ProjectArea] {
        let loaded = self.loaded.as_ref();
        loaded.map_or(&[], |l| l.stored.project.areas.as_slice())
    }

    pub fn pictures(&self) -> &[ProjectPicture] {
        let loaded = self.loaded.as_ref();
        loaded.map_or(&[], |l| l.stored.project.pictures.as_slice())
    }

    /// Position of the chosen area.
    pub fn chosen(&self) -> usize {
        let name = self.area.as_deref();
        let mut areas = self.areas().iter();
        areas.position(|a| Some(a.name()) == name).unwrap_or(0)
    }

    pub fn area(&self) -> Option<&ProjectArea> {
        self.areas().get(self.chosen())
    }

    /// The picture that is shown. If the area has none, the one before stays.
    pub fn picture(&self) -> Option<&ProjectPicture> {
        let find = |label: &str| self.pictures().iter().find(|p| p.label == label);
        let picked = self.picked.as_deref().and_then(find);
        let own = || self.area()?.input.picture.as_deref().and_then(find);
        picked.or_else(own).or_else(|| self.pictures().first())
    }

    /// Whether the outline of the chosen area belongs in the shown picture.
    pub fn is_outlined(&self) -> bool {
        let shown = self.picture().map(|p| p.label.as_str());
        let area = self.area();
        area.is_some_and(|a| {
            !a.input.outlines.is_empty() && shown.is_some() && a.input.picture.as_deref() == shown
        })
    }

    pub fn choose(&mut self, area: usize) {
        let Some(name) = self.areas().get(area).map(|a| a.name().to_owned()) else {
            return;
        };
        let before = self.picture().map(|p| p.label.clone());
        self.area = Some(name);
        self.picked = None;
        if self.area().is_some_and(|a| a.input.picture.is_none()) {
            self.picked = before;
        }
    }

    pub fn pick_picture(&mut self, label: &str) {
        self.picked = Some(label.to_owned());
        self.overview = false;
    }

    pub fn pick_overview(&mut self) {
        self.overview = true;
    }

    /// Whether all pictures with areas are shown together. It stays while areas are chosen.
    pub fn is_overview(&self) -> bool {
        self.overview && !self.areas().is_empty()
    }

    pub fn overview_pictures(&self) -> Vec<&ProjectPicture> {
        let loaded = self.loaded.as_ref();
        loaded.map_or_else(Vec::new, |l| l.stored.project.outlined_pictures().collect())
    }

    /// The area at a place of a picture, as fractions of its sides. The smallest one wins.
    pub fn area_at(&self, shown: &str, x: f64, y: f64) -> Option<usize> {
        let here = self.areas().iter().enumerate().filter(|(_, a)| {
            a.input.picture.as_deref() == Some(shown)
                && a.input.outlines.iter().any(|o| is_inside(o, x, y))
        });
        here.min_by(|(_, a), (_, b)| size(a).total_cmp(&size(b)))
            .map(|(index, _)| index)
    }
}

/// How much of the picture the area covers, roughly.
fn size(area: &ProjectArea) -> f64 {
    let own = |corners: &Vec<Vec<f64>>| {
        let next = corners.iter().cycle().skip(1);
        let twice: f64 = corners
            .iter()
            .zip(next)
            .map(|(a, b)| a[0] * b[1] - b[0] * a[1])
            .sum();
        (twice / 2.0).abs()
    };
    area.input.outlines.iter().map(own).sum()
}

fn is_inside(corners: &[Vec<f64>], x: f64, y: f64) -> bool {
    let next = corners.iter().cycle().skip(1);
    let crossed = corners.iter().zip(next).filter(|(a, b)| {
        (a[1] > y) != (b[1] > y) && x < (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]) + a[0]
    });
    crossed.count() % 2 == 1
}

/// The paints that a step is painted with.
pub fn paints_of(step: &PlanStep) -> impl Iterator<Item = &ResolvedPaint> {
    let recipe = step.result.recommended.iter();
    let as_it_is = match &step.result.target.wanted {
        Wanted::Paint(paint) => Some(&**paint),
        Wanted::Colour(_) => None,
    };
    let mixed = recipe.flat_map(|r| r.ingredients.iter().map(|i| &i.paint));
    mixed.chain(as_it_is)
}

/// What a step is painted with, to find out whether it changed.
fn recipe_of(step: &PlanStep) -> impl PartialEq + use<> {
    let recipe = step.result.recommended.as_ref();
    let paints = recipe.map(|r| {
        let parts = r.ingredients.iter();
        parts
            .map(|i| (i.paint.label(), i.drops))
            .collect::<Vec<_>>()
    });
    let suggested = step.result.suggested.as_ref().map(|s| s.paint.label());
    (paints, suggested)
}

/// Steps of an area whose recipe is new or differs.
fn changed_steps(before: &Loaded, after: &Loaded, area: &str) -> Vec<Step> {
    let steps = |loaded: &'_ Loaded| {
        let areas = loaded.view.plan.areas.iter();
        let own = areas.filter(|a| a.name == area);
        own.flat_map(|a| a.steps.clone()).collect::<Vec<_>>()
    };
    let old = steps(before);
    let differs = |new: &PlanStep| {
        let same = old.iter().find(|o| o.step == new.step);
        same.is_none_or(|o| recipe_of(o) != recipe_of(new))
    };
    let new = steps(after);
    let mut changed: Vec<_> = new.iter().filter(|s| differs(s)).map(|s| s.step).collect();
    let gone = old.iter().filter(|o| !new.iter().any(|n| n.step == o.step));
    changed.extend(gone.map(|s| s.step));
    changed.sort_unstable();
    changed
}

fn mixed(photo: &SavedPhoto) -> Option<Mixed> {
    let mixes = photo.mixes.iter().filter_map(|t| t.mix.as_ref());
    let mixes: Vec<_> = mixes.collect();
    if mixes.is_empty() {
        return None;
    }
    let mut paints = Vec::new();
    for mix in mixes.iter().filter(|m| m.fit == Some(Fit::Fits)) {
        for part in &mix.ingredients {
            if !paints.contains(&part.paint.name) {
                paints.push(part.paint.name.clone());
            }
        }
    }
    Some(if paints.is_empty() {
        Mixed::OnlyThisRecipe
    } else {
        Mixed::Recipes(paints)
    })
}

/// Whether someone else changed the same.
fn is_outdated(error: &DataError) -> bool {
    matches!(error, DataError::Request(Problem::ProjectChanged(_)))
}

/// Colours that differ less than this are one colour to the eye.
pub const SAME_COLOUR: f64 = 0.5;

impl State {
    /// Starts in the project that was opened last.
    pub fn new(last_project: Option<String>) -> Self {
        let open = last_project.map(|folder| Open {
            folder,
            from_last_time: true,
            ..Default::default()
        });
        Self {
            place: if open.is_some() {
                Place::Project
            } else {
                Place::Projects
            },
            open,
            ..Default::default()
        }
    }

    pub fn open_project(&mut self, folder: &str) {
        self.place = Place::Project;
        self.step = None;
        self.shopping = None;
        if self.open.as_ref().is_none_or(|o| o.folder != folder) {
            self.drafts.clear();
            self.shade = Shade::default();
            self.is_clean = false;
            self.adds_effect = false;
            self.open = Some(Open {
                folder: folder.to_owned(),
                ..Default::default()
            });
        }
        self.leave_messages();
    }

    pub fn go(&mut self, place: Place) {
        if self.place != place {
            self.place = place;
            self.adds_effect = false;
            self.replacing = None;
            match (place, &mut self.step) {
                (
                    Place::Mixing | Place::Shelf | Place::Colour | Place::Refine | Place::Sheet,
                    _,
                ) => {}
                (Place::Step, Some(step)) => step.mixing = None,
                _ => self.step = None,
            }
            let keeps_list = matches!(
                place,
                Place::Shopping
                    | Place::Shelf
                    | Place::Colour
                    | Place::Mixing
                    | Place::Refine
                    | Place::Sheet
            );
            if !keeps_list {
                self.shopping = None;
            }
            let keeps_mix = matches!(place, Place::Mixing | Place::Refine);
            if let Some(any) = self.any.as_mut().filter(|_| !keeps_mix) {
                any.mixing = None;
            }
            self.leave_messages();
        }
    }

    /// Whether the mix is for no step of a project.
    pub fn is_free_mix(&self) -> bool {
        self.any.as_ref().is_some_and(|a| a.mixing.is_some())
    }

    /// The area whose colour is being mixed.
    fn mixes_for_area(&self) -> Option<&Outlining> {
        let own = self.outlining().filter(|_| self.place == Place::Outline);
        own.filter(|o| o.choosing == Some(Choosing::Mix))
    }

    /// The effect that gets a mix.
    fn mixes_for_effect(&self) -> Option<&Brushing> {
        let own = self.brushing().filter(|_| self.place == Place::Effect);
        own.filter(|o| o.choosing == Some(Choosing::Mix))
    }

    /// The mix that is put together.
    pub fn mixing(&self) -> Option<&Mixing> {
        if self.place == Place::Refine {
            return self.refine.as_ref()?.mixing();
        }
        if let Some(own) = self.mixes_for_effect() {
            return own.mixing.as_ref();
        }
        if let Some(own) = self.mixes_for_area() {
            return own.mixing.as_ref();
        }
        self.mixing_on_its_page()
    }

    fn mixing_on_its_page(&self) -> Option<&Mixing> {
        let free = self.any.as_ref().and_then(|a| a.mixing.as_ref());
        free.or_else(|| self.step.as_ref()?.mixing.as_ref())
    }

    /// Not while it is being saved.
    pub fn mixing_mut(&mut self) -> Option<&mut Mixing> {
        if self.place == Place::Refine {
            return self.refine.as_mut()?.mixing_mut();
        }
        if self.mixes_for_effect().is_some() {
            return self.brushing_mut()?.mixing.as_mut();
        }
        if self.mixes_for_area().is_some() {
            return self.outlining_mut()?.mixing.as_mut();
        }
        if self.is_free_mix() {
            return self.any.as_mut()?.mixing.as_mut();
        }
        let step = self.step.as_mut().filter(|s| s.saving.is_none());
        step?.mixing.as_mut()
    }

    /// Whether the place cannot be shown without its step.
    fn needs_step(&self) -> bool {
        self.place == Place::Step || (self.place == Place::Mixing && !self.is_free_mix())
    }

    /// Where the user came from to refine, or what is left of it.
    pub fn before_refining(&self) -> Place {
        let from = self.refine.as_ref().map_or(Place::Shelf, |r| r.from);
        let is_there = match from {
            Place::Mixing => self.mixing_on_its_page().is_some(),
            Place::Step => self.step.is_some(),
            _ => true,
        };
        if is_there {
            from
        } else if self.open.is_some() {
            Place::Project
        } else {
            Place::Projects
        }
    }

    /// Where "back" leads.
    pub fn back(&self) -> Option<Place> {
        match self.place {
            Place::Projects => None,
            Place::Model => Some(self.model.as_ref().map_or(Place::Projects, |m| m.from)),
            Place::Refine => Some(self.before_refining()),
            Place::Colour | Place::Sheet => Some(Place::Shelf),
            Place::Mixing if self.is_free_mix() => Some(Place::Colour),
            Place::Settings | Place::Step | Place::Effect => Some(Place::Project),
            Place::Mixing => Some(Place::Step),
            Place::Shopping => Some(self.before_shopping()),
            Place::Shelf if self.shopping.is_some() => Some(Place::Shopping),
            Place::Shelf if self.step.is_some() => {
                let is_mixing = self.step.as_ref().is_some_and(|s| s.mixing.is_some());
                Some(if is_mixing {
                    Place::Mixing
                } else {
                    Place::Step
                })
            }
            Place::Shelf if self.outlined.is_some() => Some(Place::Outline),
            Place::Shelf if self.brushed.is_some() => Some(Place::Effect),
            Place::Shelf if self.open.is_some() => Some(Place::Project),
            Place::Outline if self.open.as_ref().is_some_and(|o| !o.areas().is_empty()) => {
                Some(Place::Project)
            }
            Place::Project | Place::Shelf | Place::Create | Place::Outline => Some(Place::Projects),
        }
    }

    /// Messages about a place do not follow the user to another one. Errors do.
    fn leave_messages(&mut self) {
        self.notices.retain(|n| {
            matches!(
                n,
                Notice::MemoryDamaged(_)
                    | Notice::MemoryNotSaved(_)
                    | Notice::ShelfNotSaved(_)
                    | Notice::ProjectNotSaved(_)
            )
        });
        self.shelf.said = None;
        self.keeping = Keeping::default();
        if self.place == Place::Projects
            && let Some(open) = &mut self.open
        {
            open.last = None;
        }
    }

    // Changes of a project

    /// Tells answers apart.
    pub fn next_number(&mut self) -> u64 {
        self.asked += 1;
        self.asked
    }

    /// A number for the next change. None if the same thing is being changed already.
    pub fn save(&mut self, touches: &[Touched]) -> Option<u64> {
        let mut pending = self.saving.values().flatten();
        if pending.any(|t| touches.contains(t)) {
            return None;
        }
        let number = self.next_number();
        self.saving.insert(number, touches.to_vec());
        Some(number)
    }

    pub fn is_saving(&self) -> bool {
        !self.saving.is_empty()
    }

    // Outlining

    pub fn outlining(&self) -> Option<&Outlining> {
        self.outlinings.get(self.outlined.as_ref()?)
    }

    pub fn outlining_mut(&mut self) -> Option<&mut Outlining> {
        self.outlinings.get_mut(self.outlined.as_ref()?)
    }

    /// Other areas of the open project with the same base colour as this one.
    pub fn alike(&self, area: &str) -> Vec<String> {
        let loaded = self.open.as_ref().and_then(|o| o.loaded.as_ref());
        let plans = loaded.map(|l| l.view.plan.areas.as_slice());
        let plans = plans.unwrap_or_default();
        let own = plans.iter().find(|p| p.name == area);
        let Some(own) = own.and_then(AreaPlan::base_colour) else {
            return Vec::new();
        };
        let is_alike = |p: &&AreaPlan| {
            let colour = p.base_colour().filter(|_| p.name != area);
            colour.is_some_and(|c| delta_e(c, own) < SAME_COLOUR)
        };
        let alike = plans.iter().filter(is_alike);
        alike.map(|p| p.name.clone()).collect()
    }

    pub fn outlining_with(&mut self, id: u64) -> Option<&mut Outlining> {
        self.outlinings.values_mut().find(|o| o.id == id)
    }

    /// Outlines this area of the open project, or a new one. Goes on where the user left it.
    pub fn outline(&mut self, area: Option<&str>) {
        self.is_first_area = false;
        let Some(open) = &self.open else { return };
        let Some(loaded) = &open.loaded else { return };
        let key = (open.folder.clone(), area.map(str::to_owned));
        if !self.outlinings.contains_key(&key) {
            self.asked += 1;
            let picture = open.picture().map(|p| p.id.as_str()).unwrap_or_default();
            let mut areas = open.areas().iter();
            let outlining = match area.map(|name| areas.find(|a| a.name() == name)) {
                None => Outlining::new(self.asked, picture),
                Some(Some(area)) => Outlining::of(self.asked, picture, &loaded.stored, area),
                Some(None) => return,
            };
            self.outlinings.insert(key.clone(), outlining);
        }
        self.outlined = Some(key);
        self.go(Place::Outline);
    }

    /// Forgets the shown outlining if nothing would be lost. Returns its id then.
    pub fn leave_outlining(&mut self) -> Option<u64> {
        let key = self.outlined.take()?;
        let is_kept = |o: &Outlining| o.is_touched() || o.saving.is_some();
        if self.outlinings.get(&key).is_none_or(is_kept) {
            return None;
        }
        self.outlinings.remove(&key).map(|o| o.id)
    }

    // Effects

    pub fn brushing(&self) -> Option<&Brushing> {
        self.brushings.get(self.brushed.as_ref()?)
    }

    pub fn brushing_mut(&mut self) -> Option<&mut Brushing> {
        self.brushings.get_mut(self.brushed.as_ref()?)
    }

    /// Opens this effect of the open project, or a new one. Goes on where the user left it.
    pub fn brush(&mut self, effect: Effect) {
        let Some(open) = &self.open else { return };
        let Some(loaded) = &open.loaded else { return };
        let project = &loaded.stored.project;
        let own = project.effects.iter().find(|e| e.effect == effect);
        // The shown picture, unless the effect is only in others or nothing is painted there.
        let has_it = |label: &str| own.is_some_and(|e| e.places.iter().any(|p| p.picture == label));
        let has_areas = |label: &str| !project.areas_in(label).is_empty();
        let shown = open.picture().filter(|_| !open.is_overview());
        let fits = |p: &&ProjectPicture| match own {
            Some(_) => has_it(&p.label),
            None => has_areas(&p.label),
        };
        let picture = shown.filter(fits);
        let picture = picture.or_else(|| project.pictures.iter().find(fits));
        let Some(picture) = picture.or(shown) else {
            return;
        };
        let key = (open.folder.clone(), effect);
        let new = || Brushing::new(effect, &picture.id, &loaded.stored);
        self.brushings.entry(key.clone()).or_insert_with(new);
        self.brushed = Some(key);
        self.go(Place::Effect);
    }

    /// Forgets the shown effect if nothing would be lost.
    pub fn leave_brushing(&mut self) {
        let Some(key) = self.brushed.take() else {
            return;
        };
        let is_kept = |o: &Brushing| o.is_touched() || o.saving.is_some();
        if !self.brushings.get(&key).is_some_and(is_kept) {
            self.brushings.remove(&key);
        }
    }

    pub fn effect_planned(&mut self, number: u64, planned: Result<Box<Planned>, String>) {
        if let Some(own) = self.brushing_mut() {
            own.planned(number, planned);
        }
    }

    /// Whether this change belongs to an effect, which is told what became of it.
    fn brushing_saved(&mut self, number: u64, outcome: &Outcome<Box<Changed>>) -> bool {
        let mut all = self.brushings.iter_mut();
        let Some((key, own)) = all.find(|(_, o)| o.saving == Some(number)) else {
            return false;
        };
        if let Err(error) = outcome {
            own.refused(error.clone(), is_outdated(error));
            return true;
        }
        let key = key.clone();
        self.brushings.remove(&key);
        if self.brushed.as_ref() == Some(&key) {
            self.brushed = None;
            if self.place == Place::Effect {
                self.place = Place::Project;
            }
        }
        true
    }

    /// A project without areas is ready for the first one. If someone else adds one in the
    /// meantime, the project is shown. Whether the place is another one now.
    pub fn lead(&mut self) -> bool {
        let Some(open) = self.open.as_ref().filter(|o| o.loaded.is_some()) else {
            return false;
        };
        let is_empty = open.areas().is_empty() && open.error.is_none();
        match self.place {
            Place::Project if is_empty => {
                self.outline(None);
                self.is_first_area = true;
                true
            }
            Place::Outline if self.is_first_area && !is_empty => {
                self.is_first_area = false;
                let is_touched = self.outlining().is_some_and(Outlining::is_touched);
                if !is_touched {
                    self.place = Place::Project;
                }
                !is_touched
            }
            _ => false,
        }
    }

    /// The outlining that this change saves, if any, is told what became of it. Whether the change
    /// belongs to one. If it is finished, its id comes with it.
    fn outlining_saved(
        &mut self,
        number: u64,
        outcome: &Outcome<Box<Changed>>,
    ) -> (bool, Option<u64>) {
        let mut all = self.outlinings.iter_mut();
        let Some((key, own)) = all.find(|(_, o)| o.saving == Some(number)) else {
            return (false, None);
        };
        let key = key.clone();
        if let Err(error) = outcome {
            own.refused(error.clone(), is_outdated(error));
            return (true, None);
        }
        let (id, name) = (own.id, own.name.clone());
        self.outlinings.remove(&key);
        if let Some(open) = self.open.as_mut().filter(|o| o.folder == key.0) {
            open.area = Some(name);
            open.picked = None;
        }
        if self.outlined.as_ref() == Some(&key) {
            self.outlined = None;
            if self.place == Place::Outline {
                self.place = Place::Project;
            }
        }
        (true, Some(id))
    }

    /// Returns the id of the outlining that is finished with it.
    pub fn changed(&mut self, number: u64, outcome: Outcome<Box<Changed>>) -> Option<u64> {
        self.saving.remove(&number);
        let (is_outlining, finished) = self.outlining_saved(number, &outcome);
        let view = match &outcome {
            Ok(changed) => {
                let same = changed.did.iter().find_map(|did| match did {
                    Did::SamePicture(same) => Some(same.kept_as.clone()),
                    _ => None,
                });
                Ok((changed.loaded.stored.clone(), same))
            }
            Err(error) => Err(error.clone()),
        };
        let is_own = self.view_saved(number, view)
            || is_outlining
            || self.brushing_saved(number, &outcome)
            || self.draft_saved(number, &outcome)
            || self.step_saved(number, &outcome);
        self.notices
            .retain(|n| !matches!(n, Notice::ProjectNotSaved(_)));
        match outcome {
            Ok(changed) => {
                self.shelf.said = None;
                let folder = changed.loaded.stored.folder();
                if let Some(open) = self.open.as_mut().filter(|o| o.folder == folder) {
                    for did in &changed.did {
                        if let Did::AreaRenamed { former, name } = did
                            && let Some(step) = &mut self.step
                            && step.at.of.is_area(former)
                        {
                            step.at.of = Owner::Area(name.clone());
                        }
                    }
                    open.change(*changed);
                }
                if let Some(own) = &mut self.replacing {
                    own.taken = None;
                }
                self.leave_lost_step();
            }
            Err(_) if is_own => {}
            Err(error) => self.notify(Notice::ProjectNotSaved(Failure(error))),
        }
        finished
    }

    // One step

    /// Shows the recipes of this step of the open project.
    pub fn open_step(&mut self, at: StepAt) {
        let view = StepView::new(at);
        self.go(Place::Step);
        self.step = Some(view);
        self.leave_lost_step();
    }

    /// The opened step as it is now.
    pub fn plan_step(&self) -> Option<&PlanStep> {
        let at = &self.step.as_ref()?.at;
        let plan = &self.open.as_ref()?.loaded.as_ref()?.view.plan;
        plan.step(at)
    }

    pub fn is_step_of_effect(&self) -> bool {
        let step = self.step.as_ref();
        step.is_some_and(|s| matches!(s.at.of, Owner::Effect(_)))
    }

    /// A step that is gone cannot be shown.
    fn leave_lost_step(&mut self) {
        if self.step.is_some() && self.plan_step().is_none() {
            self.step = None;
            if self.needs_step() {
                self.place = Place::Project;
            }
        }
    }

    /// Whether this change belongs to the opened step.
    fn step_saved(&mut self, number: u64, outcome: &Outcome<Box<Changed>>) -> bool {
        let Some(step) = self.step.as_mut().filter(|s| s.saving == Some(number)) else {
            return false;
        };
        if let Err(error) = outcome {
            step.refused(error.clone());
            return true;
        }
        *step = StepView::new(step.at.clone());
        if self.needs_step() {
            self.place = Place::Step;
        }
        true
    }

    // Texts

    pub fn draft(&self, text: &Text) -> Option<&Draft> {
        self.drafts.iter().find(|d| d.text == *text)
    }

    pub fn draft_mut(&mut self, text: &Text) -> Option<&mut Draft> {
        self.drafts.iter_mut().find(|d| d.text == *text)
    }

    /// The note of an area that is being written.
    pub fn note_draft(&self) -> Option<&Draft> {
        let is_note = |d: &&Draft| matches!(d.text, Text::AreaNote(_));
        self.drafts.iter().find(is_note)
    }

    /// The name of a picture that is being changed.
    pub fn picture_draft(&self) -> Option<&Draft> {
        let is_name = |d: &&Draft| matches!(d.text, Text::Picture(_));
        self.drafts.iter().find(is_name)
    }

    pub fn close_text(&mut self, text: &Text) {
        self.drafts.retain(|d| d.text != *text);
    }

    pub fn close_note(&mut self) {
        self.drafts.retain(|d| !matches!(d.text, Text::AreaNote(_)));
    }

    /// Whether this change belongs to a text.
    fn draft_saved(&mut self, number: u64, outcome: &Outcome<Box<Changed>>) -> bool {
        let mut drafts = self.drafts.iter();
        let Some(index) = drafts.position(|d| d.saving == Some(number)) else {
            return false;
        };
        match outcome {
            Err(error) => self.drafts[index].refused(error.clone()),
            Ok(_) if self.drafts[index].text.is_opened() => {
                self.drafts.remove(index);
            }
            Ok(changed) => {
                self.drafts[index].saving = None;
                self.drafts[index].seen = changed.loaded.stored.clone();
            }
        }
        true
    }

    // New project

    /// Names of all projects that could be read.
    pub fn project_names(&self) -> impl Iterator<Item = &str> {
        let list = self.list.as_ref().and_then(|l| l.as_ref().ok());
        let all = list.map_or(&[][..], |l| l.projects.as_slice());
        all.iter().map(|p| p.project.name.as_str())
    }

    /// Returns the new project.
    pub fn created(&mut self, number: u64, outcome: Outcome<Arc<Stored>>) -> Option<Arc<Stored>> {
        let create = self.create.as_mut().filter(|c| c.saving == Some(number))?;
        create.saving = None;
        match outcome {
            Ok(stored) => {
                self.create = None;
                Some(stored)
            }
            Err(error) => {
                create.failed = Some(error);
                None
            }
        }
    }

    // Shelf

    /// The paints that fit the search, with the words for a type in the language of the app.
    pub fn found(&self, type_words: impl Fn(ProductType) -> String) -> Option<Found<'_>> {
        let Some(Ok(paints)) = &self.shelf.paints else {
            return None;
        };
        let is_searching = !self.shelf.query.trim().is_empty();
        let (fitting, left_out) = if is_searching {
            self.used(search_with(paints, &self.shelf.query, type_words))
        } else {
            (paints.iter().filter(|p| p.owned).collect(), 0)
        };
        let (mut owned, not_owned): (Vec<_>, Vec<_>) = fitting.into_iter().partition(|p| p.owned);
        if let Some(needed) = self.only_needed() {
            owned.retain(|p| needed.contains(&PaintId::of(p)));
        }
        owned.sort_by(|a, b| (&a.code, &a.vendor).cmp(&(&b.code, &b.vendor)));
        let groups = ProductType::ALL.into_iter().filter_map(|kind| {
            let own = owned.iter().filter(|p| p.product_type == kind);
            let own: Vec<_> = own.copied().collect();
            (!own.is_empty()).then_some((kind, own))
        });
        Some(Found {
            groups: groups.collect(),
            not_owned,
            left_out,
        })
    }

    /// Without paints of types that the user does not use, unless they asked for all.
    fn used<'a>(&self, found: Vec<&'a ResolvedPaint>) -> (Vec<&'a ResolvedPaint>, usize) {
        if self.all_kinds {
            (found, 0)
        } else {
            in_use_only(found)
        }
    }

    /// Each type of which there are paints, and whether the user uses it.
    pub fn kinds(&self) -> Vec<(ProductType, bool)> {
        let Some(Ok(paints)) = &self.shelf.paints else {
            return Vec::new();
        };
        let kinds = ProductType::ALL.into_iter().filter_map(|kind| {
            let first = paints.iter().find(|p| p.product_type == kind)?;
            Some((kind, first.in_use))
        });
        kinds.collect()
    }

    /// How many paints [`Self::named`] leaves out.
    pub fn left_out_of_naming(
        &self,
        typed: &str,
        type_words: impl Fn(ProductType) -> String,
    ) -> usize {
        match (self.named(typed, &type_words), &self.shelf.paints) {
            (Named::Several(_) | Named::Unknown, Some(Ok(paints))) => {
                self.used(search_with(paints, typed, type_words)).1
            }
            _ => 0,
        }
    }

    /// Finds a paint by its code, the last digits of it, or its name. Owned ones come first.
    pub fn named(&self, typed: &str, type_words: impl Fn(ProductType) -> String) -> Named<'_> {
        let (Some(Ok(paints)), typed) = (&self.shelf.paints, typed.trim()) else {
            return Named::Nothing;
        };
        if typed.is_empty() {
            return Named::Nothing;
        }
        let whole_name = PaintRef {
            name: Some(typed.into()),
            ..Default::default()
        };
        let search = |words| self.used(search_with(paints, typed, words)).0;
        let by_name = || match look_up(paints, &whole_name) {
            _ if self.all_kinds => search(type_words),
            Lookup::One(paint) => vec![paint],
            Lookup::Several(paints) => paints,
            Lookup::None(_) => search(type_words),
        };
        let all = match by_last_digits(paints, typed) {
            Lookup::One(paint) => vec![paint],
            Lookup::Several(paints) => paints,
            Lookup::None(_) => by_name(),
        };
        let owned: Vec<_> = all.iter().copied().filter(|p| p.owned).collect();
        let found = if owned.is_empty() { all } else { owned };
        match found.as_slice() {
            [] => Named::Unknown,
            [one] => Named::One(one),
            _ => Named::Several(found),
        }
    }

    pub fn paint(&self, id: &PaintId) -> Option<&ResolvedPaint> {
        match &self.shelf.paints {
            Some(Ok(paints)) => id.find(paints),
            _ => None,
        }
    }

    pub fn has_paints(&self) -> bool {
        matches!(&self.shelf.paints, Some(Ok(paints)) if paints.iter().any(|p| p.owned))
    }

    /// The paints of the chosen recipes, if the shelf is limited to them.
    fn only_needed(&self) -> Option<HashSet<PaintId>> {
        let loaded = self.open.as_ref()?.loaded.as_ref()?;
        self.shelf.only_project.then(|| {
            let plan = &loaded.view.plan;
            let areas = plan.areas.iter().flat_map(|a| &a.steps);
            let steps = areas.chain(plan.effects.iter().flat_map(|e| &e.steps));
            steps.flat_map(paints_of).map(PaintId::of).collect()
        })
    }

    /// The paint that is opened, as it is now.
    pub fn opened_paint(&self) -> Option<&ResolvedPaint> {
        match (&self.shelf.side, &self.shelf.paints) {
            (Some(side), Some(Ok(paints))) => side.paint()?.find(paints),
            _ => None,
        }
    }

    fn is_opened(&self, paint: &PaintId) -> bool {
        let side = self.shelf.side.as_ref();
        side.and_then(Side::paint) == Some(paint)
    }

    pub fn shelf_read(&mut self, paints: Outcome<Arc<Vec<ResolvedPaint>>>) {
        self.shelf.paints = Some(paints);
        for own in self.brushings.values_mut() {
            own.forget_plan();
        }
        let is_gone = matches!(self.shelf.paints, Some(Ok(_)))
            && self
                .shelf
                .side
                .as_ref()
                .is_some_and(|s| s.paint().is_some())
            && self.opened_paint().is_none();
        if is_gone {
            self.shelf.side = None;
        }
    }

    /// An answer for a paint that is no longer open is dropped.
    pub fn read(&mut self, paint: PaintId, readings: Box<OfPaint>) {
        if self.is_opened(&paint) {
            self.shelf.readings = Some((paint, readings));
        }
    }

    /// The measurements of the opened paint, if it has any.
    pub fn readings(&self) -> Option<&PaintReadings> {
        self.photos_say()?.readings.as_ref()
    }

    /// The measured mixes with the opened paint.
    pub fn mixes_of_paint(&self) -> &[MixReading] {
        self.photos_say().map_or(&[], |p| &p.mixes)
    }

    fn photos_say(&self) -> Option<&OfPaint> {
        let paint = self.opened_paint()?;
        let own = self.shelf.readings.as_ref();
        let own = own.filter(|(id, _)| paint.is_same(&id.vendor, &id.code));
        Some(&own?.1)
    }

    /// Whether the photo was saved. Then its place is left.
    pub fn photo_saved(&mut self, outcome: Outcome<Box<SavedPhoto>>) -> bool {
        self.photo_done(outcome.map(|photo| Said::Measured {
            paints: photo.saved.len(),
            mixes: photo.mixes.len(),
            mixed: mixed(&photo),
            saving: Box::new(photo.saving()),
        }))
    }

    pub fn readings_removed(&mut self, outcome: Outcome<Box<Removed>>) -> bool {
        let outcome = outcome.map(Said::ReadingsRemoved);
        if self.place == Place::Refine {
            return self.photo_done(outcome);
        }
        match outcome {
            Ok(said) => {
                self.saved();
                self.shelf.said = Some(said);
            }
            Err(error) => self.not_saved(error),
        }
        false
    }

    fn photo_done(&mut self, outcome: Outcome<Said>) -> bool {
        match outcome {
            Ok(said) => {
                let place = self.before_refining();
                self.refine = None;
                self.go(place);
                self.shelf.said = Some(said);
                true
            }
            Err(error) => {
                if let Some(refine) = &mut self.refine {
                    refine.is_saving = false;
                    refine.leaving = None;
                    refine.problem = Some(RefineProblem::Data(error));
                }
                false
            }
        }
    }

    pub fn restored(&mut self, outcome: Outcome<Box<Restored>>) {
        match outcome {
            Ok(restored) => {
                self.saved();
                let left = restored.not_restored.iter().map(ResolvedPaint::label);
                let mixes = restored.mixes_not_restored.iter().map(|mix| {
                    let codes: Vec<_> = mix.paints.iter().map(|p| p.code.as_str()).collect();
                    codes.join(" + ")
                });
                let left: Vec<_> = left.chain(mixes).collect();
                self.shelf.said = Some(if left.is_empty() {
                    Said::Restored
                } else {
                    Said::NotRestored(left)
                });
            }
            Err(error) => self.not_saved(error),
        }
    }

    pub fn saving_undone(&mut self, outcome: Outcome<()>) {
        match outcome {
            Ok(()) => {
                self.saved();
                self.shelf.said = Some(Said::SavingUndone);
            }
            Err(error) => self.not_saved(error),
        }
    }

    fn saved(&mut self) {
        self.shelf.is_saving = false;
        self.notices
            .retain(|n| !matches!(n, Notice::ShelfNotSaved(_)));
    }

    fn not_saved(&mut self, error: Arc<DataError>) {
        self.shelf.is_saving = false;
        self.notify(Notice::ShelfNotSaved(Failure(error)));
    }

    /// Whether the paint is on the shelf now.
    pub fn added(&mut self, outcome: Outcome<Box<AddOutcome>>) -> bool {
        let outcome = match outcome {
            Ok(outcome) => *outcome,
            Err(error) => {
                self.not_saved(error);
                return false;
            }
        };
        self.saved();
        let (said, paint) = match outcome {
            AddOutcome::Added { paint } => (Said::Added(paint.label()), paint),
            AddOutcome::AlreadyOwned { paint } => (Said::AlreadyOwned(paint.label()), paint),
            AddOutcome::Ambiguous { matches } => {
                let names: Vec<_> = matches.iter().map(ResolvedPaint::label).collect();
                self.shelf.side = Some(Side::New(Some(FormProblem::Taken(names.join(", ")))));
                return false;
            }
            AddOutcome::Unknown { missing, closest } => {
                let problem = match closest.first() {
                    Some(taken) if missing.is_empty() => FormProblem::Taken(taken.label()),
                    _ => FormProblem::Missing(missing),
                };
                self.shelf.side = Some(Side::New(Some(problem)));
                return false;
            }
        };
        self.shelf.said = Some(said);
        if matches!(self.shelf.side, Some(Side::New(_))) {
            self.shelf.side = Some(Side::Paint(PaintId::of(&paint)));
        }
        true
    }

    pub fn owned(&mut self, outcome: Outcome<Box<Updated>>) {
        match outcome {
            Ok(updated) => {
                self.saved();
                let paint = &updated.after;
                self.shelf.said = Some(if paint.owned {
                    Said::Added(paint.label())
                } else {
                    Said::Removed(PaintId::of(paint), paint.label())
                });
            }
            Err(error) => self.not_saved(error),
        }
    }

    pub fn shelf_saved(&mut self, outcome: Outcome<()>) {
        match outcome {
            Ok(()) => self.saved(),
            Err(error) => self.not_saved(error),
        }
    }

    pub fn notify(&mut self, notice: Notice) {
        // The newest message of a kind replaces the one before.
        let kind = std::mem::discriminant(&notice);
        self.notices.retain(|n| std::mem::discriminant(n) != kind);
        self.notices.push(notice);
    }

    pub fn close_notice(&mut self, index: usize) {
        if index < self.notices.len() {
            self.notices.remove(index);
        }
    }

    pub fn listed(&mut self, list: Outcome<Listing>) {
        self.list = Some(list);
    }

    /// The new list comes later, and until then the name must be free.
    fn unlist(&mut self, deleted: &Deleted) {
        if let Some(Ok(list)) = &mut self.list {
            list.projects.retain(|p| p.project.name != deleted.name);
        }
    }

    /// There is no such project any more.
    fn close_lost_project(&mut self, folder: &str) {
        self.open = None;
        let was_shown = matches!(
            self.place,
            Place::Project | Place::Outline | Place::Effect | Place::Settings
        ) || self.needs_step()
            || (self.place == Place::Model && self.model.as_ref().is_some_and(|m| !m.is_new()));
        self.step = None;
        self.drafts.clear();
        self.outlined = None;
        self.outlinings.retain(|key, _| key.0 != folder);
        self.brushed = None;
        self.brushings.retain(|key, _| key.0 != folder);
        self.leave_lost_list(folder);
        if was_shown {
            self.replacing = None;
            self.place = Place::Projects;
            self.keeping = Keeping::default();
        }
    }

    /// Whether the open project is deleted.
    pub fn deleted(&mut self, number: u64, outcome: Outcome<Deleted>) -> bool {
        self.saving.remove(&number);
        self.notices
            .retain(|n| !matches!(n, Notice::ProjectNotSaved(_)));
        match outcome {
            Ok(deleted) => {
                self.unlist(&deleted);
                if let Some(folder) = self.open.as_ref().map(|o| o.folder.clone()) {
                    self.close_lost_project(&folder);
                }
                self.notify(Notice::ProjectDeleted(deleted));
                true
            }
            Err(error) => {
                self.notify(Notice::ProjectNotSaved(Failure(error)));
                false
            }
        }
    }

    pub fn loaded(&mut self, folder: &str, project: Outcome<Option<Loaded>>) {
        let Some(open) = self.open.as_mut().filter(|o| o.folder == folder) else {
            return;
        };
        let new = match project {
            Ok(Some(new)) => new,
            Ok(None) => {
                let name = open.loaded.as_ref().map(|l| l.view.name.clone());
                let last_time = open.from_last_time;
                self.close_lost_project(folder);
                match name {
                    Some(name) => self.notify(Notice::ProjectGone(name)),
                    None if last_time => self.notify(Notice::LastProjectGone),
                    None => self.notify(Notice::ProjectGone(folder.to_owned())),
                }
                return;
            }
            Err(error) => {
                open.error = Some(error);
                return;
            }
        };
        open.error = None;
        let shown = open.area().map(|a| a.name().to_owned());
        let revision = new.stored.revision.clone();
        let before = open.loaded.replace(new);
        if before
            .as_ref()
            .is_some_and(|b| b.stored.revision != revision)
        {
            open.offers = None;
        }
        if let (Some(before), Some(area), Some(after)) = (before, shown, &open.loaded) {
            let exists = after.view.plan.areas.iter().any(|a| a.name == area);
            if exists {
                let steps = changed_steps(&before, after, &area);
                open.area = Some(area.clone());
                if !steps.is_empty() {
                    self.notify(Notice::RecipeChanged { area, steps });
                }
            } else {
                open.area = None;
                open.picked = None;
                self.notify(Notice::AreaGone(area));
            }
        }
        self.leave_lost_step();
    }
}
