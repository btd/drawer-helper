//! What today's shelf would change in the open project.

use std::sync::Arc;

use paint_core::{
    edit::Did,
    project::View,
    projects::Stored,
    replan::{ChangeKind, Replan, StepChange},
};

use super::Open;
use crate::work::{Change, ProjectChange, Touched};

#[derive(Debug)]
pub(super) struct Offers {
    /// The state they were worked out for.
    view: Arc<View>,
    steps: Vec<StepChange>,
}

impl Offers {
    fn new(view: Arc<View>, changes: Vec<StepChange>) -> Self {
        let mut steps = changes;
        steps.retain(|c| c.kind != ChangeKind::Kept);
        // One new offer brings back the declined ones, because updating changes them too.
        if steps.iter().all(|c| c.declined) {
            steps.clear();
        }
        Self { view, steps }
    }
}

/// Whether the recipes are the same after it, so that offers stay in view until they are compared
/// again.
pub(super) fn keeps_recipes(did: &[Did]) -> bool {
    let keeps = |d: &Did| {
        matches!(
            d,
            Did::Marked { .. } | Did::Note { .. } | Did::Renamed(_) | Did::Finished(_)
        )
    };
    did.iter().all(keeps)
}

impl Open {
    /// Steps that are not done, and that today's shelf would change.
    pub fn offers(&self) -> Vec<&StepChange> {
        let is_open = |change: &&StepChange| {
            let mut areas = self.areas().iter();
            let area = areas.find(|a| a.name() == change.at.area);
            let step = area.and_then(|a| a.steps.iter().find(|s| s.step == change.at.step));
            step.map_or(change.kind == ChangeKind::Added, |s| !s.done)
        };
        let steps = self.offers.iter().flat_map(|o| &o.steps);
        steps.filter(is_open).collect()
    }

    /// Whether the offers belong to the project and the shelf as they are now.
    pub fn is_compared(&self) -> bool {
        let own = self.offers.as_ref().zip(self.loaded.as_ref());
        own.is_some_and(|(offers, loaded)| Arc::ptr_eq(&offers.view, &loaded.view))
    }

    /// A result for an older state is dropped.
    pub fn compared(&mut self, view: Arc<View>, changes: Vec<StepChange>) {
        let now = self.loaded.as_ref().map(|l| &l.view);
        if now.is_some_and(|now| Arc::ptr_eq(now, &view)) {
            self.offers = Some(Offers::new(view, changes));
        }
    }
}

/// Changes these steps to what the shelf offers, or remembers that they stay as they are.
pub fn offer_change(seen: &Arc<Stored>, offers: &[&StepChange], keep: bool) -> ProjectChange {
    let touches = offers.iter().map(|c| Touched::Step(c.at.clone()));
    let change = Replan {
        use_shelf: true,
        keep,
        ..Default::default()
    };
    ProjectChange {
        seen: seen.clone(),
        touches: touches.collect(),
        change: Change::Plan(Box::new(change)),
    }
}
