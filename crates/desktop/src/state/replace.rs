//! What to do without a paint that the user cannot get.

use std::sync::Arc;

use paint_core::{
    projects::{DataError, Seen},
    replacements::{Instead, Way, WayKind},
};

use super::{Failure, Notice, Place, State};
use crate::work::{ListFor, Outcome, PaintId, Replaced, Ways};

/// Only one paint at a time is being replaced.
#[derive(Debug)]
pub struct Replacing {
    pub paint: PaintId,
    /// The projects that are changed.
    pub of: ListFor,
    /// The ways are shown.
    pub is_open: bool,
    pub ways: Option<Outcome<Box<Ways>>>,
    saving: Option<Saving>,
    pub taken: Option<TakenWay>,
    /// Why projects were not changed.
    pub left_out: Vec<Arc<DataError>>,
}

#[derive(Debug)]
struct Saving {
    number: u64,
    /// Missing while something is taken back.
    names: Option<Names>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Names {
    paint: String,
    instead: Vec<String>,
}

/// What was taken instead of the paint.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TakenWay {
    pub paint: String,
    pub instead: Vec<String>,
    /// The changed projects as they were saved.
    pub projects: Vec<Seen>,
}

impl Replacing {
    fn new(paint: PaintId, of: ListFor) -> Self {
        Self {
            paint,
            of,
            is_open: true,
            ways: None,
            saving: None,
            taken: None,
            left_out: Vec::new(),
        }
    }

    pub fn is_waiting(&self) -> bool {
        self.ways.is_none() || self.saving.is_some()
    }
}

/// The names of all paints of a way, each once.
fn names_of(way: &Way) -> Vec<String> {
    let (paint, recipes) = match &way.instead {
        Instead::Paint(paint) => (Some(&**paint), &[][..]),
        Instead::Mix(recipes) => (None, recipes.as_slice()),
    };
    let recipes = recipes
        .iter()
        .chain(way.mixed.iter().map(|(_, recipe)| recipe));
    let parts = recipes.flat_map(|r| &r.ingredients).map(|i| &i.paint);
    let mut names = Vec::new();
    for paint in paint.into_iter().chain(parts) {
        if !names.contains(&paint.name) {
            names.push(paint.name.clone());
        }
    }
    names
}

impl State {
    /// Shows the ways without this paint.
    pub fn replace(&mut self, paint: PaintId, of: ListFor) {
        self.replacing = Some(Replacing::new(paint, of));
    }

    /// What is replaced, if it is this paint.
    pub fn replacing(&self, paint: &PaintId) -> Option<&Replacing> {
        self.replacing.as_ref().filter(|r| r.paint == *paint)
    }

    /// The page of a paint always shows the ways without it, as long as it is not owned.
    pub fn follow_opened_paint(&mut self) {
        if self.place != Place::Shelf {
            return;
        }
        let paint = self.opened_paint().filter(|p| !p.owned).map(PaintId::of);
        match paint {
            Some(paint) if self.replacing(&paint).is_some() => {}
            Some(paint) => self.replace(paint, ListFor::All),
            None => self.replacing = None,
        }
    }

    /// An answer that is no longer asked for is dropped.
    pub fn ways_found(&mut self, paint: &PaintId, of: &ListFor, ways: Outcome<Box<Ways>>) {
        let own = self.replacing.as_mut();
        if let Some(own) = own.filter(|r| r.paint == *paint && r.of == *of) {
            own.ways = Some(ways);
        }
    }

    /// A number for taking this way, and the projects to change. `None` while something else is
    /// being saved.
    pub fn take_way(&mut self, kind: WayKind) -> Option<(u64, Way, Vec<Seen>)> {
        if self.is_saving() {
            return None;
        }
        let number = self.next_number();
        let own = self.replacing.as_mut().filter(|r| r.saving.is_none())?;
        let ways = own.ways.as_ref()?.as_ref().ok()?;
        let way = ways.found.way(kind)?.clone();
        let projects = ways.needing.projects.clone();
        if projects.is_empty() {
            return None;
        }
        own.saving = Some(Saving {
            number,
            names: Some(Names {
                paint: ways.found.paint.name.clone(),
                instead: names_of(&way),
            }),
        });
        own.left_out.clear();
        Some((number, way, projects))
    }

    /// A number for taking back what was taken, and the projects.
    pub fn take_way_back(&mut self) -> Option<(u64, Vec<Seen>)> {
        if self.is_saving() {
            return None;
        }
        let number = self.next_number();
        let own = self.replacing.as_mut().filter(|r| r.saving.is_none())?;
        let projects = own.taken.as_ref()?.projects.clone();
        own.saving = Some(Saving {
            number,
            names: None,
        });
        own.left_out.clear();
        Some((number, projects))
    }

    /// Something was taken, or taken back.
    pub fn replaced(&mut self, number: u64, outcome: Outcome<Box<Replaced>>) {
        let own = self.replacing.as_mut();
        let own = own.filter(|r| r.saving.as_ref().is_some_and(|s| s.number == number));
        let (projects, left_out, open) = match outcome {
            Ok(done) => (done.projects, done.left_out, done.open),
            Err(error) => {
                if let Some(own) = own {
                    own.saving = None;
                }
                return self.notify(Notice::ProjectNotSaved(Failure(error)));
            }
        };
        if let Some(own) = own {
            let names = own.saving.take().and_then(|s| s.names);
            own.left_out = left_out;
            own.taken = names
                .filter(|_| !projects.is_empty())
                .map(|names| TakenWay {
                    paint: names.paint,
                    instead: names.instead,
                    projects,
                });
            own.is_open = own.taken.is_none();
        }
        let own = self.open.as_mut();
        if let Some(changed) = open
            && let Some(own) = own.filter(|o| o.folder == changed.loaded.stored.folder())
        {
            own.change(*changed);
            self.leave_lost_step();
        }
    }
}
