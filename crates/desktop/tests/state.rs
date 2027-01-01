//! The state without a window.

mod common;

use std::sync::Arc;

use common::*;
use paint_core::{
    catalogue::built_in,
    edit::Did,
    effects::{Effect, HowMuch},
    mixer::KubelkaMunk,
    plan::Step,
    project::Shelf,
    projects::{DataError, Stored},
};
use paint_desktop::{
    memory::MemoryProblem,
    state::{Notice, Place, Ready, State},
    work::{Changed, Loaded},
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

fn done(stored: &Stored, did: Did) -> Box<Changed> {
    Box::new(Changed {
        did: vec![did],
        loaded: load(stored),
        undone: false,
    })
}

#[test]
fn a_change_of_the_app_is_no_news_and_can_be_taken_back() {
    let knight = knight();
    let stored = knight.save();
    let mut state = opened(&stored);
    assert!(state.open.as_ref().unwrap().to_undo().is_none());
    let stored = change(&knight, &stored, |p| {
        p.areas[0].input.name = "cape".into();
        p.areas[0].steps[0].recipe.as_mut().unwrap().ingredients[0].drops += 1;
    });
    let renamed = Did::AreaRenamed {
        former: "cloak".into(),
        name: "cape".into(),
    };
    state.open.as_mut().unwrap().choose(0);
    let number = state.save(&[]).unwrap();
    assert!(state.is_saving());
    state.changed(number, Ok(done(&stored, renamed)));
    state.loaded(&stored.folder(), Ok(Some(load(&stored))));
    assert!(!state.is_saving() && state.notices.is_empty());
    let open = state.open.as_ref().unwrap();
    assert_eq!(open.area().unwrap().name(), "cape");
    assert_eq!(open.to_undo().unwrap().revision, stored.revision);

    let others = change(&knight, &stored, |p| p.note = Some("Mine".into()));
    state.loaded(&stored.folder(), Ok(Some(load(&others))));
    let open = state.open.as_ref().unwrap();
    assert!(open.to_undo().is_none() && open.last().is_none());
}

#[test]
fn a_change_taken_back_offers_nothing_more() {
    let knight = knight();
    let stored = knight.save();
    let mut state = opened(&stored);
    let mut undone = done(&stored, Did::OrderChanged);
    undone.undone = true;
    state.changed(1, Ok(undone));
    let open = state.open.as_ref().unwrap();
    assert!(open.last().is_some() && open.to_undo().is_none());
    state.go(Place::Projects);
    assert!(state.open.unwrap().last().is_none());
}

#[test]
fn a_refused_change_is_told_until_the_next_one() {
    let knight = knight();
    let stored = knight.save();
    let mut state = opened(&stored);
    let error = Arc::new(DataError::Changed { file: "a".into() });
    let number = state.save(&[]).unwrap();
    state.changed(number, Err(error));
    assert!(matches!(state.notices[..], [Notice::ProjectNotSaved(_)]));
    assert!(state.open.as_ref().unwrap().to_undo().is_none());
    state.changed(2, Ok(done(&stored, Did::OrderChanged)));
    assert_eq!(state.notices, []);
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

#[test]
fn an_effect_is_a_draft_until_it_is_done() {
    let knight = knight();
    let stored = knight.save();
    let now = Arc::new(stored.clone());
    let mut state = opened(&stored);
    state.brush(Effect::Mud);
    assert_eq!(state.place, Place::Effect);
    assert_eq!(state.back(), Some(Place::Project));
    let own = state.brushing_mut().unwrap();
    assert!(own.is_empty() && !own.can_undo());
    assert!(matches!(own.ready(&now), Ready::Unchanged));
    own.erases = true;
    own.stroke(&[[0.5, 0.5]], 0.1);
    assert!(own.strokes().is_empty(), "nothing to erase");
    own.erases = false;
    own.stroke(&[[0.2, 0.2], [0.4, 0.4]], 0.1);
    own.stroke(&[[0.6, 0.6]], 0.1);
    own.undo();
    assert_eq!(own.strokes().len(), 1);
    own.how_much = HowMuch::Lot;
    assert!(matches!(own.ready(&now), Ready::Save(_)));

    state.leave_brushing();
    state.brush(Effect::Mud);
    let own = state.brushing_mut().unwrap();
    assert_eq!((own.strokes().len(), own.how_much), (1, HowMuch::Lot));
    own.undo();
    assert!(own.is_empty());
}
