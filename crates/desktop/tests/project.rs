mod common;

use std::sync::Arc;

use common::{
    core::knight::{CLOAK, on},
    *,
};
use gpui_kit::TestAppContext;
use paint_core::{
    advice::Advice,
    colour::Colour,
    mixer::KubelkaMunk,
    plan::Step,
    project::{Project, ProjectArea, ProjectStep, StepAt},
    replan::replan,
};
use paint_desktop::{state::colour_change, work::Change};
use serde_json::{Value, json};

fn colour(name: &str, base: &str) -> Value {
    json!({ "name": name, "colours": { "base": base }, "steps": ["base"] })
}

fn only(project: &Project) -> &ProjectStep {
    &project.areas[0].steps[0]
}

/// What the file says to paint an area with, in its order.
fn recipes(area: &ProjectArea) -> Vec<String> {
    let mut texts = Vec::new();
    for step in &area.steps {
        if step.advice == Advice::Buy {
            texts.push(step.suggested.as_ref().unwrap().name.clone());
            continue;
        }
        for ingredient in &step.recipe.as_ref().unwrap().ingredients {
            texts.push(ingredient.drops.to_string());
            texts.push(ingredient.paint.name.clone());
            texts.push(ingredient.paint.code.clone());
        }
    }
    texts
}

#[gpui_kit::test]
fn shows_the_recipes_of_one_area_from_dark_to_light(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = knight.save();
    let screen = open(cx, &knight, &stored);
    let labels = screen.labels(cx);
    let at = |text: &str| labels.iter().position(|l| l == text).expect(text);
    assert!(at("Shadow") < at("Base") && at("Base") < at("Highlight · layers"));
    for area in ["cloak", "armour", "belt", "pack"] {
        at(area);
    }
    for (index, area) in stored.project.areas.iter().enumerate() {
        screen.click(cx, &format!("area-{index}"));
        assert!(screen.is_current(cx, &format!("area-{index}")));
        let labels = screen.labels(cx);
        let mut left = labels.iter();
        for text in recipes(area) {
            assert!(
                left.any(|l| *l == text),
                "{text} is not there in {labels:?}"
            );
        }
    }
    assert!(!screen.is_current(cx, "area-0"));
    screen.sees(cx, &["Vallejo Game Color, matte"]);
}

#[gpui_kit::test]
fn a_single_step_has_no_name(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = save_areas(&knight, "One", json!([colour("cloak", "#2F6F73")]));
    let screen = open(cx, &knight, &stored);
    screen.sees_not(cx, &["Base", "Shadow", "Highlight · layers", "Optional"]);
    screen.sees(cx, &["Cover the whole area."]);
}

#[gpui_kit::test]
fn each_highlight_is_a_step_that_says_how(cx: &mut TestAppContext) {
    let knight = knight();
    let area = json!({ "name": "cloak", "colours": { "base": "#2F6F73" }, "steps": Step::ALL });
    let white =
        json!({ "name": "teeth", "colours": { "base": "#FFFFFF" }, "steps": ["base", "edges"] });
    let stored = save_areas(&knight, "All", json!([area, white]));
    let screen = open(cx, &knight, &stored);
    let labels = screen.labels(cx);
    let at = |text: &str| labels.iter().position(|l| l == text).expect(text);
    let places = [
        "Shadow",
        "Cover the whole area.",
        "Base",
        "Over the shadow. Leave the hollows dark.",
        "Highlight · layers",
        "Thin coats where light falls, each on a smaller place.",
        "Highlight · dry brush",
        "Wipe the brush almost dry, then brush lightly over raised parts.",
        "Highlight · edges",
        "Draw a thin line along the edges.",
    ];
    assert!(places.map(at).is_sorted(), "{labels:#?}");
    screen.sees_not(cx, &["Would not show"]);
    screen.click(cx, "area-1");
    screen.sees(cx, &["Would not show on this colour: Highlight · edges."]);
}

#[test]
fn the_colour_of_one_highlight_changes_alone() {
    let knight = knight();
    let sword = json!({ "name": "sword", "paint": { "code": "72.052" }, "steps": ["shadow", "base", "highlight", "edges"], "colours": { "shadow": "#303030", "highlight": "#c0c0c0", "edges": "#e8e8e8" } });
    let stored = save_areas(&knight, "Sword", json!([sword]));
    let at = StepAt::area("sword", Step::Highlight);
    let change = colour_change(&Arc::new(stored.clone()), &at, json!("#d0d0d0")).unwrap();
    let Change::Paint { plan, .. } = change.change else {
        panic!("not a plan")
    };
    let new = replan(&KubelkaMunk, &knight.paints, &stored, &plan).unwrap();
    let steps = |p: &Project| p.areas[0].steps.clone();
    for (old, new) in steps(&stored.project).iter().zip(steps(&new.project)) {
        assert_eq!(*old == new, old.step != Step::Highlight, "{:?}", old.step);
    }
}

#[gpui_kit::test]
fn marks_optional_steps_only(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = mark(&knight, &knight.save(), "cloak");
    change(&knight, &stored, |p| p.areas[1].steps[0].optional = true);
    let screen = open(cx, &knight, &stored);
    assert!(!screen.mentions(cx, "Done"), "the mini shows it");
    screen.click(cx, "area-1");
    screen.sees(cx, &["Optional"]);
}

#[gpui_kit::test]
fn labels_paints_that_are_not_owned(cx: &mut TestAppContext) {
    let knight = knight();
    let silver = json!({ "name": "sword", "paint": { "code": "72.052" } });
    let stored = save_areas(&knight, "Sword", json!([silver]));
    let screen = open(cx, &knight, &stored);
    screen.sees(cx, &["Not owned", "Use it as it is, without mixing."]);
    screen.sees_not(cx, &["Wanted"]);
    // Bought now: it is used without asking.
    own(&knight, &["72.052"]);
    screen.wait_until(cx, "the purchase", |s, cx| !s.shows(cx, "Not owned"));
    let labels = screen.labels(cx);
    let told = |l: &String| l.starts_with("You own") && l.ends_with("so it is used.");
    assert!(labels.iter().any(told), "{labels:#?}");
}

#[gpui_kit::test]
fn shows_the_wanted_colour_only_if_it_cannot_be_reached(cx: &mut TestAppContext) {
    let knight = knight();
    let plain = save_areas(&knight, "Plain", json!([colour("cloak", "#2F6F73")]));
    let screen = open(cx, &knight, &plain);
    screen.sees_not(cx, &["Colour #2F6F73", "Less vivid", "Nothing you own"]);

    let duller = save_areas(&knight, "Duller", json!([colour("cloak", "#2F6F73")]));
    let duller = change(&knight, &duller, |p| {
        p.areas[0].steps[0].original_colour = Some(Colour::Rgb([0, 130, 140]));
    });
    let screen = open(cx, &knight, &duller);
    let less = "Less vivid than the picture. Your paints cannot reach it.";
    screen.sees(cx, &["This mix", "Wanted", less]);

    assert!(screen.mentions(cx, "Wanted: Colour #00828C"));

    let far = save_areas(&knight, "Far", json!([colour("cloak", "#8000FF")]));
    assert_eq!(only(&far.project).advice, Advice::NotReachable);
    let screen = open(cx, &knight, &far);
    screen.sees(cx, &["This mix", "Wanted"]);
    assert!(screen.mentions(cx, "Wanted: Colour #8000FF"));
    screen.sees(cx, &["Nothing you own is close to this."]);
}

#[gpui_kit::test]
fn shows_the_paint_to_buy_if_nothing_else_helps(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = save_areas(&knight, "Buy", json!([colour("gem", "#FF2020")]));
    let step = only(&stored.project);
    assert_eq!(step.advice, Advice::Buy);
    let better = step.suggested.clone().unwrap().name;
    let mixed = &step.recipe.as_ref().unwrap().ingredients;
    let screen = open(cx, &knight, &stored);
    let helps = "On your list";
    screen.sees(cx, &["This mix", "Wanted", helps, &better, "Not owned"]);
    for ingredient in mixed {
        screen.sees(cx, &[&ingredient.paint.name]);
    }

    let stored = change(&knight, &stored, |p| {
        let step = &mut p.areas[0].steps[0];
        step.recipe = None;
        step.verdict = None;
        step.alternatives.clear();
    });
    let screen = open(cx, &knight, &stored);
    let needs = "Your paints cannot mix this. It needs this paint:";
    screen.settle(cx);
    screen.reach_and_press(cx, "keep-offers");
    screen.settle(cx);
    screen.sees(cx, &[needs, &better, "Not owned"]);
    screen.sees_not(cx, &["drop", helps]);
}

#[gpui_kit::test]
fn shows_notes_alternatives_and_shelf_changes_only_where_they_apply(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = knight.save();
    let count = |at: usize| {
        let steps = stored.project.areas[at].steps.iter();
        steps.filter(|s| !s.alternatives.is_empty()).count()
    };
    let stored = change(&knight, &stored, |p| {
        p.set_note(Some("cloak"), "Two thin coats").unwrap();
        p.set_note(None, "For Anna").unwrap();
    });
    let screen = open(cx, &knight, &stored);
    screen.sees(cx, &["Note: Two thin coats", "About the project: For Anna"]);
    for at in 0..4 {
        screen.click(cx, &format!("area-{at}"));
        let labels = screen.labels(cx);
        let shown = labels.iter().filter(|l| l.contains("Press the colour."));
        assert_eq!(shown.count(), count(at), "area {at}");
    }
    screen.sees_not(cx, &["Two thin coats", "No longer on your shelf"]);
    screen.sees(cx, &["About the project: For Anna"]);
}

#[gpui_kit::test]
fn a_rough_colour_is_marked(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = save_areas(&knight, "One", json!([colour("cloak", "#2F6F73")]));
    let first = only(&stored.project);
    let paint = &first.recipe.as_ref().unwrap().ingredients[0].paint;
    let screen = open(cx, &knight, &stored);
    screen.sees_not(cx, &["Rough colour"]);

    // A photo with a neutral area whose colour is a guess.
    let place = |column| core::cell(column, 0);
    let photo = core::Card::new()
        .patch(place(0), [200; 3])
        .patch(place(2), [120, 60, 50])
        .save(knight.dir.path(), "card.png");
    let mut grey = core::grey_reference(place(0), 200);
    grey.estimated = Some(true);
    let store = core::store_in(&data(&knight));
    let request = core::request(&photo, vec![grey], vec![core::tile(place(2), &paint.code)]);
    store.save_photo(&request, None).unwrap();
    screen.wait_for(cx, "Rough colour");
}

#[gpui_kit::test]
fn never_shows_a_delta_e(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = knight.save();
    let screen = open(cx, &knight, &stored);
    for at in 0..4 {
        screen.click(cx, &format!("area-{at}"));
        screen.sees_not(cx, &["delta", "Delta", "ΔE"]);
    }
}

#[gpui_kit::test]
fn arrows_move_through_the_areas(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = knight.save();
    let screen = open(cx, &knight, &stored);
    screen.reach(cx, "area-0");
    assert_eq!(screen.find(cx, "area-0").focused(), Some(true));
    screen.press(cx, "down");
    screen.press(cx, "down");
    screen.press(cx, "up");
    assert!(screen.is_current(cx, "area-1"));
    assert_eq!(screen.find(cx, "area-1").focused(), Some(true));
}

#[gpui_kit::test]
fn the_recipe_is_shown_before_the_picture(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = knight.save_as(
        "Early",
        &knight.request(
            knight.front_and_back(),
            json!([on("front", "cloak", CLOAK)]),
        ),
    );
    let screen = open(cx, &knight, &stored.unwrap());
    screen.sees(
        cx,
        &[Step::Shadow, Step::Base].map(|s| match s {
            Step::Shadow => "Shadow",
            _ => "Base",
        }),
    );
}

/// The mix of the first step with several paints, painted and measured in this colour.
fn measure_first_mix(knight: &core::knight::Knight, project: &Project, colour: &str) -> StepAt {
    let steps = project.areas.iter().flat_map(|a| {
        let at = |s: &ProjectStep| StepAt::area(a.name(), s.step);
        a.steps.iter().map(move |s| (at(s), s))
    });
    let mixes = steps.filter_map(|(at, s)| Some((at, &s.recipe.as_ref()?.ingredients)));
    let (at, mix) = mixes.into_iter().find(|(_, i)| i.len() > 1).unwrap();
    let parts = mix.iter().map(|i| (i.paint.code.as_str(), i.drops));
    let colour = Colour::parse(&json!(colour)).unwrap().lab();
    core::write_mixes(&data(knight), &[(parts.collect(), colour)]);
    at
}

#[gpui_kit::test]
fn a_measured_mix_is_marked_wherever_it_is_offered(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = knight.save();
    let screen = open(cx, &knight, &stored);
    screen.settle(cx);
    screen.sees_not(cx, &["Measured mix"]);
    let at = measure_first_mix(&knight, &stored.project, "#405060");
    let areas = stored.project.areas.iter();
    let area = areas
        .map(|a| StepAt::area(a.name(), at.step))
        .position(|a| a == at);
    screen.click(cx, &format!("area-{}", area.unwrap()));
    // The offer, and the recipe in use.
    screen.wait_for(cx, "Measured mix");
    screen.settle(cx);
    assert!(screen.mentions(
        cx,
        "The program knows more about your paints now: this mix comes out different."
    ));
    screen.update(cx, |window, cx| {
        screen
            .desk
            .update(cx, |desk, cx| desk.open_step(at, window, cx));
    });
    screen.settle(cx);
    screen.sees(cx, &["Measured mix", "From your paints"]);
}
