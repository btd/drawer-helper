//! The state without a window.

mod common;

use std::sync::Arc;

use common::*;
use paint_core::{
    catalogue::built_in,
    mixer::KubelkaMunk,
    plan::Step,
    project::Shelf,
    projects::{DataError, Stored},
};
use paint_desktop::{
    memory::MemoryProblem,
    state::{Notice, Place, State},
    work::Loaded,
};

fn load(stored: &Stored) -> Loaded {
    let paints = core::paints_with(&core::SHELF);
    assert!(!built_in().is_empty());
    let view = stored.project.view(&KubelkaMunk, &Shelf::new(&paints), &[]);
    Loaded {
        stored: Arc::new(stored.clone()),
        view: Arc::new(view),
    }
}

fn opened(stored: &Stored) -> State {
    let mut state = State::default();
    state.open_project(&stored.folder());
    state.loaded(&stored.folder(), Ok(Some(load(stored))));
    state
}

#[test]
fn starts_where_the_user_left() {
    assert_eq!(State::new(None).place, Place::Projects);
    let state = State::new(Some("knight".into()));
    assert_eq!(state.place, Place::Project);
    assert_eq!(state.back(), Some(Place::Projects));
}

#[test]
fn the_area_decides_about_the_picture_until_one_is_picked() {
    let knight = knight();
    let mut state = opened(&knight.save());
    let open = state.open.as_mut().unwrap();
    let shown = |open: &paint_desktop::state::Open| open.picture().unwrap().label.clone();
    assert_eq!((open.chosen(), shown(open).as_str()), (0, "front"));
    open.pick_picture("back");
    assert_eq!((open.chosen(), shown(open).as_str()), (0, "back"));
    assert!(!open.is_outlined());
    open.choose(1);
    assert_eq!(shown(open), "front");
    assert!(open.is_outlined());
    open.choose(99);
    assert_eq!(open.chosen(), 1);
}

#[test]
fn a_changed_recipe_is_told_for_the_shown_area_only() {
    let knight = knight();
    let stored = knight.save();
    let mut state = opened(&stored);
    let stored = change(&knight, &stored, |p| {
        p.areas[1].steps[0].recipe.as_mut().unwrap().ingredients[0].drops += 1;
    });
    state.loaded(&stored.folder(), Ok(Some(load(&stored))));
    assert_eq!(state.notices, []);
    state.open.as_mut().unwrap().choose(1);
    let stored = change(&knight, &stored, |p| {
        p.areas[1].steps[0].recipe.as_mut().unwrap().ingredients[0].drops += 1;
    });
    state.loaded(&stored.folder(), Ok(Some(load(&stored))));
    let expected = Notice::RecipeChanged {
        area: "armour".into(),
        steps: vec![Step::Shadow],
    };
    assert_eq!(state.notices, [expected]);
}

#[test]
fn a_removed_area_leads_to_the_first_one() {
    let knight = knight();
    let stored = knight.save();
    let mut state = opened(&stored);
    state.open.as_mut().unwrap().choose(3);
    let stored = change(&knight, &stored, |p| {
        p.areas.pop();
    });
    state.loaded(&stored.folder(), Ok(Some(load(&stored))));
    assert_eq!(state.notices, [Notice::AreaGone("pack".into())]);
    assert_eq!(state.open.unwrap().chosen(), 0);
}

#[test]
fn an_answer_for_another_project_is_ignored() {
    let knight = knight();
    let mut state = opened(&knight.save());
    state.loaded("other", Ok(None));
    assert!(state.open.is_some() && state.notices.is_empty());
}

#[test]
fn errors_stay_until_they_are_solved_or_closed() {
    let knight = knight();
    let stored = knight.save();
    let mut state = opened(&stored);
    let error = Arc::new(DataError::Changed { file: "a".into() });
    state.loaded(&stored.folder(), Err(error));
    assert!(state.open.as_ref().unwrap().error.is_some());
    state.loaded(&stored.folder(), Ok(Some(load(&stored))));
    assert!(state.open.as_ref().unwrap().error.is_none());

    let problem = MemoryProblem {
        file: "desktop.json".into(),
        detail: "why".into(),
    };
    state.notify(Notice::AreaGone("cape".into()));
    state.notify(Notice::MemoryNotSaved(problem.clone()));
    state.go(Place::Projects);
    assert_eq!(state.notices, [Notice::MemoryNotSaved(problem)]);
    state.close_notice(0);
    assert_eq!(state.notices, []);
}

#[test]
fn a_deleted_project_that_is_not_shown_moves_nobody() {
    let knight = knight();
    let stored = knight.save();
    let mut state = opened(&stored);
    state.go(Place::Projects);
    state.loaded(&stored.folder(), Ok(None));
    assert_eq!(state.place, Place::Projects);
    assert_eq!(state.notices, [Notice::ProjectGone("Knight".into())]);
}
