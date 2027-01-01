//! What to do without a paint, over several projects.

use std::sync::Arc;

use paint_core::{
    catalogue::ResolvedPaint,
    edit::compare,
    mixer::KubelkaMunk,
    project::Shelf,
    projects::{DataError, Needing, Seen, Undone},
    replacements::{Replacement, With, replace, replace_in},
};

use super::{Changed, Core, ListFor, Loaded, PaintId, Told};

#[derive(Debug)]
pub struct Ways {
    pub found: Replacement,
    /// The open steps that need the paint.
    pub needing: Needing,
}

#[derive(Debug, Default)]
pub struct Replaced {
    /// The changed projects as they are now.
    pub projects: Vec<Seen>,
    /// Why others were not changed.
    pub left_out: Vec<Arc<DataError>>,
    /// The open project, if it is one of them.
    pub open: Option<Box<Changed>>,
}

impl Core {
    pub(super) fn find_ways(&self) {
        let Some((paint, of)) = &self.without else {
            return;
        };
        if let Some(ways) = self.ways(paint, of).transpose() {
            let ways = ways.map(Box::new).map_err(Arc::new);
            self.answers
                .send(Told::Ways(paint.clone(), of.clone(), ways));
        }
    }

    /// `None` if the paint or the project is gone, because that is told in its place.
    fn ways(&self, paint: &PaintId, of: &ListFor) -> Result<Option<Ways>, DataError> {
        let paints = self.shelf.paints()?;
        let (Some(paint), Some(names)) = (paint.find(&paints), self.names(of)?) else {
            return Ok(None);
        };
        let needing = self.projects.needing(&names, paint)?;
        let wanted: Vec<_> = needing.steps.iter().map(|s| s.wanted).collect();
        let found = replace(&KubelkaMunk, &paints, paint, &wanted);
        Ok(Some(Ways { found, needing }))
    }

    pub(super) fn replace(
        &self,
        paint: &ResolvedPaint,
        with: &With,
        projects: &[Seen],
    ) -> Result<Replaced, DataError> {
        let paints = self.shelf.paints()?;
        let before = self
            .project
            .as_ref()
            .map(|folder| self.projects.open(folder));
        let before = before.transpose()?.flatten();
        let changed = replace_in(
            &self.projects,
            &KubelkaMunk,
            &paints,
            (paint, with),
            projects,
        );
        let left_out = changed.left_out.into_iter();
        let mut replaced = Replaced {
            left_out: left_out.map(|(_, error)| Arc::new(error)).collect(),
            projects: changed.projects,
            open: None,
        };
        let mut names = replaced.projects.iter().map(|p| &p.name);
        if let Some(before) = before
            && names.any(|name| *name == before.project.name)
            && let Some(after) = self.projects.open(&before.folder())?
        {
            let both = Undone { before, after };
            replaced.open = Some(changed_to(both, &paints, false));
        }
        Ok(replaced)
    }

    pub(super) fn take_back(&self, projects: &[Seen]) -> Result<Replaced, DataError> {
        let paints = self.shelf.paints()?;
        let mut replaced = Replaced::default();
        for seen in projects {
            match self.projects.undo(&seen.name, &seen.revision) {
                Ok(both) => {
                    replaced.projects.push(both.after.seen());
                    if self.project == Some(both.after.folder()) {
                        replaced.open = Some(changed_to(both, &paints, true));
                    }
                }
                Err(error) => replaced.left_out.push(Arc::new(error)),
            }
        }
        Ok(replaced)
    }

    /// Told before what is read again, so that the app knows that it is its own change.
    pub(super) fn replaced(&self, number: u64, outcome: Result<Replaced, DataError>) {
        let outcome = outcome.map(Box::new).map_err(Arc::new);
        self.answers.send(Told::Replaced(number, outcome));
        self.again();
    }
}

fn changed_to(
    Undone { before, after }: Undone,
    paints: &[ResolvedPaint],
    undone: bool,
) -> Box<Changed> {
    Box::new(Changed {
        did: compare(&before.project, &after.project, &Shelf::new(paints)),
        loaded: Loaded::new(after, paints),
        undone,
    })
}
