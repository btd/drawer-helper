//! What is shown: places, choices and messages. Knows no window and no files.

use std::sync::Arc;

use paint_core::{
    plan::{PlanStep, Step},
    project::{ProjectArea, ProjectPicture},
    projects::{DataError, Listing},
};

use crate::{
    memory::MemoryProblem,
    work::{Loaded, Outcome},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Place {
    #[default]
    Projects,
    Project,
}

/// A message that stays until it is closed, or until it no longer applies.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Notice {
    RecipeChanged { area: String, steps: Vec<Step> },
    AreaGone(String),
    ProjectGone(String),
    LastProjectGone,
    MemoryDamaged(MemoryProblem),
    MemoryNotSaved(MemoryProblem),
}

#[derive(Debug, Default)]
pub struct Open {
    /// Name of its folder.
    pub folder: String,
    pub loaded: Option<Loaded>,
    /// Why it cannot be shown at the moment.
    pub error: Option<Arc<DataError>>,
    area: Option<String>,
    /// The picture the user picked instead of that of the area.
    picked: Option<String>,
    /// Opened by the app at the start, not by the user.
    from_last_time: bool,
}

#[derive(Debug, Default)]
pub struct State {
    pub place: Place,
    pub list: Option<Outcome<Listing>>,
    pub open: Option<Open>,
    pub notices: Vec<Notice>,
}

impl Open {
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
    }

    /// The area at a place of the shown picture, as fractions of its sides. The smallest one wins.
    pub fn area_at(&self, x: f64, y: f64) -> Option<usize> {
        let shown = self.picture()?.label.as_str();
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
        if self.open.as_ref().is_none_or(|o| o.folder != folder) {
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
            self.leave_messages();
        }
    }

    /// Where "back" leads.
    pub fn back(&self) -> Option<Place> {
        match self.place {
            Place::Projects => None,
            Place::Project => Some(Place::Projects),
        }
    }

    /// Messages about a place do not follow the user to another one. Errors do.
    fn leave_messages(&mut self) {
        self.notices
            .retain(|n| matches!(n, Notice::MemoryDamaged(_) | Notice::MemoryNotSaved(_)));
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

    pub fn loaded(&mut self, folder: &str, project: Outcome<Option<Loaded>>) {
        let Some(open) = self.open.as_mut().filter(|o| o.folder == folder) else {
            return;
        };
        let new = match project {
            Ok(Some(new)) => new,
            Ok(None) => {
                let name = open.loaded.as_ref().map(|l| l.view.name.clone());
                let last_time = open.from_last_time;
                self.open = None;
                let was_shown = self.place == Place::Project;
                if was_shown {
                    self.place = Place::Projects;
                }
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
        let before = open.loaded.replace(new);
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
    }
}
