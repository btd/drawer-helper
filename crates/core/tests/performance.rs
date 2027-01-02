mod common;

#[path = "models/mod.rs"]
mod models;

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use common::{
    Card, FAR, cell, grey_reference, lab, outline, painter_with_swatches, paints_with,
    photo_of::{self, Shot, photo_of_sheet},
    picture, request, store_in, store_with_mixes, test_colours, tile, tones,
};
use paint_core::{
    advice::{Target, Wanted, answer},
    catalogue::{ResolvedPaint, built_in},
    colour::Lab,
    effects::{Effect, HowMuch},
    ground::Ground,
    highlights::Choices,
    mix::try_mix,
    mixer::KubelkaMunk,
    model::View,
    painting::{Coat, DETAILS_FROM, details, painted},
    photo::Picture,
    plan::{PlanRequest, Step, Tones, plan, plan_in},
    project::{OwnIngredient, Project, Shelf},
    projects::ProjectStore,
    relief::Relief,
    render::{
        area_picture, check_picture, colour_sheet_svg, comparison_svg, overview_svg, plan_svg,
        to_png,
    },
    replacements::{Needed, replace},
    stl::Model,
    strokes::Stroke,
    weathering::{Layer, Paintwork, Shows, amounts, each_alone, weathered},
};
use serde_json::json;

fn a_hundred_codes() -> Vec<&'static str> {
    let codes: Vec<_> = built_in()
        .iter()
        .filter(|p| p.product_type.is_mixable() && p.chart_colour.is_some() && !p.discontinued)
        .map(|p| p.code.as_str())
        .take(100)
        .collect();
    assert_eq!(codes.len(), 100);
    codes
}

fn a_hundred_mixable_paints() -> Vec<ResolvedPaint> {
    paints_with(&a_hundred_codes())
}

/// As many mixable paints as the owner has.
const OWNED: usize = 38;

fn time_for(paints: &[ResolvedPaint], count: usize) -> Duration {
    let colours = test_colours().into_iter().rev().take(count);
    let targets = colours
        .enumerate()
        .map(|(n, rgb)| Target::new(format!("colour {n}"), Wanted::Colour(lab(rgb))));

    let start = Instant::now();
    let report = answer(&KubelkaMunk, paints, targets.collect());
    if count > 1 {
        to_png(&overview_svg(&report.results).unwrap()).unwrap();
    }
    for result in &report.results {
        to_png(&comparison_svg(result).unwrap()).unwrap();
    }
    let time = start.elapsed();
    println!("{count} targets: {time:?}");
    time
}

#[test]
#[ignore = "needs a release build"]
fn answers_in_time_with_100_mixable_paints() {
    let paints = a_hundred_mixable_paints();
    assert!(time_for(&paints, 1) <= Duration::from_secs(2));
    assert!(time_for(&paints, 5) <= Duration::from_secs(5));
}

#[test]
#[ignore = "needs a release build"]
fn answers_in_time_with_50_measured_mixes() {
    let codes = a_hundred_codes();
    let plain = a_hundred_mixable_paints();
    let paint = |code: &str| plain.iter().find(|p| p.code == code).unwrap();
    let mut mixes = Vec::new();
    for (index, first) in codes.iter().enumerate() {
        let own = paint(first);
        let others = codes[index + 1..]
            .iter()
            .filter(|c| paint(c).mixes_with(own));
        // Somewhere between both paints, so that most can be explained.
        mixes.extend(others.take(2).map(|second| {
            let [a, b] = [first, second].map(|code| paint(code).lab().unwrap());
            let colour = Lab::new((a.l + b.l) / 2.0, (a.a + b.a) / 2.0, (a.b + b.b) / 2.0);
            (vec![(*first, 1), (*second, 2)], colour)
        }));
    }
    mixes.truncate(50);
    assert_eq!(mixes.len(), 50);
    let (_dir, store) = store_with_mixes(&codes, &mixes);
    let start = Instant::now();
    let paints = store.paints().unwrap();
    println!("paints with 50 mixes: {:?}", start.elapsed());
    assert!(paints.iter().filter(|p| p.learned.is_some()).count() > 20);
    assert!(time_for(&paints, 1) <= Duration::from_secs(2));
    assert!(time_for(&paints, 5) <= Duration::from_secs(5));
}

#[test]
#[ignore = "needs a release build"]
fn measures_a_large_photo_in_time() {
    let dir = tempfile::tempdir().unwrap();
    let cells: Vec<_> = (0..20).map(|n| cell(n % 5, n / 5 + 1)).collect();
    let colours = test_colours().into_iter().skip(30);
    let mut card = cells
        .iter()
        .zip(colours)
        .fold(Card::new(), |card, (area, rgb)| card.patch(*area, rgb))
        .patch(cell(0, 0), [190; 3]);
    card.size = (4000, 3000);
    let photo = card.save(dir.path(), "card.jpg");
    let codes = ["72.001", "72.005", "72.008", "72.021", "72.023"];
    let tiles = cells.iter().zip(codes.iter().cycle());
    let tiles: Vec<_> = tiles.map(|(area, code)| tile(*area, code)).collect();
    let request = request(&photo, vec![grey_reference(cell(0, 0), 190)], tiles);

    let start = Instant::now();
    let measurement = store_in(dir.path()).measure(&request).unwrap();
    check_picture(&measurement).unwrap();
    to_png(&colour_sheet_svg(&measurement).unwrap()).unwrap();
    let time = start.elapsed();
    println!("20 tiles in 12 megapixels: {time:?}");
    assert_eq!(measurement.tiles.len(), 20);
    assert!(time <= Duration::from_secs(5));
}

#[test]
#[ignore = "needs a release build"]
fn finds_and_measures_a_printed_sheet_in_time() {
    let dir = tempfile::tempdir().unwrap();
    let boxes = ["72.001", "72.005", "72.008", "72.021", "72.023"];
    let boxes = boxes.map(|code| (code, Some([40, 60, 150])));
    let photo = photo_of_sheet(&boxes, &Shot::new(1));
    let photo = photo_of::save(&photo, dir.path(), "sheet.jpg");
    let store = store_in(dir.path());
    let start = Instant::now();
    let measurement = store.measure(&request(&photo, vec![], vec![])).unwrap();
    check_picture(&measurement).unwrap();
    let time = start.elapsed();
    println!("a sheet in 12 megapixels: {time:?}");
    assert_eq!(measurement.tiles.len(), 5);
    assert!(time <= Duration::from_secs(5));

    // What every other photo waits longer.
    let mut card = Card::new();
    card.size = (4000, 3000);
    let card = Arc::new(Picture::open(&card.save(dir.path(), "card.jpg")).unwrap());
    let start = Instant::now();
    assert!(store.find_sheet(&card).is_err());
    let time = start.elapsed();
    println!("no sheet in 12 megapixels: {time:?}");
    assert!(time < Duration::from_secs(1));
}

#[test]
#[ignore = "needs a release build"]
fn plans_a_miniature_in_time_with_100_mixable_paints() {
    let dir = tempfile::tempdir().unwrap();
    let vivid = |hue: f64| {
        let (a, b) = (90.0 * hue.cos(), 90.0 * hue.sin());
        let tone = |l: f64| (Lab::new(l, a, b), 1.0 / 3.0);
        tones(vec![tone(30.0), tone(50.0), tone(70.0)], 1.0)
    };
    let places: Vec<[f64; 4]> = (0..6)
        .map(|n| {
            let (x, y) = (f64::from(n % 2) / 2.0, f64::from(n / 2) / 3.0);
            [x, y, x + 0.5, y + 1.0 / 3.0]
        })
        .collect();
    let parts: Vec<_> = places
        .iter()
        .zip(0..)
        .map(|(place, n)| (*place, vivid(f64::from(n) * std::f64::consts::FRAC_PI_3)))
        .collect();
    let file = picture(dir.path(), "knight.png", (1500, 2000), &parts);
    let areas: Vec<_> = places
        .iter()
        .enumerate()
        .map(|(n, place)| {
            let name = format!("area {n}");
            json!({ "name": name, "outlines": [outline(*place)], "steps": Step::ALL })
        })
        .collect();
    let request = serde_json::from_value(json!({ "picture": file, "areas": areas })).unwrap();
    let paints = a_hundred_mixable_paints();

    let start = Instant::now();
    let plan = plan(&KubelkaMunk, &paints, &request).unwrap();
    area_picture(&plan.pictures[0]).unwrap();
    to_png(&plan_svg(&plan)).unwrap();
    let time = start.elapsed();
    println!("6 areas in 3 megapixels: {time:?}");
    assert!(plan.areas.iter().all(|a| a.steps.len() == Step::ALL.len()));
    assert_eq!(plan.areas.len(), 6);
    assert!(time <= Duration::from_secs(10));
}

#[test]
#[ignore = "needs a release build"]
fn lists_50_projects_and_opens_one_with_large_pictures_in_time() {
    let dir = tempfile::tempdir().unwrap();
    let places = [[0.0, 0.0, 0.5, 1.0], [0.5, 0.0, 1.0, 1.0]];
    let mut pictures = Vec::new();
    let mut areas = Vec::new();
    for (n, side) in ["front", "back", "left"].into_iter().enumerate() {
        let tone = |l: f64, a: f64| (Lab::new(l, a, 15.0 * n as f64 - 15.0), 1.0 / 3.0);
        let fill = |a: f64| tones(vec![tone(30.0, a), tone(45.0, a), tone(60.0, a)], 1.0);
        let parts = [(places[0], fill(-15.0)), (places[1], fill(15.0))];
        let small = image::open(picture(dir.path(), "small.png", (400, 300), &parts)).unwrap();
        let large = small.resize_exact(4000, 3000, image::imageops::FilterType::Nearest);
        let file = dir.path().join(format!("{side}.jpg"));
        large.save(&file).unwrap();
        pictures.push(json!({ "label": side, "file": file }));
        areas.extend(places.iter().enumerate().map(|(at, place)| {
            json!({ "name": format!("{side} {at}"), "picture": side, "outlines": [outline(*place)] })
        }));
    }
    let request: PlanRequest =
        serde_json::from_value(json!({ "pictures": pictures, "areas": areas })).unwrap();
    let paints = a_hundred_mixable_paints();
    let opened = request.open().unwrap();
    let plan = plan_in(&KubelkaMunk, &paints, &request.areas, &opened).unwrap();
    let store = ProjectStore::new(dir.path().join("data"));
    for n in 0..50 {
        let name = format!("Knight {n:02}");
        let project = Project::new(&name, None, &request.areas, &opened, &plan).unwrap();
        store.save_new(project, &opened, None).unwrap();
    }

    let start = Instant::now();
    let listing = store.list().unwrap();
    let time = start.elapsed();
    println!("50 projects: {time:?}");
    assert_eq!(listing.projects.len(), 50);
    assert!(time <= Duration::from_secs(2));

    let start = Instant::now();
    let stored = store.find("Knight 25").unwrap();
    let copies = stored.open_pictures();
    let view = stored
        .project
        .view(&KubelkaMunk, &Shelf::new(&paints), &copies);
    to_png(&plan_svg(&view.plan)).unwrap();
    for picture in &view.plan.pictures {
        area_picture(picture).unwrap();
    }
    let time = start.elapsed();
    println!("Project with 3 pictures of 12 megapixels: {time:?}");
    assert_eq!(view.plan.pictures.len(), 3);
    assert!(time <= Duration::from_secs(5));
}

#[test]
#[ignore = "needs a release build"]
fn a_new_area_and_a_mix_are_there_at_once() {
    let mut paints = a_hundred_mixable_paints();
    for paint in paints.iter_mut().filter(|p| p.owned).skip(OWNED) {
        paint.owned = false;
    }
    assert_eq!(paints.iter().filter(|p| p.owned).count(), OWNED);
    let dir = tempfile::tempdir().unwrap();
    let tone = |l: f64| (Lab::new(l, 45.0, 25.0), 1.0 / 3.0);
    let whole = [0.0, 0.0, 1.0, 1.0];
    let parts = [(whole, tones(vec![tone(25.0), tone(45.0), tone(65.0)], 1.0))];
    let file = picture(dir.path(), "cloak.png", (1500, 2000), &parts);
    let area = json!({ "name": "cloak", "outlines": [outline([0.1, 0.1, 0.9, 0.9])] });
    let request: PlanRequest =
        serde_json::from_value(json!({ "picture": file, "areas": [area] })).unwrap();
    let opened = request.open().unwrap();

    let start = Instant::now();
    let plan = plan_in(&KubelkaMunk, &paints, &request.areas, &opened).unwrap();
    let time = start.elapsed();
    println!("A new area: {time:?}");
    let steps = &plan.areas[0].steps;
    assert!(steps.len() == 3 && steps.iter().all(|s| s.planned_colour.is_some()));
    assert!(time <= Duration::from_secs(1));

    let parts: Vec<OwnIngredient> = paints
        .iter()
        .filter(|p| p.owned)
        .take(3)
        .map(|p| {
            serde_json::from_value(json!({ "paint": { "code": p.code }, "drops": 1 })).unwrap()
        })
        .collect();
    let wanted = lab([90, 60, 50]);
    let start = Instant::now();
    let mix = try_mix(&KubelkaMunk, &Shelf::new(&paints), &parts, Some(wanted)).unwrap();
    let time = start.elapsed();
    println!("A mix with one more drop of each: {time:?}");
    assert_eq!(mix.one_more.len(), 3);
    assert!(time <= Duration::from_millis(100));
}

/// SC-002 and SC-003, with the model of the owner.
#[test]
#[ignore = "needs a release build and PAINT_HELPER_MODEL"]
fn shows_and_turns_a_model_in_time() {
    let start = Instant::now();
    let model = Model::open(&models::owners_model(), None).unwrap();
    let mut view = View::new(models::owners_model(), &model);
    model.draw(&view, 1800);
    let shown = start.elapsed();
    println!("{} triangles on screen: {shown:?}", model.triangles());
    assert!(shown <= Duration::from_secs(3));

    for threads in [1, 4, 8] {
        let times = (0..8).map(|n| {
            view.turn = [f64::from(n) * 45.0, 15.0];
            let start = Instant::now();
            model.draw_with(&view, 700, threads);
            start.elapsed()
        });
        let slowest = times.max().unwrap();
        println!("turned with {threads} threads: {slowest:?}");
        // One thread is only for comparison with slow computers.
        assert!(threads == 1 || slowest <= Duration::from_millis(100));
    }
    let start = Instant::now();
    model.picture(&view);
    println!("picture with shape: {:?}", start.elapsed());
}

/// SC-004 of the highlights, on the largest picture that is painted.
#[test]
#[ignore = "needs a release build"]
fn paints_highlights_in_time() {
    let folder = models::folder_with(&models::box_with_belt());
    let model = Model::open(folder.path(), None).unwrap();
    let mut view = View::new(folder.path().to_owned(), &model);
    view.turn = [40.0, 15.0];
    let drawn = model.picture(&view);
    let picture = drawn.picture.image();
    let relief = Relief::read(Some(&drawn.shape), view.zoom).unwrap();
    let outlines: Vec<_> = serde_json::from_value(json!([outline([0.1, 0.1, 0.9, 0.9])])).unwrap();
    let tones = Choices::of(Tones::plain(lab([90, 110, 140]))).tones;

    let start = Instant::now();
    painted(picture, &[Coat::new(tones, &outlines)], Some(&relief));
    let large = start.elapsed();
    let small = image::imageops::thumbnail(picture, DETAILS_FROM, DETAILS_FROM);
    let start = Instant::now();
    details(&small, &outlines, &tones, Some(&relief)).unwrap();
    let details = start.elapsed();
    println!(
        "{:?} painted: {large:?}, small pictures: {details:?}",
        picture.dimensions()
    );
    assert!(large <= Duration::from_millis(500) && details <= Duration::from_secs(1));
}

/// SC-002 of the effects: each on the whole of the largest picture that is painted, and all of them
/// with 500 strokes.
#[test]
#[ignore = "needs a release build"]
fn draws_effects_in_time() {
    let folder = models::folder_with(&models::box_with_belt());
    let model = Model::open(folder.path(), None).unwrap();
    let mut view = View::new(folder.path().to_owned(), &model);
    view.turn = [40.0, 15.0];
    let drawn = model.picture(&view);
    let picture = drawn.picture.image();
    let relief = Relief::read(Some(&drawn.shape), view.zoom).unwrap();
    let outlines: Vec<_> =
        serde_json::from_value(json!([outline([0.05, 0.05, 0.95, 0.95])])).unwrap();
    let tones = Choices::of(Tones::plain(lab([90, 110, 140]))).tones;
    let coats = [Coat::new(tones, &outlines)];
    let of = |picture| {
        let work = Paintwork {
            coats: &coats,
            layers: &[],
            relief: Some(&relief),
            above: 15.0,
        };
        let start = Instant::now();
        let seen: (_, Ground) = (work.clean(picture), work.ground(picture));
        println!("{:?} painted: {:?}", picture.dimensions(), start.elapsed());
        seen
    };
    let layer = |effect: Effect, strokes| Layer {
        effect,
        how_much: HowMuch::Lot,
        colour: lab([110, 70, 40]),
        second: (effect.steps().len() > 1).then(|| lab([190, 110, 50])),
        shows: vec![Shows::OnMetal],
        strokes,
    };

    let (clean, ground) = of(picture);
    for effect in Effect::ALL {
        let start = Instant::now();
        let with = weathered(&clean, &ground, &[layer(effect, None)]);
        let time = start.elapsed();
        println!("{} everywhere: {time:?}", effect.name());
        assert!(with != clean);
        assert!(time <= Duration::from_millis(250), "{}", effect.name());
    }
    let many = Effect::ALL.map(|effect| {
        let strokes = (0..100).map(|n| {
            let y = 0.05 + 0.009 * f64::from(n);
            let line = [[0.1, y], [0.5, 1.0 - y], [0.9, y]];
            Stroke::line(&line, 0.03, n % 5 == 4).unwrap()
        });
        layer(effect, Some(strokes.collect()))
    });
    let start = Instant::now();
    weathered(&clean, &ground, &many);
    let time = start.elapsed();
    println!("500 strokes: {time:?}");
    assert!(time <= Duration::from_millis(500));

    let small = image::imageops::thumbnail(picture, DETAILS_FROM, DETAILS_FROM);
    let start = Instant::now();
    let (clean, ground) = of(&small);
    each_alone(
        &clean,
        &ground,
        &Effect::ALL.map(|effect| layer(effect, None)),
    );
    amounts(&clean, &ground, &layer(Effect::Mud, None)).unwrap();
    let time = start.elapsed();
    println!("all small pictures: {time:?}");
    assert!(time <= Duration::from_secs(1));
}

/// FR-006.
#[test]
#[ignore = "needs a release build, 1 GB of memory and 500 MB on disk"]
fn opens_ten_million_triangles() {
    let folder = tempfile::tempdir().unwrap();
    let side = 2236_u32;
    let height = |x: u32, y: u32| ((x as f32 / 90.0).sin() + (y as f32 / 70.0).cos()) * 20.0;
    let corner = |x: u32, y: u32| [x as f32 / 10.0, y as f32 / 10.0, height(x, y)];
    let count = u64::from(side) * u64::from(side) * 2;
    let mut bytes = vec![0; 80];
    bytes.extend(u32::try_from(count).unwrap().to_le_bytes());
    for (x, y) in (0..side).flat_map(|x| (0..side).map(move |y| (x, y))) {
        let [a, b, c, d] = [(0, 0), (1, 0), (1, 1), (0, 1)].map(|(i, j)| corner(x + i, y + j));
        for triangle in [[a, b, c], [a, c, d]] {
            bytes.extend([0; 12]);
            bytes.extend(triangle.iter().flatten().flat_map(|v| v.to_le_bytes()));
            bytes.extend([0; 2]);
        }
    }
    std::fs::write(folder.path().join("land.stl"), &bytes).unwrap();
    drop(bytes);
    let start = Instant::now();
    let model = Model::open(folder.path(), None).unwrap();
    println!(
        "{} triangles read: {:?}",
        model.triangles(),
        start.elapsed()
    );
    assert_eq!(model.triangles() as u64, count);
    let view = View::new(folder.path().to_owned(), &model);
    let start = Instant::now();
    model.draw(&view, 700);
    println!("turned: {:?}", start.elapsed());
}

#[test]
#[ignore = "needs a release build"]
fn recipes_with_two_makers_and_twenty_replaced_steps_in_time() {
    let usable = |vendor: &str| {
        let own = built_in().iter().filter(|p| p.vendor == vendor);
        let own = own.filter(|p| p.product_type.is_mixable() && p.chart_colour.is_some());
        let codes = own.filter(|p| !p.discontinued).map(|p| p.code.as_str());
        codes.take(OWNED).collect::<Vec<_>>()
    };
    let codes = [usable("Vallejo"), usable("The Army Painter")].concat();
    assert_eq!(codes.len(), 2 * OWNED);
    let paints = paints_with(&codes);
    let wanted: Vec<_> = test_colours().into_iter().take(20).map(lab).collect();

    let start = Instant::now();
    let target = Target::new("colour", Wanted::Colour(wanted[0]));
    answer(&KubelkaMunk, &paints, vec![target]);
    let time = start.elapsed();
    println!("Recipes with two makers: {time:?}");
    assert!(time <= Duration::from_millis(500));

    let steps: Vec<_> = wanted.into_iter().map(Needed::from).collect();
    let missing = paints.iter().find(|p| !p.owned && p.in_use && p.mixable);
    let start = Instant::now();
    let found = replace(&KubelkaMunk, &paints, missing.unwrap(), &steps);
    let time = start.elapsed();
    println!("A paint replaced in 20 steps: {time:?}");
    assert!(!found.ways.is_empty() || found.far_mix.is_some());
    assert!(time <= Duration::from_millis(500));
}

#[test]
#[ignore = "needs a release build"]
fn a_project_with_twenty_colours_that_nothing_is_close_to_opens_in_time() {
    let dir = tempfile::tempdir().unwrap();
    let paints = painter_with_swatches();
    let whole = [0.0, 0.0, 1.0, 1.0];
    let tone = |l: f64| (Lab::new(l, 5.0, 5.0), 0.5);
    let parts = [(whole, tones(vec![tone(30.0), tone(60.0)], 1.0))];
    let file = picture(dir.path(), "knight.png", (1000, 1000), &parts);
    let areas: Vec<_> = FAR
        .iter()
        .step_by(5)
        .enumerate()
        .map(|(n, colour)| {
            let (x, y) = ((n % 5) as f64 / 5.0, (n / 5) as f64 / 4.0);
            json!({
                "name": format!("area {n}"), "outlines": [outline([x, y, x + 0.2, y + 0.25])],
                "steps": ["base"], "colours": { "base": colour },
            })
        })
        .collect();
    assert_eq!(areas.len(), 20);
    let request: PlanRequest =
        serde_json::from_value(json!({ "picture": file, "areas": areas })).unwrap();

    let start = Instant::now();
    let opened = request.open().unwrap();
    let plan = plan_in(&KubelkaMunk, &paints, &request.areas, &opened).unwrap();
    println!(
        "20 colours that nothing is close to, planned: {:?}",
        start.elapsed()
    );
    let store = ProjectStore::new(dir.path().join("data"));
    let project = Project::new("Knight", None, &request.areas, &opened, &plan).unwrap();
    store.save_new(project, &opened, None).unwrap();

    let start = Instant::now();
    let stored = store.find("Knight").unwrap();
    let copies = stored.open_pictures();
    let shelf = Shelf::new(&paints);
    let view = stored.project.view(&KubelkaMunk, &shelf, &copies);
    let time = start.elapsed();
    println!("the same, opened: {time:?}");
    let steps = view.plan.areas.iter().flat_map(|a| &a.steps);
    assert_eq!(steps.filter(|s| s.result.is_far()).count(), 20);
    assert!(time <= Duration::from_millis(500));
}
