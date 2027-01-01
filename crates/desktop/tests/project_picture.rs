mod common;

use std::fs;

use common::{
    core::knight::{ARMOUR, CLOAK, on},
    *,
};
use gpui_kit::{TestAppContext, point, px, test::TestWindowExt as _};
use paint_core::plan::PictureInput;
use serde_json::json;

/// Clicks a place of the shown picture. The pictures are square.
fn click_at(screen: &Screen, cx: &mut TestAppContext, x: f64, y: f64) {
    screen.click_in(cx, "picture", x, y);
}

#[gpui_kit::test]
fn an_area_brings_its_picture_with_its_outline(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = open(cx, &knight, &knight.save());
    screen.wait_for(cx, "front, with cloak outlined");
    screen.click(cx, "area-3");
    screen.wait_for(cx, "back, with pack outlined");
    assert!(screen.is_current(cx, "picture-back"));
}

#[gpui_kit::test]
fn an_area_is_chosen_in_the_picture(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = open(cx, &knight, &knight.save());
    screen.wait_for(cx, "front, with cloak outlined");
    click_at(&screen, cx, 0.8, 0.3);
    screen.sees(cx, &["front, with armour outlined"]);
    click_at(&screen, cx, 0.7, 0.95);
    screen.sees(cx, &["front, with belt outlined"]);
    // Nothing is outlined here, so nothing changes.
    click_at(&screen, cx, 0.95, 0.95);
    screen.sees(cx, &["front, with belt outlined"]);
}

#[gpui_kit::test]
fn the_smaller_of_two_overlapping_areas_is_chosen(cx: &mut TestAppContext) {
    let knight = knight();
    let areas = json!([
        on("front", "cloak", CLOAK),
        on("front", "clasp", [0.1, 0.1, 0.3, 0.3]),
        on("front", "armour", ARMOUR),
    ]);
    let request = knight.request(knight.front_and_back(), areas);
    let stored = knight.save_as("Overlap", &request).unwrap();
    let screen = open(cx, &knight, &stored);
    screen.wait_for(cx, "front, with cloak outlined");
    click_at(&screen, cx, 0.2, 0.2);
    screen.sees(cx, &["front, with clasp outlined"]);
    click_at(&screen, cx, 0.2, 0.6);
    screen.sees(cx, &["front, with cloak outlined"]);
}

#[gpui_kit::test]
fn another_picture_keeps_the_recipes_and_has_no_outline(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = knight.save();
    let photo = core::Card::new().save(knight.dir.path(), "photo.png");
    let input = json!([{ "label": "my model", "file": photo, "kind": "own_model" }]);
    let input = serde_json::from_value::<Vec<PictureInput>>(input).unwrap();
    let mut pictures = stored.pictures(|_| false);
    pictures.add_all(&input).unwrap();
    let mut project = stored.project.clone();
    project.add_pictures(&pictures);
    let stored = knight
        .store
        .save_change(&stored, project, &pictures)
        .unwrap();
    let screen = open(cx, &knight, &stored);
    let recipes = |labels: Vec<String>| -> Vec<String> {
        let start = labels.iter().position(|l| l == "Shadow").unwrap();
        let skip =
            |l: &String| !l.contains("front") && !l.contains("back") && !l.contains("my model");
        labels.into_iter().skip(start).filter(skip).collect()
    };
    screen.wait_for(cx, "front, with cloak outlined");
    let before = recipes(screen.labels(cx));
    for (id, label) in [("picture-back", "back"), ("picture-my model", "my model")] {
        screen.click(cx, id);
        screen.wait_until(cx, label, |s, cx| {
            // The top bar, the button and the picture.
            s.labels(cx).iter().filter(|l| *l == label).count() == 3
        });
        assert_eq!(recipes(screen.labels(cx)), before);
        assert!(screen.is_current(cx, "area-0"));
    }
}

#[gpui_kit::test]
fn an_area_without_a_picture_keeps_the_one_before(cx: &mut TestAppContext) {
    let knight = knight();
    let areas = json!([
        on("back", "cloak", CLOAK),
        { "name": "gem", "colours": { "base": "#2F6F73" } },
    ]);
    let request = knight.request(knight.front_and_back(), areas);
    let screen = open(cx, &knight, &knight.save_as("Gem", &request).unwrap());
    screen.wait_for(cx, "back, with cloak outlined");
    screen.click(cx, "area-1");
    assert!(screen.is_current(cx, "picture-back"));
    screen.sees_not(cx, &["outlined"]);
}

#[gpui_kit::test]
fn a_missing_or_damaged_picture_is_explained_beside_the_recipe(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = knight.save();
    let file = |at| picture_file(&knight, &stored, at);
    fs::remove_file(file(0)).unwrap();
    fs::write(file(1), "not a picture").unwrap();
    let screen = open(cx, &knight, &stored);
    let says = |s: &Screen, cx: &mut TestAppContext, text: &str| {
        let labels = s.labels(cx);
        labels
            .iter()
            .any(|l| l.contains("cannot be shown") && l.contains(text))
    };
    screen.wait_until(cx, "missing", |s, cx| says(s, cx, "is missing"));
    screen.sees(cx, &["Shadow", "Base"]);
    screen.click(cx, "area-3");
    screen.wait_until(cx, "damaged", |s, cx| says(s, cx, "changed or damaged"));
}

#[gpui_kit::test]
fn many_pictures_stay_beside_the_areas_and_the_recipes(cx: &mut TestAppContext) {
    let knight = knight();
    let mut pictures = knight.front_and_back();
    let front = fs::read(knight.file("front.png")).unwrap();
    for number in 1..=10_u8 {
        let file = knight.dir.path().join(format!("turntable-{number}.png"));
        fs::write(&file, [front.as_slice(), &[number]].concat()).unwrap();
        let label = format!("Turntable picture {number}");
        let all = pictures.as_array_mut().unwrap();
        all.push(json!({ "label": label, "file": file }));
    }
    let request = knight.request(pictures, json!([on("front", "cloak", CLOAK)]));
    let stored = knight.save_as("Many", &request).unwrap();
    let screen = open(cx, &knight, &stored);
    screen.wait_for(cx, "front, with cloak outlined");
    let space = screen.find(cx, "picture").bounds();
    let labels = (1..=10).map(|n| format!("Turntable picture {n}"));
    let mut tops = vec![];
    for label in ["front".into(), "back".into()].into_iter().chain(labels) {
        let id = format!("picture-{label}");
        screen.reach(cx, &id);
        // The row follows the focus one frame later.
        screen.refresh(cx);
        let button = screen.find(cx, &id).bounds();
        let row = screen.find(cx, "previews").bounds();
        assert!(button.left() >= row.left(), "{label}: {button:?}");
        assert!(button.right() <= row.right(), "{label}: {button:?}");
        assert!(button.top() >= space.bottom(), "{label}: {button:?}");
        tops.push(button.top());
    }
    // One line, however many there are.
    tops.dedup();
    assert_eq!(tops.len(), 1, "{tops:?}");
}

#[gpui_kit::test]
fn the_overview_shows_the_colours_of_all_areas_together(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = open(cx, &knight, &knight.save());
    screen.settle(cx);
    let painted = |s: &Screen, cx: &TestAppContext| cx.read(|cx| s.desk.read(cx).painted().len());
    let on_front = painted(&screen, cx);
    screen.click(cx, "area-3");
    screen.settle(cx);
    let on_back = painted(&screen, cx);
    screen.click(cx, "area-0");

    screen.click(cx, "overview");
    screen.settle(cx);
    assert!(screen.is_current(cx, "overview"));
    assert!(!screen.is_current(cx, "picture-front"));
    assert_eq!(painted(&screen, cx), on_front + on_back);
    screen.find(cx, "overview-front");
    screen.find(cx, "overview-back");
    screen.sees_not(cx, &["outlined"]);

    // Its recipes are shown, and the overview stays.
    screen.click(cx, "band-3");
    assert!(screen.is_current(cx, "area-3") && screen.is_current(cx, "band-3"));
    assert!(screen.is_current(cx, "overview"));
    screen.click(cx, "area-1");
    assert!(screen.is_current(cx, "band-1") && screen.is_current(cx, "overview"));

    screen.click(cx, "picture-back");
    assert!(!screen.is_current(cx, "overview"));
    assert_eq!(painted(&screen, cx), on_back);
}

#[gpui_kit::test]
fn an_area_is_chosen_in_a_picture_of_the_overview(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = open(cx, &knight, &knight.save());
    screen.settle(cx);
    screen.click(cx, "overview");
    screen.settle(cx);
    // The picture is square and at the bottom of its space.
    let space = screen.find(cx, "overview-front").bounds().size;
    let side = space.width.min(space.height);
    let offset = point(
        (space.width - side) / 2.0 + side * 0.8,
        space.height - side * 0.7,
    );
    screen.update(cx, |window, cx| {
        window.click_at("overview-front", offset, cx)
    });
    screen.refresh(cx);
    assert!(screen.is_current(cx, "area-1"));
    assert!(screen.is_current(cx, "overview"));
}

#[gpui_kit::test]
fn the_overview_has_areas_without_a_picture_too(cx: &mut TestAppContext) {
    let knight = knight();
    let areas = json!([
        on("back", "cloak", CLOAK),
        { "name": "gem", "colours": { "base": "#2F6F73" } },
    ]);
    let request = knight.request(knight.front_and_back(), areas);
    let screen = open(cx, &knight, &knight.save_as("Gem", &request).unwrap());
    screen.settle(cx);
    screen.click(cx, "overview");
    screen.settle(cx);
    screen.find(cx, "band-1");
    // Nothing is outlined in the front picture.
    screen.sees(cx, &["gem"]);
    let ids = screen.update(cx, |window, _| window.try_find("overview-front").is_some());
    assert!(!ids);
}

const VIEWS: [&str; 4] = [
    "painted-picture",
    "original-picture",
    "grey-picture",
    "grey-plan",
];

#[gpui_kit::test]
fn the_views_lie_on_the_picture_and_choose_no_area(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = open(cx, &knight, &knight.save());
    screen.wait_for(cx, "front, with cloak outlined");
    let panel = screen.find(cx, "picture").bounds();
    let square = screen.square_in(cx, "picture");
    for id in VIEWS {
        let button = screen.find(cx, id).bounds();
        assert!(button.bottom() <= panel.bottom(), "{id}: {button:?}");
        assert!(button.top() >= square.bottom(), "{id}: {button:?}");
    }
    for (index, id) in VIEWS.into_iter().enumerate() {
        if index % 2 == 0 {
            screen.reach_and_press(cx, id);
        } else {
            screen.click(cx, id);
        }
        screen.settle(cx);
        assert!(screen.is_current(cx, id));
        assert!(screen.is_current(cx, "area-0"));
    }
}

#[gpui_kit::test]
fn previews_start_with_the_overview_and_end_with_a_new_one(cx: &mut TestAppContext) {
    let knight = knight();
    let screen = open(cx, &knight, &knight.save());
    screen.settle(cx);
    let ids = [
        "overview",
        "picture-front",
        "picture-back",
        "add-picture",
        "from-model",
    ];
    let places = ids.map(|id| screen.find(cx, id).bounds());
    for pair in places.windows(2) {
        assert!(pair[0].right() <= pair[1].left() + px(16.0), "{places:?}");
        assert_eq!(pair[0].top(), pair[1].top());
    }
    assert!(places[0].top() >= screen.find(cx, "picture").bounds().bottom());
    for id in &ids[..3] {
        screen.reach_and_press(cx, id);
        screen.settle(cx);
        let current: Vec<_> = ids.iter().filter(|i| screen.is_current(cx, i)).collect();
        assert_eq!(current, [id]);
    }
}

#[gpui_kit::test]
fn without_areas_there_is_no_overview(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = change(&knight, &knight.save(), |p| p.areas.clear());
    let screen = start(cx, &data(&knight));
    screen.settle(cx);
    screen.click(cx, &format!("project-{}", stored.folder()));
    screen.settle(cx);
    let has = |cx: &mut TestAppContext, id: &'static str| {
        screen.update(cx, |window, _| window.try_find(id).is_some())
    };
    assert!(has(cx, "picture-front") && !has(cx, "overview"));
}

#[gpui_kit::test]
fn a_damaged_picture_can_still_be_chosen(cx: &mut TestAppContext) {
    let knight = knight();
    let stored = knight.save();
    fs::write(picture_file(&knight, &stored, 1), "no picture").unwrap();
    let screen = open(cx, &knight, &stored);
    screen.settle(cx);
    screen.click(cx, "picture-back");
    screen.wait_until(cx, "the problem", |s, cx| s.mentions(cx, "cannot be shown"));
    assert!(screen.is_current(cx, "picture-back"));
}

#[gpui_kit::test]
fn the_name_of_the_picture_stands_in_the_top_bar(cx: &mut TestAppContext) {
    let knight = knight();
    let long = "Photo_2026-12-30_at_the_desk_with_the_new_lamp_left_0815.jpg";
    let pictures = json!([{ "label": long, "file": knight.file("front.png") }]);
    let request = knight.request(pictures, json!([on(long, "cloak", CLOAK)]));
    let screen = open(cx, &knight, &knight.save_as("Long", &request).unwrap());
    screen.settle(cx);
    let labels = screen.labels(cx);
    let short = labels.iter().find(|l| l.contains('…'));
    let short = short.unwrap_or_else(|| panic!("{labels:#?}"));
    assert!(short.starts_with("Photo_2026-12-30_at"), "{short}");
    assert!(short.ends_with("left_0815.jpg"), "{short}");
    assert_eq!(short.chars().count(), 40);
}
