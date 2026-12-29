//! The thread that compares a project with today's shelf.

use std::sync::{Arc, mpsc::Receiver};

use paint_core::{
    catalogue::ResolvedPaint,
    mixer::KubelkaMunk,
    replan::{Replan, replan},
};

use super::{Answers, Loaded, Told};

pub(super) struct Compare {
    pub loaded: Loaded,
    pub paints: Vec<ResolvedPaint>,
}

/// Only the newest state is compared, because results for older ones are not shown.
pub(super) fn run(to_do: &Receiver<Compare>, answers: &Answers) {
    while let Ok(mut compare) = to_do.recv() {
        while let Ok(newer) = to_do.try_recv() {
            compare = newer;
        }
        let Compare { loaded, paints } = compare;
        let today = Replan {
            use_shelf: true,
            ..Default::default()
        };
        let compared = replan(&KubelkaMunk, &paints, &loaded.stored, &today);
        // What cannot be planned again, for example without its picture, stays as it is.
        let changes = compared.map(|new| new.changes).unwrap_or_default();
        answers.send(Told::Compared(Arc::clone(&loaded.view), changes));
    }
}
