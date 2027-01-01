//! Changes of a project, applied to its newest state.

use std::sync::Arc;

use paint_core::{
    catalogue::ResolvedPaint,
    edit::{Did, ProjectEdit, compare},
    effects::Effect,
    message::Problem,
    mixer::KubelkaMunk,
    plan::Pictures,
    project::{OwnRecipe, Owner, Project, Shelf, StepAt, StepRef},
    projects::{DataError, Deleted, Stored},
    replan::{Replan, replan},
};
use serde_json::{Value, json};

use super::{Core, Loaded};

/// How often a change is worked out again because someone else saved at the same moment.
const TRIES: usize = 3;

/// A part of a project that a change replaces.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Touched {
    Name,
    Note,
    Finished,
    Order,
    /// The picture with this id.
    Picture(String),
    /// What the user gave for the area. For a new area, that its name is free.
    Area(String),
    AreaNote(String),
    Step(StepAt),
    /// For a new effect, that there is none yet.
    Effect(Effect),
}

impl Touched {
    fn read(&self, project: &Project) -> Value {
        let area = |name: &str| project.areas.iter().find(|a| a.name() == name);
        match self {
            Self::Name => json!(project.name),
            Self::Note => json!(project.note),
            Self::Finished => json!(project.finished),
            Self::Order => project.areas.iter().map(|a| a.name()).collect(),
            Self::Picture(id) => json!(project.pictures.iter().find(|p| p.id == *id)),
            Self::Area(name) => json!(area(name).map(|a| &a.input)),
            Self::AreaNote(name) => json!(area(name).map(|a| &a.note)),
            Self::Step(at) => json!(project.saved_step(at)),
            Self::Effect(own) => json!(project.effects.iter().find(|e| e.effect == *own)),
        }
    }
}

#[derive(Clone, Debug)]
pub enum Change {
    Edit(Box<ProjectEdit>),
    Plan(Box<Replan>),
    /// A plan, and recipes for steps that it has afterwards.
    Paint {
        plan: Box<Replan>,
        /// Steps that get other colours, so they are not done any more.
        repainted: Vec<StepRef>,
        recipes: Vec<OwnRecipe>,
    },
}

#[derive(Clone, Debug)]
pub struct ProjectChange {
    /// The project as the user saw it.
    pub seen: Arc<Stored>,
    /// If someone else has changed one of these since, nothing is saved.
    pub touches: Vec<Touched>,
    pub change: Change,
}

#[derive(Debug)]
pub struct Changed {
    pub did: Vec<Did>,
    pub loaded: Loaded,
    /// The last change was taken back.
    pub undone: bool,
}

/// A changed project that is not saved yet.
struct Ready {
    project: Project,
    pictures: Pictures,
    did: Vec<Did>,
}

impl Change {
    fn apply(&self, paints: &[ResolvedPaint], now: &Stored) -> Result<Ready, String> {
        let shelf = Shelf::new(paints);
        Ok(match self {
            Self::Edit(edit) => {
                let edited = edit.apply(&KubelkaMunk, &shelf, now)?;
                Ready {
                    project: edited.project,
                    pictures: edited.pictures,
                    did: edited.did,
                }
            }
            Self::Plan(change) => {
                let new = replan(&KubelkaMunk, paints, now, change)?;
                Ready {
                    did: compare(&now.project, &new.project, &shelf),
                    project: new.project,
                    pictures: new.pictures,
                }
            }
            Self::Paint {
                plan,
                repainted,
                recipes,
            } => {
                let mut start = now.clone();
                let project = &mut start.project;
                let areas = project.areas.iter_mut();
                let areas = areas.map(|a| (Owner::Area(a.input.name.clone()), &mut a.steps));
                let effects = project.effects.iter_mut();
                let effects = effects.map(|e| (Owner::Effect(e.effect), &mut e.steps));
                for (of, steps) in areas.chain(effects) {
                    for own in steps {
                        let (of, step) = (of.clone(), own.step);
                        let at = StepAt { of, step };
                        own.done &= !repainted.iter().any(|r| r.is(&at));
                    }
                }
                let new = replan(&KubelkaMunk, paints, &start, plan)?;
                let has = |recipe: &&OwnRecipe| new.project.saved_step(&recipe.at).is_some();
                let edit = ProjectEdit {
                    recipes: recipes.iter().filter(has).cloned().collect(),
                    ..Default::default()
                };
                let mut planned = now.clone();
                planned.project = new.project;
                let edited = edit.apply(&KubelkaMunk, &shelf, &planned)?;
                Ready {
                    did: compare(&start.project, &edited.project, &shelf),
                    project: edited.project,
                    pictures: new.pictures,
                }
            }
        })
    }
}

fn is_race(error: &DataError) -> bool {
    matches!(
        error,
        DataError::Changed { .. } | DataError::Request(Problem::ProjectChanged(_))
    )
}

impl Core {
    pub(super) fn change(&self, asked: &ProjectChange) -> Result<Changed, DataError> {
        let seen = &asked.seen;
        let mut tries = 0;
        loop {
            tries += 1;
            let changed = || Problem::ProjectChanged(seen.project.name.clone());
            let now = self.projects.open(&seen.folder())?;
            let now = now.ok_or_else(|| DataError::Request(changed()))?;
            let mut touches = asked.touches.iter();
            if touches.any(|t| t.read(&seen.project) != t.read(&now.project)) {
                return Err(DataError::Request(changed()));
            }
            let paints = self.shelf.paints()?;
            let ready = asked.change.apply(&paints, &now);
            let ready = ready.map_err(|text| DataError::Request(Problem::Call(text)))?;
            let saved = self
                .projects
                .save_change(&now, ready.project, &ready.pictures);
            match saved {
                Err(error) if is_race(&error) && tries < TRIES => {}
                Err(error) => return Err(error),
                Ok(stored) => {
                    return Ok(Changed {
                        did: ready.did,
                        loaded: Loaded::new(stored, &paints),
                        undone: false,
                    });
                }
            }
        }
    }

    /// Deletes the project only in the state that the user saw.
    pub(super) fn delete(&self, seen: &Stored) -> Result<Deleted, DataError> {
        let changed = || DataError::Request(Problem::ProjectChanged(seen.project.name.clone()));
        let now = self.projects.open(&seen.folder())?.ok_or_else(changed)?;
        self.projects.delete(&now.project.name, &seen.revision)
    }

    pub(super) fn undo(&self, seen: &Stored) -> Result<Changed, DataError> {
        let changed = || DataError::Request(Problem::ProjectChanged(seen.project.name.clone()));
        let now = self.projects.open(&seen.folder())?.ok_or_else(changed)?;
        let undone = self.projects.undo(&now.project.name, &seen.revision)?;
        let paints = self.shelf.paints()?;
        let (before, after) = (&undone.before.project, &undone.after.project);
        Ok(Changed {
            did: compare(before, after, &Shelf::new(&paints)),
            loaded: Loaded::new(undone.after, &paints),
            undone: true,
        })
    }
}
