//! The English texts that agents get, compared as a whole with `messages.txt`.
//! `UPDATE_MESSAGES=1 cargo test -p paint-core --test message` writes the file again.

mod common;

use std::{collections::BTreeSet, fmt::Display, fs, path::Path};

use common::{knight::Knight, *};
use paint_core::{
    colour::Colour,
    measure::{MeasureRequest, ReferenceInput, TileInput},
    message::SheetProblem,
    mixer::KubelkaMunk,
    photo::Area,
    project::Shelf,
    shelf::{NewPaint, PaintChange, ShelfStore},
};

#[derive(Default)]
struct Texts(String);

impl Texts {
    fn add(&mut self, case: &str, text: impl Display) {
        self.0 += &format!("## {case}\n{text}\n\n");
    }

    fn measured(&mut self, case: &str, store: &ShelfStore, request: &MeasureRequest) {
        let measurement = match store.measure(request) {
            Ok(measurement) => measurement,
            Err(problem) => return self.add(case, problem),
        };
        let warnings = measurement.warnings.iter().map(ToString::to_string);
        let tiles = measurement.tiles.iter().filter_map(|t| {
            let message = t.message.as_ref()?;
            Some(format!("{}: {message}", t.name()))
        });
        let all: Vec<_> = warnings.chain(tiles).collect();
        self.add(case, all.join("\n"));
    }
}

fn measuring(texts: &mut Texts, dir: &Path) {
    let store = store_in(&dir.join("data"));
    let card = Card::new()
        .patch(cell(0, 0), [190; 3])
        .patch(cell(4, 4), [120; 3])
        .patch(cell(1, 1), [200, 30, 40])
        .patch(cell(2, 1), [0; 3])
        .patch(cell(3, 1), [255; 3])
        .patch(cell(1, 3), [12; 3]);
    let photo = card.save(dir, "card.png");
    let grey = || vec![grey_reference(cell(0, 0), 190)];
    let good = || tile(cell(1, 1), "72.021");
    let no_paint = |label: Option<&str>| TileInput {
        label: label.map(str::to_owned),
        area: Area(cell(1, 1)),
        ..Default::default()
    };
    let small = [0.5, 0.5, 0.51, 0.51];

    let tiles = vec![
        good(),
        tile(cell(2, 1), "72.023"),
        tile(cell(3, 1), "72.051"),
        tile(small, "72.005"),
        tile([0.5, 0.5, 0.4, 0.6], "72.008"),
        tile(cell(1, 1), "99.999"),
        no_paint(None),
        no_paint(Some("left one")),
        TileInput {
            paint: Some(paint_core::catalogue::PaintRef {
                name: Some("Black".into()),
                ..Default::default()
            }),
            ..no_paint(None)
        },
    ];
    texts.measured("tiles", &store, &request(&photo, grey(), tiles));
    let mix = |parts: &[(&str, u8)]| mix_tile(cell(1, 1), parts);
    let paints = store.paints().unwrap();
    let of_vallejo = || paints.iter().filter(|p| p.vendor == "Vallejo" && p.mixable);
    let pairs = of_vallejo().filter(|p| p.lab().is_none()).filter_map(|p| {
        let other = of_vallejo().find(|o| o.lab().is_some() && o.mixes_with(p))?;
        Some([(&*p.code, 1), (&*other.code, 1)])
    });
    let no_colour = pairs.min().unwrap();
    let tiles = vec![
        mix(&[("72.021", 1)]),
        mix(&[("72.021", 1); 4]),
        mix(&[("72.021", 1), ("72.021", 2)]),
        mix(&[("72.021", 6), ("72.001", 1)]),
        mix(&[("72.021", 1), ("70.951", 1)]),
        mix(&[("72.021", 1), ("72.052", 1)]),
        mix(&[("72.021", 1), ("99.999", 1)]),
        mix(&no_colour),
        TileInput {
            paint: Some(vallejo("72.021")),
            ..mix(&[("72.021", 1), ("72.001", 1)])
        },
        good(),
    ];
    texts.measured("mixes", &store, &request(&photo, grey(), tiles));
    let bad = vec![tile(cell(2, 1), "72.023")];
    texts.measured("no tile", &store, &request(&photo, grey(), bad.clone()));
    let saved = store.save_photo(&request(&photo, grey(), vec![no_paint(None)]), None);
    texts.add("nothing to save", saved.unwrap_err());

    let estimated = ReferenceInput {
        estimated: Some(true),
        label: Some("paper".into()),
        ..grey_reference(cell(0, 0), 190)
    };
    let two = vec![estimated, grey_reference(cell(4, 4), 190)];
    texts.measured("warnings", &store, &request(&photo, two, vec![good()]));
    let chart = vec![paint_reference(cell(0, 0), "72.050")];
    let own = vec![good(), tile(cell(2, 2), "72.050")];
    texts.measured("chart reference", &store, &request(&photo, chart, own));

    let references = [
        ("no reference", vec![]),
        ("dark reference", vec![grey_reference(cell(0, 0), 10)]),
        ("dark in the photo", vec![grey_reference(cell(1, 3), 190)]),
        ("bright in the photo", vec![grey_reference(cell(3, 1), 190)]),
        ("small reference", vec![grey_reference(small, 190)]),
        ("colourful", vec![paint_reference(cell(0, 0), "72.008")]),
        (
            "without colour",
            vec![paint_reference(cell(0, 0), "70.520")],
        ),
        ("unknown", vec![paint_reference(cell(0, 0), "99.999")]),
        ("neither", vec![ReferenceInput::default()]),
        (
            "both",
            vec![ReferenceInput {
                label: Some("x".into()),
                ..paint_reference(cell(0, 0), "72.050")
            }],
        ),
    ];
    for (case, references) in references {
        let case = format!("reference: {case}");
        texts.measured(&case, &store, &request(&photo, references, vec![good()]));
    }
    texts.measured("no tiles", &store, &request(&photo, grey(), vec![]));
    for problem in [
        SheetProblem::CornerMissing,
        SheetProblem::SeveralSheets,
        SheetProblem::NewerSheet,
        SheetProblem::Unreadable,
        SheetProblem::NoPrimer,
    ] {
        texts.add(&format!("sheet: {problem:?}"), problem);
    }

    fs::write(dir.join("photo.heic"), b"no picture").unwrap();
    let bytes = fs::read(&photo).unwrap();
    fs::write(dir.join("half.png"), &bytes[..bytes.len() / 2]).unwrap();
    for file in ["missing.png", "photo.heic", "half.png"] {
        let request = request(&dir.join(file), grey(), vec![good()]);
        texts.measured(&format!("picture {file}"), &store, &request);
    }

    // A photo whose only reference loses its colour.
    let on_paint = vec![paint_reference(cell(0, 0), "72.050")];
    let saved = request(&photo, on_paint, vec![good()]);
    store.save_photo(&saved, None).unwrap();
    texts.add("saved before", store.save_photo(&saved, None).unwrap_err());
    let change = |colour| PaintChange {
        measured_colour: Some(Some(Colour::Rgb(colour))),
        ..Default::default()
    };
    for colour in [[200, 20, 20], [5, 5, 5]] {
        store.update(&vallejo("72.050"), change(colour)).unwrap();
        let readings = store.readings().unwrap();
        let message = readings[0].readings[0].message.as_ref().unwrap();
        texts.add(&format!("saved reading {colour:?}"), message);
    }
    for (photo, paint) in [("nothing", None), ("card.png", Some("72.008"))] {
        let paint = paint.map(vallejo);
        let removed = store.remove_readings(photo, paint.as_ref());
        texts.add(&format!("remove from {photo}"), removed.unwrap_err());
    }
}

fn shelf(texts: &mut Texts, dir: &Path) {
    let store = store_in(&dir.join("shelf"));
    let nothing = store.update(&vallejo("72.021"), PaintChange::default());
    texts.add("nothing to change", nothing.unwrap_err());
    let own = PaintChange {
        owned: Some(true),
        ..Default::default()
    };
    texts.add(
        "unknown paint",
        store.update(&vallejo("99.999"), own).unwrap_err(),
    );
    let added = store.add(vec![NewPaint::default()]).unwrap();
    texts.add("missing details", serde_json::to_string(&added).unwrap());
    for name in ["shelf.json", "swatches.json"] {
        fs::create_dir_all(dir.join("shelf")).unwrap();
        fs::write(dir.join("shelf").join(name), "{").unwrap();
        texts.add(&format!("damaged {name}"), store.paints().unwrap_err());
        fs::remove_file(dir.join("shelf").join(name)).unwrap();
    }
}

fn projects(texts: &mut Texts) {
    let knight = Knight::new();
    let stored = knight.save();
    let kinds: BTreeSet<_> = files(&knight).into_iter().collect();
    for (name, damage) in kinds.iter().zip([true, false]) {
        let file = knight.projects().join(name);
        if damage {
            fs::write(file, b"other").unwrap();
        } else {
            fs::remove_file(file).unwrap();
        }
    }
    let view = stored.project.view(
        &KubelkaMunk,
        &Shelf::new(&knight.paints),
        &stored.open_pictures(),
    );
    for picture in &view.pictures {
        let problem = picture.problem.as_ref().unwrap().to_string();
        let folder = knight.projects().display().to_string();
        texts.add(
            &format!("copy of {}", picture.label),
            problem.replace(&folder, "PROJECTS"),
        );
    }
    let old = stored.check_revision("old").unwrap_err();
    texts.add("old revision", old);
    for name in ["dragon", "Knight"] {
        let result = knight.save_as(name, &knight.simple());
        if let Err(problem) = result {
            let revision = &stored.revision;
            texts.add(
                &format!("save {name}"),
                problem.to_string().replace(revision, "REVISION"),
            );
        }
    }
    for name in ["elf", "n"] {
        let found = knight.store.find(name).unwrap_err();
        // The newest project comes first, and both may be saved within one second.
        let found = found.to_string();
        let found = found.replace(r#""dragon", "Knight""#, r#""Knight", "dragon""#);
        texts.add(&format!("find {name}"), found);
    }
}

fn files(knight: &Knight) -> Vec<String> {
    let folders = common::knight::files_in(&knight.projects());
    let folder = format!("{}/pictures", folders[0]);
    let names = common::knight::files_in(&knight.projects().join(&folder));
    names.iter().map(|n| format!("{folder}/{n}")).collect()
}

#[test]
fn texts_are_the_same_as_before() {
    let dir = tempfile::tempdir().unwrap();
    let mut texts = Texts::default();
    measuring(&mut texts, dir.path());
    shelf(&mut texts, dir.path());
    projects(&mut texts);
    let today = jiff::ZonedDateTime::now().date().to_string();
    let texts = texts
        .0
        .replace(&dir.path().display().to_string(), "DIR")
        .replace(&today, "TODAY");
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/messages.txt");
    if std::env::var_os("UPDATE_MESSAGES").is_some() {
        fs::write(&file, &texts).unwrap();
    }
    assert_eq!(texts, fs::read_to_string(&file).unwrap());
}
