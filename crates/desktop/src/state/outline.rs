//! Outlining an area, new or existing, until it is saved.

use std::{collections::HashMap, sync::Arc};

use paint_core::{
    colour::{Colour, Lab},
    message::{PictureProblem, Problem},
    outline::Mark,
    plan::{PlanArea, Step},
    project::{OwnRecipe, ProjectArea, ProjectPicture, StepAt, StepRef},
    projects::{DataError, Stored},
    reference::Outline,
    replan::{AreaRename, Replan},
    strokes::{LeaveOut, Stroke, adds_any, leaves_any},
};
use serde_json::{Map, Value, json};

use super::{FileProblem, Mixing, NameProblem, Part, ingredients};
use crate::work::{Change, PaintId, ProjectChange, SheetKey, Sketch, Touched};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tool {
    #[default]
    Add,
    TakeAway,
    /// A shape by its corners.
    Draw,
}

/// Where the colour of the area comes from.
#[derive(Clone, Debug, PartialEq)]
pub enum AreaColour {
    /// From what is outlined.
    Outlined,
    /// What was given for the area before.
    Saved,
    Point(PointColour),
    Paint(PaintId),
    /// That of another area, with this name.
    Same(String),
    /// An own mix, which gives this colour.
    Mix(Vec<Part>, Lab),
}

/// A place in a picture whose colour is wanted.
#[derive(Clone, Debug, PartialEq)]
pub struct PointColour {
    /// Tells answers apart.
    number: u64,
    /// Id of the picture.
    pub picture: String,
    pub at: [f64; 2],
    /// `None` until it is read.
    pub colour: Option<Lab>,
}

/// The colour is being chosen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Choosing {
    /// In the picture with this id.
    Point(String),
    Paint,
    /// Drop by drop.
    Mix,
}

/// What the plan and the shelf say about the area that is saved.
#[derive(Clone, Debug, Default)]
pub struct Around {
    /// Its name if the user gives it none.
    pub name: String,
    /// Recipes that come with its colour.
    pub recipes: Vec<(Step, Vec<Part>)>,
    /// Other areas that get its new colour too.
    pub alike: Vec<String>,
}

/// The area as it was when it was opened.
#[derive(Clone, Debug)]
pub struct Opened {
    pub seen: Arc<Stored>,
    pub area: ProjectArea,
}

impl Opened {
    /// Id of the picture that the area is outlined in.
    fn picture(&self) -> Option<&String> {
        let input = &self.area.input;
        let pictures = &self.seen.project.pictures;
        let own = match &input.picture {
            Some(label) => pictures.iter().find(|p| p.label == *label),
            None => pictures.first().filter(|_| pictures.len() == 1),
        };
        own.filter(|_| !input.outlines.is_empty()).map(|p| &p.id)
    }
}

/// What is outlined in one picture.
#[derive(Debug, Default)]
pub struct Sheet {
    pub outlines: Vec<Outline>,
    /// Of a shape that is not closed yet.
    pub corners: Vec<[f64; 2]>,
    /// Marks whose outline is still being worked out.
    pub pending: Vec<(u64, Mark)>,
    /// `None` until the picture is prepared.
    pub opened: Option<Result<(), PictureProblem>>,
    /// How many marks can be taken back.
    marks: usize,
    asked: u64,
    answered: u64,
}

impl Sheet {
    pub fn can_undo(&self) -> bool {
        self.marks > 0 || !self.corners.is_empty()
    }

    /// The brush has nothing to follow, but shapes can be drawn.
    fn is_lost(&self) -> bool {
        matches!(self.opened, Some(Err(PictureProblem::ShapeMissing { .. })))
    }

    pub fn is_waiting(&self) -> bool {
        match &self.opened {
            None => true,
            Some(Err(_)) if !self.is_lost() => false,
            Some(_) => self.answered < self.asked,
        }
    }
}

/// Why the area cannot be saved, or its colour not be read.
#[derive(Clone, Debug)]
pub enum OutlineProblem {
    NothingOutlined,
    /// It is outlined in a picture of a model, which has none.
    NoColour,
    Data(Arc<DataError>),
    File(FileProblem),
    /// With the reason of the core.
    Point(String),
}

/// The folder of the project, and the area unless it is a new one.
pub type OutliningKey = (String, Option<String>);

#[derive(Debug)]
pub struct Outlining {
    /// Tells this one from others in the thread that works out outlines.
    pub id: u64,
    /// `None` for a new area.
    pub opened: Option<Opened>,
    /// Id of the shown picture.
    pub picture: String,
    /// Id of the picture that was outlined in last.
    marked: Option<String>,
    sheets: HashMap<String, Sheet>,
    pub tool: Tool,
    pub name: String,
    /// `None` as long as the user leaves the highlights to what suits the area.
    pub steps: Option<Vec<Step>>,
    /// The user switched the shadow off.
    is_without_shadow: bool,
    /// Also highlights that do not suit it.
    pub shows_all: bool,
    /// Where its highlights are not painted, in the picture with this id.
    left_out: LeaveOut,
    left_in: Option<String>,
    /// What was left out before the user brushed.
    started: LeaveOut,
    /// The highlight that the brush takes away in places. Otherwise it outlines.
    pub brushed: Option<Step>,
    pub erases: bool,
    pub colour: AreaColour,
    pub choosing: Option<Choosing>,
    /// The mix that its colour is made of.
    pub mixing: Option<Mixing>,
    /// A new colour is only for this area, not for others with the same one.
    pub is_only_here: bool,
    pub name_problem: Option<NameProblem>,
    pub problem: Option<OutlineProblem>,
    /// Number of the change that saves it.
    pub saving: Option<u64>,
    /// Save it as soon as the last mark is worked out.
    pub wants_save: bool,
    /// Someone else changed the area.
    is_outdated: bool,
    last: u64,
}

fn has_colour(area: &PlanArea) -> bool {
    area.paint.is_some() || !area.colours.is_empty()
}

impl Outlining {
    pub fn new(id: u64, picture: &str) -> Self {
        Self {
            id,
            opened: None,
            picture: picture.to_owned(),
            marked: None,
            sheets: HashMap::new(),
            tool: Tool::Add,
            name: String::new(),
            steps: None,
            is_without_shadow: false,
            shows_all: false,
            left_out: LeaveOut::default(),
            left_in: None,
            started: LeaveOut::default(),
            brushed: None,
            erases: true,
            colour: AreaColour::Outlined,
            choosing: None,
            mixing: None,
            is_only_here: false,
            name_problem: None,
            problem: None,
            saving: None,
            wants_save: false,
            is_outdated: false,
            // Numbers are different in all outlinings.
            last: id << 32,
        }
    }

    pub fn of(id: u64, picture: &str, seen: &Arc<Stored>, area: &ProjectArea) -> Self {
        let input = &area.input;
        let opened = Opened {
            seen: seen.clone(),
            area: area.clone(),
        };
        Self {
            name: area.name().to_owned(),
            steps: input.steps.clone(),
            left_out: area.leave_out.clone(),
            left_in: opened.picture().cloned(),
            started: area.leave_out.clone(),
            colour: if has_colour(input) {
                AreaColour::Saved
            } else {
                AreaColour::Outlined
            },
            opened: Some(opened),
            ..Self::new(id, picture)
        }
    }

    /// Whether the user did something that would be missed.
    pub fn is_touched(&self) -> bool {
        let as_opened = match &self.opened {
            None => self.name.trim().is_empty() && self.colour == AreaColour::Outlined,
            Some(Opened { area, .. }) => {
                let colour = match self.colour {
                    AreaColour::Saved => true,
                    AreaColour::Outlined => !has_colour(&area.input),
                    _ => false,
                };
                colour && self.name.trim() == area.name() && self.steps == area.input.steps
            }
        };
        !as_opened || self.left_out != self.started || self.sheets.values().any(Sheet::can_undo)
    }

    pub fn sheet(&self) -> Option<&Sheet> {
        self.sheets.get(&self.picture)
    }

    pub fn is_waiting(&self) -> bool {
        let reads = matches!(
            &self.colour,
            AreaColour::Point(PointColour { colour: None, .. })
        );
        reads || self.saving.is_some() || self.sheet().is_some_and(Sheet::is_waiting)
    }

    fn key(&self) -> SheetKey {
        (self.id, self.picture.clone())
    }

    /// Outlines in this picture from now on. What is outlined in others stays there.
    pub fn show(&mut self, stored: &Arc<Stored>, picture: &ProjectPicture) -> Option<Sketch> {
        self.picture.clone_from(&picture.id);
        self.problem = None;
        if self.used().is_some_and(|(id, _)| *id != picture.id) {
            self.brushed = None;
        }
        if self.sheets.contains_key(&picture.id) {
            self.draw_if_lost();
            return None;
        }
        let saved = match &self.opened {
            Some(opened) if opened.picture() == Some(&picture.id) => {
                self.marked = Some(picture.id.clone());
                opened.area.input.outlines.clone()
            }
            _ => Vec::new(),
        };
        let sheet = Sheet {
            outlines: saved.clone(),
            ..Default::default()
        };
        self.sheets.insert(picture.id.clone(), sheet);
        Some(Sketch::Open {
            key: self.key(),
            stored: stored.clone(),
            picture: picture.clone(),
            saved,
        })
    }

    fn draw_if_lost(&mut self) {
        if self.sheet().is_some_and(Sheet::is_lost) {
            self.tool = Tool::Draw;
        }
    }

    fn next(&mut self) -> Option<(u64, SheetKey, &mut Sheet)> {
        self.problem = None;
        self.marked = Some(self.picture.clone());
        self.last += 1;
        let key = self.key();
        let sheet = self.sheets.get_mut(&self.picture)?;
        sheet.asked = self.last;
        Some((self.last, key, sheet))
    }

    /// A stroke or a click with the brush.
    pub fn mark(&mut self, points: Vec<[f64; 2]>, radius: f64) -> Option<Sketch> {
        if self.sheet().is_some_and(Sheet::is_lost) {
            return None;
        }
        let adds = self.tool != Tool::TakeAway;
        let mark = Mark {
            points,
            radius,
            adds,
        };
        let (number, key, sheet) = self.next()?;
        sheet.marks += 1;
        sheet.pending.push((number, mark.clone()));
        Some(Sketch::Mark(key, number, mark))
    }

    /// One more corner of the shape that is drawn.
    pub fn corner(&mut self, at: [f64; 2]) {
        self.problem = None;
        if let Some(sheet) = self.sheets.get_mut(&self.picture) {
            sheet.corners.push(at);
        }
    }

    pub fn can_close(&self) -> bool {
        self.sheet().is_some_and(|s| s.corners.len() >= 3)
    }

    /// Adds the shape that was drawn.
    pub fn close_shape(&mut self) -> Option<Sketch> {
        if !self.can_close() {
            return None;
        }
        let (number, key, sheet) = self.next()?;
        sheet.marks += 1;
        let corners = std::mem::take(&mut sheet.corners);
        let shape: Outline = corners.iter().map(|c| c.to_vec()).collect();
        // Stays visible until the outline is there.
        sheet.outlines.push(shape.clone());
        Some(Sketch::Draw(key, number, shape))
    }

    /// Takes back the last corner or mark.
    pub fn undo(&mut self) -> Option<Sketch> {
        let sheet = self.sheets.get_mut(&self.picture)?;
        if sheet.corners.pop().is_some() || sheet.marks == 0 {
            return None;
        }
        let (number, key, sheet) = self.next()?;
        sheet.marks -= 1;
        sheet.pending.pop();
        Some(Sketch::Undo(key, number))
    }

    pub fn sheet_opened(&mut self, picture: &str, opened: Result<(), PictureProblem>) {
        if let Some(sheet) = self.sheets.get_mut(picture) {
            sheet.opened = Some(opened);
        }
        self.draw_if_lost();
    }

    /// The outline after a mark. One that is older than what is shown is dropped.
    pub fn outlined(&mut self, picture: &str, number: u64, outlines: Vec<Outline>) {
        let Some(sheet) = self.sheets.get_mut(picture) else {
            return;
        };
        if number > sheet.answered {
            sheet.answered = number;
            sheet.outlines = outlines;
            sheet.pending.retain(|(own, _)| *own > number);
        }
    }

    /// Reads the colour at a place of a picture for the area.
    pub fn point(
        &mut self,
        stored: &Arc<Stored>,
        picture: &ProjectPicture,
        at: [f64; 2],
    ) -> Sketch {
        self.last += 1;
        self.problem = None;
        self.choosing = None;
        self.colour = AreaColour::Point(PointColour {
            number: self.last,
            picture: picture.id.clone(),
            at,
            colour: None,
        });
        Sketch::Point {
            number: self.last,
            stored: stored.clone(),
            picture: picture.clone(),
            at,
        }
    }

    /// An answer for a place that is no longer wanted is dropped.
    pub fn point_read(&mut self, number: u64, read: Result<Lab, String>) {
        let AreaColour::Point(point) = &mut self.colour else {
            return;
        };
        if number != point.number {
            return;
        }
        match read {
            Ok(colour) => point.colour = Some(colour),
            Err(problem) => {
                self.colour = self.without_own();
                self.problem = Some(OutlineProblem::Point(problem));
            }
        }
    }

    /// Where the colour came from at first.
    fn without_own(&self) -> AreaColour {
        let input = self.opened.as_ref().map(|o| &o.area.input);
        if input.is_some_and(has_colour) {
            AreaColour::Saved
        } else {
            AreaColour::Outlined
        }
    }

    /// A paint that cannot be mixed is the only step of its area.
    pub fn take_paint(&mut self, paint: PaintId, is_mixable: bool) {
        if !is_mixable {
            self.steps = None;
        }
        self.problem = None;
        self.choosing = None;
        self.colour = AreaColour::Paint(paint);
    }

    /// The mix that was put together becomes the colour. `false` if there is none.
    pub fn take_mix(&mut self, predicted: Option<Lab>) -> bool {
        let (Some(mixing), Some(colour)) = (&self.mixing, predicted) else {
            return false;
        };
        self.colour = AreaColour::Mix(mixing.parts.clone(), colour);
        self.problem = None;
        self.choosing = None;
        true
    }

    /// The colour of another area.
    pub fn take_same(&mut self, area: &str) {
        self.problem = None;
        self.choosing = None;
        self.colour = AreaColour::Same(area.to_owned());
    }

    /// Whether a colour is being chosen in the picture.
    pub fn is_pointing(&self) -> bool {
        matches!(self.choosing, Some(Choosing::Point(_)))
    }

    /// Whether it gets another colour than it had when it was opened.
    pub fn is_recoloured(&self) -> bool {
        match self.colour {
            AreaColour::Saved => false,
            AreaColour::Outlined => {
                let input = self.opened.as_ref().map(|o| &o.area.input);
                input.is_some_and(has_colour)
            }
            _ => true,
        }
    }

    /// The colour of what is outlined.
    pub fn take_outlined(&mut self) {
        self.problem = None;
        self.choosing = None;
        self.colour = AreaColour::Outlined;
    }

    // Shadow and highlights

    /// Turns a step on or off. `chosen` are those that were on until now.
    pub fn switch(&mut self, step: Step, chosen: &[Step]) {
        let was_on = chosen.contains(&step);
        let mut steps = chosen.to_vec();
        steps.retain(|s| *s != step);
        if !was_on {
            steps.push(step);
        }
        if step == Step::Shadow {
            self.is_without_shadow = was_on;
        }
        let is_first = step.is_highlight() && !chosen.iter().any(|s| s.is_highlight());
        if is_first && !self.goes_without_shadow() {
            steps.push(Step::Shadow);
        }
        if was_on && self.brushed == Some(step) {
            self.brushed = None;
        }
        steps.push(Step::Base);
        let used = Step::ALL.into_iter().filter(|s| steps.contains(s));
        self.steps = Some(used.collect());
    }

    /// Whether highlights come without a shadow, because the user wanted it so.
    fn goes_without_shadow(&self) -> bool {
        let saved = self.opened.as_ref();
        let saved = saved.and_then(|o| o.area.input.steps.as_ref());
        self.is_without_shadow
            || saved.is_some_and(|steps| {
                steps.iter().any(|s| s.is_highlight()) && !steps.contains(&Step::Shadow)
            })
    }

    /// Takes the brush for a highlight, or back for the outline.
    pub fn brush_highlight(&mut self, step: Option<Step>) {
        self.brushed = step;
        self.erases = true;
    }

    /// Where highlights are not painted in this picture.
    pub fn left_out(&self, picture: &str) -> Option<&LeaveOut> {
        let is_here = self.left_in.as_deref() == Some(picture);
        is_here.then_some(&self.left_out)
    }

    /// Takes the brushed highlight away, or brings it back.
    pub fn brush_over(&mut self, points: &[[f64; 2]], radius: f64) {
        let Some((step, picture)) = self.brushed.zip(self.used().map(|(id, _)| id.clone())) else {
            return;
        };
        self.problem = None;
        if self.left_in.as_ref() != Some(&picture) {
            self.left_in = Some(picture);
            self.left_out = LeaveOut::default();
            self.started = LeaveOut::default();
        }
        let strokes = self.left_out.of_mut(step);
        if self.erases || adds_any(strokes) {
            // Fails only for a stroke without points or without a width.
            strokes.extend(Stroke::line(points, radius, !self.erases));
        }
    }

    pub fn can_undo_brush(&self) -> bool {
        self.brushed
            .is_some_and(|step| self.left_out.of(step).len() > self.started.of(step).len())
    }

    /// Takes back the last stroke over the brushed highlight.
    pub fn undo_brush(&mut self) {
        if let Some(step) = self.brushed.filter(|_| self.can_undo_brush()) {
            self.left_out.of_mut(step).pop();
        }
    }

    /// What is left out from now on, if that is something else than what is saved.
    fn newly_left_out(&self) -> Option<LeaveOut> {
        let (picture, _) = self.used()?;
        let saved = self.opened.as_ref();
        let saved = saved.filter(|o| o.picture() == Some(picture));
        let saved = saved.map(|o| o.area.leave_out.clone()).unwrap_or_default();
        let mut own = self.left_out(picture).cloned().unwrap_or_default();
        if own == saved {
            return None;
        }
        for step in Step::HIGHLIGHTS {
            let strokes = own.of_mut(step);
            if !leaves_any(strokes) {
                strokes.clear();
            }
        }
        (own != saved).then_some(own)
    }

    /// The picture and the outlines that the area gets: from the shown picture, unless only another
    /// one has some.
    pub(crate) fn used(&self) -> Option<(&String, &Vec<Outline>)> {
        let of = |id: &String| {
            let (id, sheet) = self.sheets.get_key_value(id)?;
            (!sheet.outlines.is_empty()).then_some((id, &sheet.outlines))
        };
        of(&self.picture).or_else(|| of(self.marked.as_ref()?))
    }

    /// Whether it still is where it was when it was opened.
    pub(crate) fn has_saved_place(&self) -> bool {
        let Some(opened) = &self.opened else {
            return false;
        };
        match (self.used(), opened.picture()) {
            (Some((id, outlines)), Some(saved)) => {
                id == saved && *outlines == opened.area.input.outlines
            }
            (used, saved) => used.is_none() && saved.is_none(),
        }
    }

    /// Whether it is outlined in a picture of a model, whose grey is not the colour of anything.
    pub fn is_in_model(&self, pictures: &[ProjectPicture]) -> bool {
        let id = self.used().map_or(&self.picture, |(id, _)| id);
        pictures.iter().any(|p| p.id == *id && p.model.is_some())
    }

    /// Why the picture that is outlined in, or the shape in it, cannot be read.
    pub fn lost_shape(&self) -> Option<&PictureProblem> {
        self.sheet()?.opened.as_ref()?.as_ref().err()
    }

    /// Whether a colour has to be chosen before there can be recipes.
    pub fn needs_colour(&self, pictures: &[ProjectPicture]) -> bool {
        self.colour == AreaColour::Outlined && self.is_in_model(pictures)
    }

    /// Nothing was saved. `is_outdated` if someone else changed the area.
    pub fn refused(&mut self, error: Arc<DataError>, is_outdated: bool) {
        self.saving = None;
        self.is_outdated |= is_outdated;
        self.problem = Some(OutlineProblem::Data(error));
    }

    /// After someone else changed the area, the next attempt starts from its newest state. If it is
    /// gone, what the user entered becomes a new one.
    pub fn refresh(&mut self, now: &Arc<Stored>) {
        if !std::mem::take(&mut self.is_outdated) {
            return;
        }
        let Some(opened) = &mut self.opened else {
            return;
        };
        let mut areas = now.project.areas.iter();
        if let Some(area) = areas.find(|a| a.name() == opened.area.name()) {
            opened.area = area.clone();
            opened.seen = now.clone();
            if self.left_out == self.started {
                self.left_out.clone_from(&area.leave_out);
                self.started.clone_from(&area.leave_out);
                self.left_in = opened.picture().cloned();
            }
            return;
        }
        self.opened = None;
        if self.colour == AreaColour::Saved {
            self.colour = AreaColour::Outlined;
        }
    }

    /// The outlines in this picture, as they are now.
    pub fn outlines_in(&self, picture: &str) -> Option<&Vec<Outline>> {
        self.sheets.get(picture).map(|s| &s.outlines)
    }

    /// What has to be saved, and nothing if something is missing, which is told then.
    pub fn ready(&mut self, now: &Arc<Stored>, around: &Around) -> Ready {
        let project = &now.project;
        self.problem = None;
        self.refresh(now);
        let own = self.opened.as_ref().map(|o| o.area.name());
        let others = project.areas.iter().map(ProjectArea::name);
        let others = others.filter(|n| Some(*n) != own);
        let name = match (self.name.trim(), own) {
            ("", Some(own)) => own.to_owned(),
            ("", None) => free_name(&around.name, others.clone()),
            (name, _) => name.to_owned(),
        };
        self.name_problem = NameProblem::of(&name, others);

        let used = self.used().map(|(id, o)| (id.clone(), o.clone()));
        if used.is_none() && self.colour == AreaColour::Outlined {
            self.problem = Some(OutlineProblem::NothingOutlined);
        } else if self.needs_colour(&project.pictures) {
            self.problem = Some(OutlineProblem::NoColour);
        }
        if self.name_problem.is_some() || self.problem.is_some() || self.saving.is_some() {
            return Ready::No;
        }

        let label = |id: &String| {
            let mut pictures = project.pictures.iter();
            pictures.find(|p| p.id == *id).map(|p| p.label.as_str())
        };
        let old = self.opened.as_ref().map(|o| &o.area.input);
        let before = self.opened.as_ref().and_then(Opened::picture);
        let mut fields = Map::new();
        let mut set = |field: &str, value: Value| {
            fields.insert(field.to_owned(), value);
        };
        match &used {
            Some((id, outlines)) => {
                if before != Some(id) || old.is_none_or(|o| o.outlines != *outlines) {
                    set("picture", json!(label(id)));
                    set("outlines", json!(outlines));
                }
            }
            None if before.is_some() => {
                set("picture", Value::Null);
                set("outlines", Value::Null);
            }
            None => {}
        }
        if self.steps.as_ref() != old.and_then(|o| o.steps.as_ref()) {
            set("steps", json!(self.steps));
        }
        let left_out = self.newly_left_out();
        let (colours, paint) = match &self.colour {
            AreaColour::Saved | AreaColour::Outlined => (Value::Null, Value::Null),
            AreaColour::Point(point) => {
                let place = json!({ "picture": label(&point.picture), "at": point.at });
                (json!({ "base": place }), Value::Null)
            }
            AreaColour::Paint(paint) => (Value::Null, json!(paint.to_ref())),
            AreaColour::Mix(_, colour) => (json!({ "base": lab(*colour) }), Value::Null),
            AreaColour::Same(area) => match project.areas.iter().find(|a| a.name() == area) {
                Some(area) => colour_of_area(area),
                None => {
                    let gone = Problem::ProjectChanged(project.name.clone());
                    self.colour = self.without_own();
                    self.problem = Some(OutlineProblem::Data(Arc::new(DataError::Request(gone))));
                    return Ready::No;
                }
            },
        };
        let is_recoloured = self.is_recoloured();
        if is_recoloured {
            for (field, value) in [("colours", &colours), ("paint", &paint)] {
                let had = old.is_some_and(|o| match field {
                    "paint" => o.paint.is_some(),
                    _ => !o.colours.is_empty(),
                });
                if had || !value.is_null() {
                    set(field, value.clone());
                }
            }
        }
        let is_renamed = self.opened.as_ref().is_some_and(|o| o.area.name() != name);
        if old.is_some() && fields.is_empty() && !is_renamed && left_out.is_none() {
            return Ready::Unchanged;
        }
        let old_name = self.opened.as_ref().map(|o| o.area.name().to_owned());
        let mut touches: Vec<_> = old_name.iter().cloned().map(Touched::Area).collect();
        if old_name.as_ref() != Some(&name) {
            touches.push(Touched::Area(name.clone()));
        }
        let mut plan = Replan::default();
        if let Some(former) = old_name.clone().filter(|_| is_renamed) {
            plan.rename_areas.push(AreaRename {
                name: former,
                new_name: name.clone(),
            });
        }
        let own_name = old_name.unwrap_or_else(|| name.clone());
        plan.leave_out
            .extend(left_out.map(|own| (own_name.clone(), own)));
        let mut repainted = Vec::new();
        if !fields.is_empty() {
            fields.insert("name".into(), json!(own_name));
            let area = serde_json::from_value(Value::Object(fields));
            plan.areas.push(area.expect("an object"));
        }
        if is_recoloured {
            repainted.push(own_name.clone());
        }
        let alike = around
            .alike
            .iter()
            .filter(|_| is_recoloured && !self.is_only_here);
        for other in alike.filter(|a| **a != own_name) {
            let fields = json!({ "name": other, "colours": colours, "paint": paint });
            plan.areas
                .push(serde_json::from_value(fields).expect("an object"));
            touches.push(Touched::Area(other.clone()));
            repainted.push(other.clone());
        }
        let recipes = repainted.iter().flat_map(|area| {
            // A renamed area has its new name already when it gets its recipes.
            let area = if *area == own_name { &name } else { area };
            around.recipes.iter().map(|(step, parts)| OwnRecipe {
                at: StepAt::area(area, *step),
                ingredients: ingredients(parts),
            })
        });
        let recipes = recipes.collect();
        let seen = self.opened.as_ref().map_or(now, |o| &o.seen);
        self.name = name;
        Ready::Save(Box::new(ProjectChange {
            seen: seen.clone(),
            touches,
            change: Change::Paint {
                plan: Box::new(plan),
                repainted: repainted
                    .iter()
                    .map(|area| StepRef::area(area, None))
                    .collect(),
                recipes,
            },
        }))
    }

    /// Removes the area.
    pub fn removal(&self) -> Option<ProjectChange> {
        let Opened { seen, area } = self.opened.as_ref()?;
        let name = area.name().to_owned();
        let steps = area
            .steps
            .iter()
            .map(|s| Touched::Step(StepAt::area(&name, s.step)));
        let mut touches: Vec<_> = steps.collect();
        touches.push(Touched::Area(name.clone()));
        let plan = Replan {
            remove_areas: vec![name],
            lose_done: true,
            ..Default::default()
        };
        Some(ProjectChange {
            seen: seen.clone(),
            touches,
            change: Change::Plan(Box::new(plan)),
        })
    }
}

pub(super) fn lab(colour: Lab) -> Value {
    json!(Colour::Lab([colour.l, colour.a, colour.b]))
}

/// What gives another area the same colours, as `colours` and `paint`.
fn colour_of_area(area: &ProjectArea) -> (Value, Value) {
    let input = &area.input;
    if let Some(paint) = &input.paint {
        return (Value::Null, json!(paint));
    }
    if !input.colours.is_empty() {
        return (json!(input.colours), Value::Null);
    }
    let measured = area.steps.iter().filter_map(|s| {
        let colour = s.original_colour.as_ref()?;
        Some((s.step.name().to_owned(), json!(colour)))
    });
    (Value::Object(measured.collect()), Value::Null)
}

/// This name, with a number if it is used already.
fn free_name<'a>(name: &str, others: impl Iterator<Item = &'a str> + Clone) -> String {
    let is_free = |name: &String| NameProblem::of(name, others.clone()).is_none();
    let numbered = (2..).map(|n| format!("{name} {n}"));
    let mut names = std::iter::once(name.to_owned()).chain(numbered);
    // A name that is too long is never free.
    names.by_ref().take(1000).find(is_free).unwrap_or_default()
}

#[derive(Debug)]
pub enum Ready {
    /// Something is missing.
    No,
    /// There is nothing to save.
    Unchanged,
    Save(Box<ProjectChange>),
}

#[cfg(test)]
mod tests {
    use paint_core::{
        colour::Lab,
        message::Problem,
        plan::{PictureKind, Pictures},
        project::Project,
        projects::ProjectStore,
    };

    use super::*;

    const SQUARE: [[f64; 2]; 4] = [[0.1, 0.1], [0.5, 0.1], [0.5, 0.5], [0.1, 0.5]];

    fn square() -> Vec<Outline> {
        vec![SQUARE.iter().map(|c| c.to_vec()).collect()]
    }

    fn picture(label: &str) -> ProjectPicture {
        serde_json::from_value(json!({
            "id": format!("id-{label}"), "label": label, "kind": PictureKind::Reference,
            "file": format!("{label}.png"), "added": "2026-01-01T00:00:00Z",
        }))
        .unwrap()
    }

    fn area(input: Value) -> ProjectArea {
        serde_json::from_value(json!({
            "input": input, "steps": [], "share": 0.2, "share_estimated": false,
            "size": "normal", "several_colours": false,
        }))
        .unwrap()
    }

    fn stored(areas: Vec<ProjectArea>) -> Arc<Stored> {
        let dir = tempfile::tempdir().unwrap();
        let project = Project::without_areas("Knight", None, &Pictures::default()).unwrap();
        let store = ProjectStore::new(dir.path());
        let mut stored = store.save_new(project, &Pictures::default(), None).unwrap();
        stored.project.pictures = ["front", "back"].map(picture).into();
        stored.project.areas = areas;
        Arc::new(stored)
    }

    fn around() -> Around {
        Around {
            name: "Part".into(),
            ..Default::default()
        }
    }

    /// A new area in the front picture.
    fn begin(stored: &Arc<Stored>) -> Outlining {
        let mut own = Outlining::new(1, "id-front");
        assert!(own.show(stored, &picture("front")).is_some());
        own.sheet_opened("id-front", Ok(()));
        own
    }

    /// The number of what is asked for.
    fn number(ask: Option<Sketch>) -> u64 {
        match ask.unwrap() {
            Sketch::Mark(_, number, _) | Sketch::Draw(_, number, _) | Sketch::Undo(_, number) => {
                number
            }
            other => panic!("{other:?}"),
        }
    }

    fn outlined(own: &mut Outlining) {
        let mark = number(own.mark(vec![[0.2, 0.2]], 0.01));
        let picture = own.picture.clone();
        own.outlined(&picture, mark, square());
    }

    fn change(ready: Ready) -> (Vec<Touched>, Replan) {
        match ready {
            Ready::Save(change) => match change.change {
                Change::Paint { plan, .. } => (change.touches, *plan),
                other => panic!("{other:?}"),
            },
            other => panic!("{other:?}"),
        }
    }

    fn fields(plan: &Replan) -> String {
        format!("{:?}", plan.areas)
    }

    fn cloak() -> ProjectArea {
        area(json!({ "name": "cloak", "picture": "front", "outlines": square() }))
    }

    #[test]
    fn what_is_missing_is_told() {
        let stored = stored(vec![cloak()]);
        let mut own = begin(&stored);
        assert!(matches!(own.ready(&stored, &around()), Ready::No));
        assert_eq!(own.name_problem, None, "it can do without a name");
        assert!(matches!(own.problem, Some(OutlineProblem::NothingOutlined)));
        own.name = " Cloak".into();
        outlined(&mut own);
        assert!(own.problem.is_none(), "it is gone with the first mark");
        assert!(matches!(own.ready(&stored, &around()), Ready::No));
        assert_eq!(own.name_problem, Some(NameProblem::Used));
        own.name = "x".repeat(81);
        assert!(matches!(own.ready(&stored, &around()), Ready::No));
        assert_eq!(own.name_problem, Some(NameProblem::TooLong(80)));
        own.name = " belt ".into();
        let (touches, plan) = change(own.ready(&stored, &around()));
        assert_eq!(touches, [Touched::Area("belt".into())]);
        assert!(fields(&plan).contains("front"));
    }

    #[test]
    fn a_picture_that_lost_its_shape_can_only_be_drawn_in() {
        let stored = stored(Vec::new());
        let mut own = begin(&stored);
        assert!(own.show(&stored, &picture("back")).is_some());
        let lost = PictureProblem::ShapeMissing {
            file: "back-shape.png".into(),
            detail: None,
        };
        own.sheet_opened("id-back", Err(lost));
        assert_eq!(own.tool, Tool::Draw);
        own.tool = Tool::Add;
        assert!(own.mark(vec![[0.2, 0.2]], 0.01).is_none());
        for corner in &SQUARE[..3] {
            own.corner(*corner);
        }
        let shape = number(own.close_shape());
        assert!(own.is_waiting());
        own.outlined("id-back", shape, square());
        assert!(!own.is_waiting());

        own.show(&stored, &picture("front"));
        own.tool = Tool::Add;
        assert!(own.mark(vec![[0.2, 0.2]], 0.01).is_some());
        own.show(&stored, &picture("back"));
        assert_eq!(own.tool, Tool::Draw);
    }

    #[test]
    fn tools_add_take_away_and_draw() {
        let stored = stored(Vec::new());
        let mut own = begin(&stored);
        let adds = |own: &mut Outlining| match own.mark(vec![[0.2, 0.2]], 0.01) {
            Some(Sketch::Mark(_, _, mark)) => mark.adds,
            other => panic!("{other:?}"),
        };
        assert!(adds(&mut own));
        own.tool = Tool::TakeAway;
        assert!(!adds(&mut own));
        own.tool = Tool::Draw;
        for corner in &SQUARE[..2] {
            own.corner(*corner);
        }
        assert!(own.close_shape().is_none(), "two corners are no shape");
        own.corner(SQUARE[2]);
        assert!(own.undo().is_none(), "only a corner is taken back");
        assert_eq!(own.sheet().unwrap().corners.len(), 2);
        own.corner(SQUARE[2]);
        let Some(Sketch::Draw(_, _, shape)) = own.close_shape() else {
            panic!("not closed");
        };
        assert_eq!(shape.len(), 3);
        assert!(own.sheet().unwrap().corners.is_empty());
        for _ in 0..3 {
            assert!(matches!(own.undo(), Some(Sketch::Undo(..))));
        }
        assert!(own.undo().is_none() && !own.sheet().unwrap().can_undo());
    }

    #[test]
    fn marks_stay_visible_until_their_outline_is_there() {
        let stored = stored(Vec::new());
        let mut own = begin(&stored);
        let first = number(own.mark(vec![[0.2, 0.2]], 0.01));
        let second = number(own.mark(vec![[0.3, 0.3]], 0.01));
        assert_eq!(own.sheet().unwrap().pending.len(), 2);
        own.outlined("id-front", first, square());
        assert_eq!(own.sheet().unwrap().pending.len(), 1);
        assert!(own.is_waiting());
        own.outlined("id-front", second, Vec::new());
        assert!(own.sheet().unwrap().pending.is_empty() && !own.is_waiting());
        own.outlined("id-front", first, square());
        assert!(own.sheet().unwrap().outlines.is_empty(), "it came too late");
    }

    #[test]
    fn each_picture_keeps_what_is_outlined_in_it() {
        let stored = stored(Vec::new());
        let mut own = begin(&stored);
        own.name = "cloak".into();
        outlined(&mut own);
        assert!(own.show(&stored, &picture("back")).is_some());
        assert!(own.sheet().unwrap().outlines.is_empty());
        let (_, plan) = change(own.ready(&stored, &around()));
        assert!(fields(&plan).contains("front"), "nothing is outlined here");
        outlined(&mut own);
        let (_, plan) = change(own.ready(&stored, &around()));
        assert!(fields(&plan).contains("back"));
        assert!(own.show(&stored, &picture("front")).is_none());
        assert_eq!(own.sheet().unwrap().outlines, square());
    }

    #[test]
    fn a_colour_comes_from_a_place_or_a_paint() {
        let stored = stored(Vec::new());
        let mut own = begin(&stored);
        own.name = "cloak".into();
        let point = |own: &mut Outlining, at| match own.point(&stored, &picture("back"), at) {
            Sketch::Point { number, .. } => number,
            other => panic!("{other:?}"),
        };
        let first = point(&mut own, [0.1, 0.2]);
        let second = point(&mut own, [0.3, 0.4]);
        own.point_read(first, Ok(Lab::new(1.0, 0.0, 0.0)));
        assert!(own.is_waiting(), "only the last place counts");
        own.point_read(second, Ok(Lab::new(2.0, 0.0, 0.0)));
        assert!(!own.is_waiting());
        // Without an outline, the colour is enough.
        let (_, plan) = change(own.ready(&stored, &around()));
        let text = fields(&plan);
        assert!(text.contains("back") && text.contains("0.4") && !text.contains("outlines"));
        let gone = point(&mut own, [0.5, 0.5]);
        own.point_read(gone, Err("too bright".into()));
        assert_eq!(own.colour, AreaColour::Outlined);
        assert!(matches!(&own.problem, Some(OutlineProblem::Point(p)) if p == "too bright"));

        own.steps = Some(vec![Step::Base]);
        let id = |code: &str| PaintId {
            vendor: "Vallejo".into(),
            code: code.into(),
        };
        own.take_paint(id("72.021"), true);
        assert!(own.steps.is_some());
        own.take_paint(id("72.056"), false);
        assert!(own.steps.is_none(), "it is the only step");
        let (_, plan) = change(own.ready(&stored, &around()));
        assert!(fields(&plan).contains("72.056"));
    }

    #[test]
    fn only_what_changed_in_an_area_is_saved() {
        let painted = area(json!({
            "name": "cloak", "picture": "front", "outlines": square(),
            "paint": { "vendor": "Vallejo", "code": "72.021" },
        }));
        let stored = stored(vec![painted.clone()]);
        let mut own = Outlining::of(1, "id-front", &stored, &painted);
        own.show(&stored, &picture("front"));
        assert!(!own.is_touched());
        assert!(matches!(own.ready(&stored, &around()), Ready::Unchanged));
        own.show(&stored, &picture("back"));
        assert!(matches!(own.ready(&stored, &around()), Ready::Unchanged));
        own.name = "cape".into();
        own.steps = Some(vec![Step::Base]);
        assert!(own.is_touched());
        let (touches, plan) = change(own.ready(&stored, &around()));
        let areas = ["cloak", "cape"].map(|a| Touched::Area(a.into()));
        assert_eq!(touches, areas);
        assert_eq!(plan.rename_areas[0].new_name, "cape");
        let text = fields(&plan);
        assert!(
            text.contains("steps")
                && !text.contains("surface")
                && !text.contains("outlines")
                && !text.contains("paint")
        );
        own.point(&stored, &picture("back"), [0.5, 0.5]);
        let (_, plan) = change(own.ready(&stored, &around()));
        assert!(fields(&plan).contains("\"paint\": Null"));
    }

    #[test]
    fn after_a_refusal_the_newest_state_counts() {
        let before = stored(vec![cloak()]);
        let mut own = Outlining::of(1, "id-front", &before, &before.project.areas[0]);
        own.show(&before, &picture("front"));
        own.steps = Some(vec![Step::Base]);
        assert!(matches!(own.ready(&before, &around()), Ready::Save(_)));
        own.saving = Some(5);
        assert!(
            matches!(own.ready(&before, &around()), Ready::No),
            "it is being saved"
        );
        let error = DataError::Request(Problem::ProjectChanged("Knight".into()));
        own.refused(Arc::new(error), true);
        assert!(own.steps.is_some(), "what was entered stays");
        let mut newer = cloak();
        newer.input.steps = Some(vec![Step::Base]);
        let after = stored(vec![newer]);
        assert!(matches!(own.ready(&after, &around()), Ready::Unchanged));
    }
}
