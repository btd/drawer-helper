//! A 3D model that is turned, and the pictures that are taken of it.

use std::sync::Arc;

use paint_core::{
    message::ModelProblem,
    model::{ModelView, PartColour, Side, View},
    projects::{DataError, Deleted, Stored},
    stl::{DIRECTIONS, Model},
};

use super::{Create, Place, State};
use crate::work::Outcome;

/// How far one press turns, in degrees.
pub const STEP: f64 = 15.0;
/// How much larger or smaller one press makes the model.
pub const LARGER: f64 = 1.5;
/// How far one press moves an enlarged view, as a share of what is seen.
const MOVE: f64 = 0.2;

/// Why no model is shown.
#[derive(Clone, Debug)]
pub enum OpenProblem {
    Model(ModelProblem),
    /// The choice of files could not be shown.
    NoDialog(String),
}

/// Why no picture was taken.
#[derive(Clone, Debug)]
pub enum TakeProblem {
    /// It is there already, under this name.
    Same(String),
    Data(Arc<DataError>),
}

#[derive(Debug)]
pub enum Stage {
    /// No model is chosen.
    Empty(Option<OpenProblem>),
    /// How many files are read, and how many there are.
    Reading(usize, usize),
    Open(Box<OpenedModel>),
}

#[derive(Debug)]
pub struct OpenedModel {
    pub model: Arc<Model>,
    pub colours: Vec<PartColour>,
    pub view: View,
    /// The view on screen, and whether it is sharp.
    pub drawn: Option<(View, bool)>,
}

/// A picture that was taken since the model was opened.
#[derive(Debug)]
pub struct Taken {
    pub id: String,
    pub label: String,
    /// The project after it, as long as it can be taken back.
    after: Option<Arc<Stored>>,
}

/// How the newest picture is taken back.
#[derive(Debug)]
pub enum TakeBack {
    /// It is the last change of the project.
    Change,
    /// It has created the project, so the project is deleted.
    Project(Arc<Stored>),
}

/// A picture that is being drawn or saved. It is saved too if the place is left.
#[derive(Debug)]
pub struct Taking {
    /// First of the drawing, then of the change.
    pub number: u64,
    pub label: String,
    pub id: String,
    /// The folder of the project. A new one has none yet.
    pub folder: Option<String>,
}

#[derive(Debug)]
pub struct ModelPlace {
    /// Tells answers apart.
    pub number: u64,
    /// Where "back" leads. A new project is created by the first picture.
    pub from: Place,
    pub stage: Stage,
    /// The view of the picture that was taken last in this project.
    known: Option<ModelView>,
    pub taken: Vec<Taken>,
    pub problem: Option<TakeProblem>,
    /// What the user had entered for the project that the first picture created.
    entered: Option<Create>,
    /// Number of the change that takes a picture back.
    pub taking_back: Option<u64>,
}

impl OpenedModel {
    fn new(model: Arc<Model>, view: View) -> Self {
        Self {
            colours: model.part_colours(),
            model,
            view,
            drawn: None,
        }
    }

    /// Positive values follow a surface that moves to the right, and down.
    pub fn turn(&mut self, [right, down]: [f64; 2]) {
        self.view.turn[0] -= right;
        self.view.turn[1] += down;
    }

    pub fn show(&mut self, side: Side) {
        self.view.turn = side.turn();
        self.fit();
    }

    pub fn is_at(&self, side: Side) -> bool {
        self.view.turn == side.turn()
    }

    pub fn fit(&mut self) {
        self.view.zoom = 1.0;
        self.view.centre = [0.5; 2];
    }

    pub fn is_whole(&self) -> bool {
        self.view.zoom <= 1.0
    }

    /// Keeps the place that is seen at `at`, as fractions of the picture on screen.
    pub fn enlarge(&mut self, by: f64, at: [f64; 2]) {
        let before = self.view.zoom;
        self.view.zoom *= by;
        self.view.tidy();
        let shift = 1.0 / before - 1.0 / self.view.zoom;
        for (centre, at) in self.view.centre.iter_mut().zip(at) {
            *centre += (at - 0.5) * shift;
        }
    }

    /// Moves what is seen, by shares of it.
    pub fn shift(&mut self, by: [f64; 2]) {
        for (centre, by) in self.view.centre.iter_mut().zip(by) {
            *centre += by / self.view.zoom;
        }
    }

    pub fn shift_step(&mut self, by: [f64; 2]) {
        self.shift(by.map(|v| v * MOVE));
    }

    /// Another direction points up.
    pub fn stand_up(&mut self) {
        let now = DIRECTIONS.iter().position(|d| *d == self.view.up);
        let next = now.map_or(0, |now| (now + 1) % DIRECTIONS.len());
        self.view.up = DIRECTIONS[next];
        self.view.front = 0.0;
        self.show(Side::Front);
    }

    pub fn is_shown(&self, part: usize) -> bool {
        !self.view.is_hidden(&self.model.parts[part])
    }

    pub fn shown(&self) -> usize {
        let all = 0..self.model.parts.len();
        all.filter(|p| self.is_shown(*p)).count()
    }

    pub fn hide(&mut self, part: usize, hides: bool) {
        self.view.hide(&self.model, part, hides);
        self.fit();
    }

    pub fn only(&mut self, only: usize) {
        for part in 0..self.model.parts.len() {
            self.view.hide(&self.model, part, part != only);
        }
        self.fit();
    }

    pub fn show_all(&mut self) {
        self.view.hidden.clear();
        self.fit();
    }

    fn is_sharp(&self) -> bool {
        self.shown() == 0
            || self
                .drawn
                .as_ref()
                .is_some_and(|(view, is_sharp)| *is_sharp && *view == self.view)
    }
}

impl ModelPlace {
    pub fn is_new(&self) -> bool {
        self.from == Place::Create
    }

    pub fn opened(&self) -> Option<&OpenedModel> {
        match &self.stage {
            Stage::Open(opened) => Some(opened),
            _ => None,
        }
    }

    pub fn opened_mut(&mut self) -> Option<&mut OpenedModel> {
        match &mut self.stage {
            Stage::Open(opened) => Some(opened),
            _ => None,
        }
    }

    pub fn is_waiting(&self) -> bool {
        self.taking_back.is_some()
            || match &self.stage {
                Stage::Empty(_) => false,
                Stage::Reading(..) => true,
                Stage::Open(opened) => !opened.is_sharp(),
            }
    }

    /// Chosen by the user in place of the known one, which is another model then.
    pub fn choose_other(&mut self) {
        self.known = None;
        self.problem = None;
        self.stage = Stage::Empty(None);
    }

    /// Takes over the model, with what is known about it from the last picture.
    pub fn read(
        &mut self,
        folder: std::path::PathBuf,
        files: Option<Vec<String>>,
        model: Arc<Model>,
    ) {
        let mut view = View::new(folder, &model);
        view.files = files;
        if let Some(known) = &self.known {
            (view.up, view.front) = (known.up, known.front);
            for part in &known.hidden {
                // The files may be others now.
                if let Ok(part) = model.part(part) {
                    view.hide(&model, part, true);
                }
            }
            view.tidy();
        }
        let mut opened = OpenedModel::new(model, view);
        if opened.shown() == 0 {
            opened.show_all();
        }
        self.stage = Stage::Open(Box::new(opened));
    }
}

impl State {
    /// Shows the model of the open project, or asks for one. Returns the folder and the files to
    /// read.
    pub fn open_model(&mut self) -> Option<(std::path::PathBuf, Option<Vec<String>>)> {
        let from = self.place;
        let known = (from != Place::Create)
            .then(|| {
                let mut pictures = self.open.as_ref()?.pictures().iter().rev();
                pictures.find_map(|p| p.model.clone())
            })
            .flatten();
        let read = known
            .as_ref()
            .map(|k| ((&k.folder).into(), k.files.clone()));
        self.go(Place::Model);
        self.model = Some(ModelPlace {
            number: 0,
            from,
            stage: Stage::Empty(None),
            known,
            taken: Vec::new(),
            problem: None,
            entered: None,
            taking_back: None,
        });
        read
    }

    pub fn opened_model(&mut self) -> Option<&mut OpenedModel> {
        self.model.as_mut()?.opened_mut()
    }

    /// The first picture has created this project.
    pub(crate) fn model_created(&mut self, entered: Option<Create>, stored: &Arc<Stored>) {
        if let Some(model) = &mut self.model {
            model.from = Place::Project;
            model.entered = entered;
        }
        self.place = Place::Model;
        self.picture_taken(stored);
    }

    /// The picture that was being saved is there, and can be taken back.
    pub(crate) fn picture_taken(&mut self, after: &Arc<Stored>) {
        if let Some((model, taking)) = self.model.as_mut().zip(self.taking.take()) {
            model.problem = None;
            model.taken.push(Taken {
                id: taking.id,
                label: taking.label,
                after: Some(after.clone()),
            });
        }
    }

    /// How the newest picture can be taken back. Not after any other change of the project.
    pub fn can_take_back(&self) -> Option<TakeBack> {
        let model = self.model.as_ref()?;
        let after = model.taken.last()?.after.as_ref()?;
        let open = self.open.as_ref()?;
        if open.loaded.as_ref()?.stored.revision != after.revision {
            return None;
        }
        if model.entered.is_some() && model.taken.len() == 1 {
            return Some(TakeBack::Project(after.clone()));
        }
        let last = open.to_undo()?;
        (last.revision == after.revision).then_some(TakeBack::Change)
    }

    /// The newest picture is no longer there, and the ones before it stay.
    pub(crate) fn taken_back(&mut self) {
        if let Some(model) = &mut self.model {
            model.taking_back = None;
            model.taken.pop();
            for taken in &mut model.taken {
                taken.after = None;
            }
        }
    }

    /// Whether the project that the first picture had created is deleted again.
    pub(crate) fn creation_taken_back(&mut self, number: u64, outcome: Outcome<Deleted>) -> bool {
        if let Some(model) = &mut self.model {
            model.taking_back = None;
        }
        match &outcome {
            Ok(deleted) => self.unlist(deleted),
            Err(_) => return self.deleted(number, outcome),
        }
        self.saving.remove(&number);
        if let Some(model) = &mut self.model {
            model.from = Place::Create;
            self.create = model.entered.take();
            self.open = None;
            self.drafts.clear();
            self.taken_back();
        }
        true
    }

    /// Whether this answer belongs to the picture that is being taken.
    pub fn is_taking(&self, number: u64) -> bool {
        self.taking.as_ref().is_some_and(|t| t.number == number)
    }

    /// A change of the project is saved or refused. Whether it belongs to the pictures of the model.
    pub(crate) fn view_saved(
        &mut self,
        number: u64,
        outcome: Outcome<(Arc<Stored>, Option<String>)>,
    ) -> bool {
        if self.model.as_ref().and_then(|m| m.taking_back) == Some(number) {
            match outcome {
                Ok(_) => self.taken_back(),
                Err(_) => {
                    self.model.as_mut().expect("it is there").taking_back = None;
                    return false;
                }
            }
            return true;
        }
        if !self.is_taking(number) {
            return false;
        }
        // Told as usual if the place was left.
        let is_here = self.model.is_some();
        match outcome {
            Ok((stored, None)) => self.picture_taken(&stored),
            Ok((_, Some(same))) => self.view_refused(TakeProblem::Same(same)),
            Err(error) => self.view_refused(TakeProblem::Data(error)),
        }
        is_here
    }

    pub(crate) fn view_refused(&mut self, problem: TakeProblem) {
        self.taking = None;
        if let Some(model) = &mut self.model {
            model.problem = Some(problem);
        }
    }
}
