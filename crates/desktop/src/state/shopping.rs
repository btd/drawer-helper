//! What to buy, for all unfinished projects or for one.

use paint_core::{
    catalogue::ResolvedPaint,
    project::Owner,
    projects::{ProjectShopping, ProjectWant},
};

use super::{Place, State};
use crate::work::{ListFor, Outcome};

#[derive(Debug)]
pub struct Shopping {
    pub of: ListFor,
    /// Folder of the project from which the list was opened.
    pub project: Option<String>,
    from: Place,
    pub list: Option<Outcome<ProjectShopping>>,
    pub is_copied: bool,
}

impl Shopping {
    pub fn is_empty(&self) -> bool {
        let list = self.list.as_ref().and_then(|l| l.as_ref().ok());
        list.is_none_or(|l| l.needed.is_empty() && l.optional.is_empty())
    }
}

/// Projects that need the paint, each with its areas and effects.
pub fn needed_for(want: &ProjectWant) -> Vec<(&str, Vec<Owner>)> {
    let mut projects: Vec<(&str, Vec<Owner>)> = Vec::new();
    for (project, at) in &want.needed_for {
        let index = projects.iter().position(|(name, _)| name == project);
        let index = index.unwrap_or_else(|| {
            projects.push((project, Vec::new()));
            projects.len() - 1
        });
        let areas = &mut projects[index].1;
        if !areas.contains(&at.of) {
            areas.push(at.of.clone());
        }
    }
    projects
}

/// One paint in each line, the needed ones first. The heading is that of the optional ones.
pub fn list_as_text(list: &ProjectShopping, heading: &str) -> String {
    let line = |paint: &ResolvedPaint| match paint.range.as_deref().unwrap_or_default() {
        "" => paint.label(),
        range => format!("{} ({range})", paint.label()),
    };
    let lines = |wants: &[ProjectWant]| {
        let lines: Vec<_> = wants.iter().map(|w| line(&w.paint)).collect();
        lines.join("\n")
    };
    let mut parts = Vec::new();
    if !list.needed.is_empty() {
        parts.push(lines(&list.needed));
    }
    if !list.optional.is_empty() {
        parts.push(format!("{heading}\n{}", lines(&list.optional)));
    }
    parts.join("\n\n")
}

impl State {
    /// From a project, the list starts with only what that project needs.
    pub fn open_shopping(&mut self) {
        let is_in_project = matches!(
            self.place,
            Place::Project | Place::Settings | Place::Outline | Place::Effect | Place::Step
        );
        let open = self.open.as_ref().filter(|_| is_in_project);
        let from = open.map_or(Place::Projects, |_| Place::Project);
        let project = open.map(|o| o.folder.clone());
        self.go(Place::Shopping);
        self.shopping = Some(Shopping {
            of: project.clone().map_or(ListFor::All, ListFor::Project),
            project,
            from,
            list: None,
            is_copied: false,
        });
    }

    pub(super) fn before_shopping(&self) -> Place {
        self.shopping.as_ref().map_or(Place::Projects, |s| s.from)
    }

    pub fn list_for(&mut self, of: ListFor) {
        if let Some(shopping) = self.shopping.as_mut().filter(|s| s.of != of) {
            shopping.of = of;
            shopping.list = None;
            shopping.is_copied = false;
            self.replacing = None;
        }
    }

    /// A list that is no longer asked for is dropped.
    pub fn shopping_read(&mut self, of: &ListFor, list: Outcome<ProjectShopping>) {
        if let Some(shopping) = self.shopping.as_mut().filter(|s| s.of == *of) {
            shopping.list = Some(list);
            shopping.is_copied = false;
        }
    }

    /// The list of a project that is gone becomes that of all projects.
    pub(super) fn leave_lost_list(&mut self, folder: &str) {
        let lost = |s: &&mut Shopping| s.project.as_deref() == Some(folder);
        if let Some(shopping) = self.shopping.as_mut().filter(lost) {
            shopping.project = None;
            shopping.from = Place::Projects;
            self.list_for(ListFor::All);
        }
    }
}
