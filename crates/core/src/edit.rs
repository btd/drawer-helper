//! What the user does with a project besides changing its plan, and what a change did, as values.

use schemars::JsonSchema;
use serde::Deserialize;

use crate::{
    catalogue::ResolvedPaint,
    effects::Effect,
    mixer::PigmentMixer,
    plan::{DrawnInput, PictureInput, PictureKind, Pictures, PlanStep, SamePicture, same_name},
    project::{
        Marked, OwnRecipe, Owner, Project, ProjectArea, ProjectEffect, ProjectStep, Shelf, StepAt,
        StepRef, ToBuy,
    },
    projects::Stored,
    replacements::With,
};

/// Everything in it is applied together or not at all.
#[derive(Clone, Debug, Default)]
pub struct ProjectEdit {
    pub done: Vec<StepRef>,
    pub not_done: Vec<StepRef>,
    pub recipes: Vec<OwnRecipe>,
    /// Paints to buy that steps are to wait for.
    pub buy: Vec<ToBuy>,
    /// Does without a paint in all open steps that need it.
    pub replace: Option<(ResolvedPaint, With)>,
    pub notes: Vec<NoteInput>,
    /// The new name.
    pub rename: Option<String>,
    pub finished: Option<bool>,
    pub add_pictures: Vec<PictureInput>,
    pub add_drawn: Vec<DrawnInput>,
    pub change_pictures: Vec<PictureChange>,
    /// Labels.
    pub remove_pictures: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NoteInput {
    /// Without it, the note is for the whole project.
    #[serde(default)]
    pub area: Option<String>,
    /// Replaces the note. Empty text removes it.
    pub text: String,
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PictureChange {
    pub label: String,
    #[serde(default)]
    pub new_label: Option<String>,
    #[serde(default)]
    pub kind: Option<PictureKind>,
}

/// One thing that a change did.
#[derive(Clone, Debug)]
pub enum Did {
    PictureRemoved(String),
    PictureChanged {
        former: String,
        label: String,
        kind: PictureKind,
    },
    PictureAdded {
        label: String,
        kind: PictureKind,
    },
    SamePicture(SamePicture),
    /// The step has another recipe, or waits for another paint.
    Recipe {
        at: StepAt,
        step: Box<PlanStep>,
    },
    /// The recipe is kept, or may change with the shelf again.
    Kept {
        at: StepAt,
        kept: bool,
    },
    Marked {
        steps: Vec<Marked>,
        done: bool,
    },
    Note {
        /// Without it, the note is for the whole project.
        area: Option<String>,
        removed: bool,
    },
    Renamed(String),
    Finished(bool),
    AreaAdded(String),
    AreaRemoved(String),
    /// Its outline, colours or steps.
    AreaChanged(String),
    AreaRenamed {
        former: String,
        name: String,
    },
    OrderChanged,
    EffectAdded(Effect),
    EffectRemoved(Effect),
    /// Where or how much of it there is, or its steps.
    EffectChanged(Effect),
}

/// A changed project that is not saved yet.
#[derive(Clone, Debug)]
pub struct Edited {
    pub project: Project,
    /// All pictures of the project. Only new ones are opened.
    pub pictures: Pictures,
    /// In the order of the changes. Empty if there was nothing to change.
    pub did: Vec<Did>,
}

impl ProjectEdit {
    pub fn apply<M: PigmentMixer>(
        &self,
        mixer: &M,
        shelf: &Shelf<'_>,
        stored: &Stored,
    ) -> Result<Edited, String> {
        let mut changed = stored.clone();
        let project = &mut changed.project;
        let mut did = Vec::new();
        for label in &self.remove_pictures {
            let gone = project.remove_picture(label)?;
            did.push(Did::PictureRemoved(label.trim().to_owned()));
            did.extend(gone.into_iter().map(Did::EffectRemoved));
        }
        for change in &self.change_pictures {
            project.relabel_picture(&change.label, change.new_label.as_deref(), change.kind)?;
            let label = change.new_label.as_ref().unwrap_or(&change.label);
            did.push(Did::PictureChanged {
                former: change.label.trim().to_owned(),
                label: label.trim().to_owned(),
                kind: project.find_picture(label)?.kind,
            });
        }
        let mut pictures = changed.pictures(|_| false);
        pictures.add_all(&self.add_pictures)?;
        for own in &self.add_drawn {
            pictures.add_drawn(&own.label, own.kind, own.drawn.clone())?;
        }
        let mut project = changed.project;
        let before = project.pictures.len();
        project.add_pictures(&pictures);
        did.extend(
            project.pictures[before..]
                .iter()
                .map(|p| Did::PictureAdded {
                    label: p.label.clone(),
                    kind: p.kind,
                }),
        );
        did.extend(pictures.same.iter().cloned().map(Did::SamePicture));
        for recipe in &self.recipes {
            let at = project.choose_recipe(mixer, shelf, recipe)?;
            let step = Box::new(project.step_on(&at, shelf)?);
            did.push(Did::Recipe { at, step });
        }
        for wanted in &self.buy {
            let at = project.wait_for(shelf, wanted)?;
            let step = Box::new(project.step_on(&at, shelf)?);
            did.push(Did::Recipe { at, step });
        }
        if let Some((paint, with)) = &self.replace {
            for at in project.replace_paint(mixer, shelf, paint, with)? {
                let step = Box::new(project.step_on(&at, shelf)?);
                did.push(Did::Recipe { at, step });
            }
        }
        for (steps, done) in [(&self.done, true), (&self.not_done, false)] {
            for step in steps {
                let steps = project.mark(step, done, shelf)?;
                did.push(Did::Marked { steps, done });
            }
        }
        for note in &self.notes {
            project.set_note(note.area.as_deref(), &note.text)?;
            did.push(Did::Note {
                area: note.area.as_deref().map(|a| a.trim().to_owned()),
                removed: note.text.trim().is_empty(),
            });
        }
        if let Some(name) = &self.rename {
            name.trim().clone_into(&mut project.name);
            did.push(Did::Renamed(project.name.clone()));
        }
        if let Some(finished) = self.finished {
            project.finished = finished;
            did.push(Did::Finished(finished));
        }
        Ok(Edited {
            project,
            pictures,
            did,
        })
    }
}

/// What is different in `after`.
pub fn compare(before: &Project, after: &Project, shelf: &Shelf<'_>) -> Vec<Did> {
    let mut did = Vec::new();
    if before.name != after.name {
        did.push(Did::Renamed(after.name.clone()));
    }
    if before.finished != after.finished {
        did.push(Did::Finished(after.finished));
    }
    if before.note != after.note {
        did.push(Did::Note {
            area: None,
            removed: after.note.is_none(),
        });
    }
    for old in &before.pictures {
        match after.pictures.iter().find(|p| p.id == old.id) {
            None => did.push(Did::PictureRemoved(old.label.clone())),
            Some(new) if (&new.label, new.kind) != (&old.label, old.kind) => {
                did.push(Did::PictureChanged {
                    former: old.label.clone(),
                    label: new.label.clone(),
                    kind: new.kind,
                });
            }
            Some(_) => {}
        }
    }
    let known = |id: &str| before.pictures.iter().any(|p| p.id == id);
    let added = after.pictures.iter().filter(|p| !known(&p.id));
    did.extend(added.map(|p| Did::PictureAdded {
        label: p.label.clone(),
        kind: p.kind,
    }));
    compare_areas(before, after, shelf, &mut did);
    compare_effects(before, after, shelf, &mut did);
    did
}

fn compare_areas(before: &Project, after: &Project, shelf: &Shelf<'_>, did: &mut Vec<Did>) {
    let find = |project: &Project, name: &str| {
        let mut areas = project.areas.iter();
        areas.position(|a| same_name(a.name(), name))
    };
    let mut lost: Vec<&ProjectArea> = before.areas.iter().collect();
    lost.retain(|a| find(after, a.name()).is_none());
    let mut order = Vec::new();
    let as_many = before.areas.len() == after.areas.len();
    for (index, area) in after.areas.iter().enumerate() {
        // A renamed area keeps its place, also if its steps were changed at the same time.
        let is_there = |l: &&ProjectArea| as_many && find(before, l.name()) == Some(index);
        let renamed = || {
            let same = lost.iter().position(|l| l.steps == area.steps);
            same.or_else(|| lost.iter().position(is_there))
        };
        let old = match find(before, area.name()) {
            Some(index) => &before.areas[index],
            None => match renamed() {
                Some(index) => {
                    let old = lost.remove(index);
                    did.push(Did::AreaRenamed {
                        former: old.name().to_owned(),
                        name: area.name().to_owned(),
                    });
                    old
                }
                None => {
                    did.push(Did::AreaAdded(area.name().to_owned()));
                    continue;
                }
            },
        };
        order.extend(find(before, old.name()));
        compare_area(old, area, shelf, did);
    }
    did.extend(lost.iter().map(|a| Did::AreaRemoved(a.name().to_owned())));
    if !order.is_sorted() {
        did.push(Did::OrderChanged);
    }
}

fn compare_area(old: &ProjectArea, new: &ProjectArea, shelf: &Shelf<'_>, did: &mut Vec<Did>) {
    let mut former = old.input.clone();
    former.name.clone_from(&new.input.name);
    former.picture.clone_from(&new.input.picture);
    let steps = |area: &ProjectArea| area.steps.iter().map(|s| s.step).collect::<Vec<_>>();
    if former != new.input || steps(old) != steps(new) || old.leave_out != new.leave_out {
        did.push(Did::AreaChanged(new.name().to_owned()));
    }
    if old.note != new.note {
        did.push(Did::Note {
            area: Some(new.name().to_owned()),
            removed: new.note.is_none(),
        });
    }
    let of = Owner::Area(new.name().to_owned());
    compare_steps(&of, (&old.steps, &new.steps), shelf, did);
}

fn compare_effects(before: &Project, after: &Project, shelf: &Shelf<'_>, did: &mut Vec<Did>) {
    // By picture, because its label may be a different one.
    let places = |project: &Project, own: &ProjectEffect| {
        let id = |label: &str| project.find_picture(label).map(|p| p.id.clone()).ok();
        let all = own.places.iter();
        all.map(|b| (id(&b.picture), b.strokes.clone()))
            .collect::<Vec<_>>()
    };
    let steps = |own: &ProjectEffect| own.steps.iter().map(|s| s.step).collect::<Vec<_>>();
    for effect in Effect::ALL {
        let of = |project: &Project| project.effect(effect).ok();
        match (of(before), of(after)) {
            (None, None) => {}
            (None, Some(_)) => did.push(Did::EffectAdded(effect)),
            (Some(_), None) => did.push(Did::EffectRemoved(effect)),
            (Some(old), Some(new)) => {
                let (old, new) = (&before.effects[old], &after.effects[new]);
                let moved = places(before, old) != places(after, new);
                if moved || old.how_much != new.how_much || steps(old) != steps(new) {
                    did.push(Did::EffectChanged(effect));
                }
                let of = Owner::Effect(effect);
                compare_steps(&of, (&old.steps, &new.steps), shelf, did);
            }
        }
    }
}

fn compare_steps(
    of: &Owner,
    (before, after): (&[ProjectStep], &[ProjectStep]),
    shelf: &Shelf<'_>,
    did: &mut Vec<Did>,
) {
    let mut marked = [Vec::new(), Vec::new()];
    for step in after {
        let Some(old) = before.iter().find(|s| s.step == step.step) else {
            continue;
        };
        let at = StepAt {
            of: of.clone(),
            step: step.step,
        };
        let taken = old.suggested_by_user || step.suggested_by_user;
        let waiting = |s: &ProjectStep| (s.suggested.clone(), s.suggested_mix.clone());
        let waits = taken && waiting(old) != waiting(step);
        if old.recipe != step.recipe || old.paint != step.paint || waits {
            did.push(Did::Recipe {
                at: at.clone(),
                step: Box::new(step.on(&of.to_string(), shelf)),
            });
        } else if old.declined != step.declined {
            did.push(Did::Kept {
                at: at.clone(),
                kept: step.declined.is_some(),
            });
        }
        if old.done != step.done {
            marked[usize::from(step.done)].push(Marked {
                at,
                not_owned: Vec::new(),
            });
        }
    }
    for (steps, done) in marked.into_iter().zip([false, true]) {
        if !steps.is_empty() {
            did.push(Did::Marked { steps, done });
        }
    }
}
