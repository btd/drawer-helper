use std::{collections::BTreeSet, fs, io};

use fluent_bundle::FluentResource;
use paint_core::{
    catalogue::ProductType,
    colour::{Difference, Direction, Strength},
    measure::TileWarning,
    message::*,
    model::Side,
    photo::Area,
    plan::Step,
    project::ShelfChange,
    projects::DataError,
};
use paint_desktop::words::{ARTIFICIAL, LANGUAGES, Language, Words, choose, language};

const EN: &str = include_str!("../texts/en.ftl");

fn all() -> [Words; 3] {
    [&LANGUAGES[0], &LANGUAGES[1], &ARTIFICIAL].map(Words::new)
}

fn text_of(language: &Language) -> String {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/texts");
    fs::read_to_string(format!("{folder}/{}.ftl", language.code)).unwrap()
}

/// Each key with its variables.
fn keys(texts: &str) -> Vec<(String, BTreeSet<String>)> {
    let mut keys: Vec<(String, BTreeSet<String>)> = Vec::new();
    for line in texts.lines() {
        let starts = line.chars().next().is_some_and(char::is_alphabetic);
        if starts && let Some((key, _)) = line.split_once(" =") {
            keys.push((key.to_owned(), BTreeSet::new()));
        }
        for part in line.split('$').skip(1) {
            let end = part.find(|c: char| !c.is_alphanumeric()).unwrap();
            keys.last_mut().unwrap().1.insert(part[..end].to_owned());
        }
    }
    keys.sort();
    keys
}

#[test]
fn all_languages_have_the_same_keys_and_variables() {
    let english = keys(EN);
    let names: BTreeSet<_> = english.iter().map(|(k, _)| k).collect();
    assert_eq!(names.len(), english.len(), "a key is there twice");
    for language in &LANGUAGES {
        let texts = text_of(language);
        assert!(FluentResource::try_new(texts.clone()).is_ok());
        assert_eq!(keys(&texts), english, "{}", language.code);
    }
}

#[test]
fn every_key_is_used_and_every_used_key_exists() {
    let mut code = String::new();
    let src = concat!(env!("CARGO_MANIFEST_DIR"), "/src");
    for folder in [
        src.to_owned(),
        format!("{src}/look"),
        format!("{src}/views"),
    ] {
        for file in fs::read_dir(folder).unwrap() {
            let path = file.unwrap().path();
            if path.extension().is_some_and(|e| e == "rs") {
                code += &fs::read_to_string(path).unwrap();
            }
        }
    }
    let english = keys(EN);
    for (key, _) in &english {
        assert!(code.contains(&format!("\"{key}\"")), "{key} is not used");
    }
    for call in ["words.get(", "words.with(", "words.count(", ".say("] {
        for part in code.split(call).skip(1) {
            let Some(rest) = part.trim_start().strip_prefix('"') else {
                continue;
            };
            let key = rest.split('"').next().unwrap();
            assert!(english.iter().any(|(k, _)| k == key), "{key} has no text");
        }
    }
}

#[test]
fn the_views_contain_no_text() {
    let views = concat!(env!("CARGO_MANIFEST_DIR"), "/src/views");
    for file in fs::read_dir(views).unwrap() {
        let path = file.unwrap().path();
        let code = fs::read_to_string(&path).unwrap();
        for line in code.lines().filter(|l| !l.trim_start().starts_with("//")) {
            for literal in line.split('"').skip(1).step_by(2) {
                let plain = |c: char| {
                    c.is_ascii_lowercase() || c.is_ascii_digit() || "-_{}:.# ·".contains(c)
                };
                let is_key = literal.chars().all(plain);
                let sentence = literal
                    .split(' ')
                    .filter(|w| w.chars().any(char::is_alphabetic))
                    .count()
                    > 1;
                assert!(is_key && !sentence, "{}: {literal}", path.display());
            }
        }
    }
}

#[test]
fn each_step_says_in_a_few_words_how_to_paint_it() {
    let [english, russian, _] = all();
    for step in Step::ALL {
        for is_first in [true, false] {
            assert_eq!(english.how(step, is_first), step.how(is_first));
            for words in [&english, &russian] {
                let text = words.how(step, is_first);
                assert!(text.split_whitespace().count() <= 12, "{text}");
            }
        }
        assert_eq!(english.step(step), step.title());
    }
}

#[test]
fn plurals_have_all_forms() {
    let [english, russian, _] = all();
    let forms = |words: &Words| [1, 2, 5, 11, 21, 22].map(|n| words.count("drops", n));
    assert_eq!(
        forms(&english),
        ["drop", "drops", "drops", "drops", "drops", "drops"]
    );
    assert_eq!(
        forms(&russian),
        ["капля", "капли", "капель", "капель", "капля", "капли"]
    );
}

#[test]
fn dates_follow_the_language() {
    let [english, russian, _] = all();
    assert_eq!(english.date("2026-12-29"), "December 29, 2026");
    assert_eq!(russian.date("2026-12-29"), "29 декабря 2026");
    assert_eq!(russian.date("2026-01-05T10:00:00Z"), "5 января 2026");
    assert_eq!(english.date("some day"), "some day");
}

#[test]
fn a_missing_text_appears_in_english() {
    let words = Words::with_texts(&LANGUAGES[1], "projects = Проекты\n");
    assert_eq!(words.get("projects"), "Проекты");
    assert_eq!(words.get("loading"), "Loading…");
}

#[test]
fn the_language_is_the_chosen_one_or_that_of_the_system() {
    let code = |chosen, system| choose(chosen, system).code;
    assert_eq!(code(None, Some("ru-RU")), "ru");
    assert_eq!(code(None, Some("ru_RU.UTF-8")), "ru");
    assert_eq!(code(None, Some("de-DE")), "en");
    assert_eq!(code(None, None), "en");
    assert_eq!(code(Some("en"), Some("ru-RU")), "en");
    assert_eq!(code(Some("xx"), Some("ru-RU")), "ru");
    assert!(language("en-XA").is_some());
}

#[test]
fn the_artificial_language_marks_and_lengthens() {
    let [english, _, artificial] = all();
    let (short, long) = (english.get("projects"), artificial.get("projects"));
    assert!(long.starts_with('⟦') && long.ends_with('⟧') && long.contains(&short));
    assert!(long.chars().count() * 5 >= short.chars().count() * 7);
}

#[test]
fn every_value_of_the_core_has_a_text() {
    let area = Area([0.0, 0.0, 0.1, 0.1]);
    let (file, detail) = (|| "a.png".to_owned(), || "why".to_owned());
    let small = || AreaProblem::TooSmall {
        area,
        width: 1,
        height: 1,
    };
    let several = || NoMatch::Several {
        wanted: "black".into(),
        paints: vec!["one".into(), "two".into()],
    };
    let unknown = || NoMatch::Unknown {
        wanted: "x".into(),
        closest: Vec::new(),
    };
    let pictures = [
        PictureProblem::NotOpened {
            file: file(),
            detail: detail(),
            linux_path: false,
        },
        PictureProblem::NotOpened {
            file: file(),
            detail: detail(),
            linux_path: true,
        },
        PictureProblem::Unsupported { file: file() },
        PictureProblem::Unreadable {
            file: file(),
            detail: detail(),
        },
        PictureProblem::CopyChanged { file: file() },
        PictureProblem::CopyMissing {
            file: file(),
            detail: detail(),
        },
        PictureProblem::Skipped,
    ];
    let references = [
        ReferenceProblem::Area(AreaProblem::Invalid(area)),
        ReferenceProblem::Area(small()),
        ReferenceProblem::NoMatch(several()),
        ReferenceProblem::OverexposedInPhoto,
        ReferenceProblem::DarkInPhoto,
        ReferenceProblem::NoColour,
        ReferenceProblem::NotNeutral(9.0),
        ReferenceProblem::TooDark,
        ReferenceProblem::Input("give it"),
    ];
    let tiles = [
        TileProblem::Area(small()),
        TileProblem::Overexposed,
        TileProblem::TooDark,
        TileProblem::IsReference,
        TileProblem::NoMatch(unknown()),
        TileProblem::Mix(MixProblem::NoColour("Grey".into())),
        TileProblem::Mix(MixProblem::Drops),
    ];
    let warnings = [
        MeasureWarning::OtherProfile,
        MeasureWarning::ChartReference("Grey".into()),
        MeasureWarning::EstimatedReference("paper".into()),
        MeasureWarning::UnevenLight,
        MeasureWarning::OneReference,
        MeasureWarning::Drift {
            direction: Direction::Bluer,
            moved: 13,
            paints: 18,
            reference: "Grey".into(),
        },
    ];
    let source = || io::Error::other("why");
    let requests = [
        Problem::Picture(pictures[2].clone()),
        Problem::Reference {
            number: 1,
            name: None,
            problem: ReferenceProblem::TooDark,
        },
        Problem::NoMatch(several()),
        Problem::Sheet(SheetProblem::NoSheet),
        Problem::Sheet(SheetProblem::CornerMissing),
        Problem::Sheet(SheetProblem::SeveralSheets),
        Problem::Sheet(SheetProblem::NewerSheet),
        Problem::Sheet(SheetProblem::Unreadable),
        Problem::Sheet(SheetProblem::NoPrimer),
        Problem::NoTileMeasured("why".into()),
        Problem::NothingToSave("why".into()),
        Problem::ProjectChanged("Knight".into()),
        Problem::PhotoChanged("card.jpg".into()),
        Problem::Call("why".into()),
    ];
    let mut errors = vec![
        DataError::Invalid {
            file: file(),
            problem: detail(),
        },
        DataError::Read {
            file: file(),
            source: source(),
        },
        DataError::Changed { file: file() },
        DataError::Save {
            file: file(),
            content: "shelf is",
            source: source(),
        },
        DataError::Save {
            file: file(),
            content: "shelf is",
            source: io::ErrorKind::WouldBlock.into(),
        },
    ];
    errors.extend(requests.map(DataError::Request));
    let missing = [
        Missing::Vendor,
        Missing::Code,
        Missing::Name,
        Missing::ProductType,
        Missing::ChartColour,
    ];

    let texts = |words: &Words| {
        let mut texts: Vec<String> = Step::ALL.map(|s| words.step(s)).to_vec();
        texts.extend(ProductType::ALL.map(|t| words.product_type(t)));
        for direction in Direction::ALL {
            for strength in [Strength::Slightly, Strength::Plain, Strength::Much] {
                texts.push(words.difference(&Difference(vec![(strength, direction)])));
            }
        }
        let changes = [
            (ShelfChange::PaintMissing(Vec::new()), false),
            (ShelfChange::ColourMoved(3.0), false),
        ];
        texts.extend(changes.map(|(c, used)| words.shelf_change(&c, used)));
        texts.extend(pictures.iter().map(|p| words.picture_problem(p).text));
        texts.extend(errors.iter().map(|e| words.data_error(e).text));
        texts.extend(
            references
                .iter()
                .map(|r| words.reference_problem("Grey", r)),
        );
        texts.extend(tiles.iter().map(|t| words.tile_problem(t)));
        texts.extend(warnings.iter().map(|w| words.measure_warning(w)));
        let own = [TileWarning::Uneven, TileWarning::SpecialFinish];
        texts.extend(own.map(|w| words.tile_warning(w)));
        texts.extend(missing.map(|m| words.missing(m)));
        texts
    };
    let [english, russian, artificial] = all();
    for (english, russian) in texts(&english).into_iter().zip(texts(&russian)) {
        assert!(!russian.is_empty() && russian != english, "{english}");
        assert!(
            !russian.contains('{') && !russian.contains("—  "),
            "{russian}"
        );
    }
    assert!(texts(&artificial).iter().all(|t| t.starts_with('⟦')));
    let shown = english.data_error(&errors[0]);
    assert!(shown.text.contains("a.png") && shown.detail.as_deref() == Some("why"));
}

#[test]
fn differences_are_joined() {
    let [english, russian, _] = all();
    let three = Difference(vec![
        (Strength::Much, Direction::Darker),
        (Strength::Plain, Direction::Duller),
        (Strength::Slightly, Direction::Bluer),
    ]);
    assert_eq!(
        english.difference(&three),
        "much darker, duller and slightly bluer"
    );
    assert_eq!(
        russian.difference(&three),
        "намного темнее, тусклее и немного синее"
    );
}

#[test]
fn everything_about_models_has_a_text() {
    let detail = || "why".to_owned();
    let stl = [
        StlProblem::NotOpened(detail()),
        StlProblem::Empty,
        StlProblem::NotStl,
        StlProblem::CutOff,
        StlProblem::NotNumbers,
    ];
    let unread = stl.clone().map(|problem| Unread {
        file: "arm.stl".into(),
        problem,
    });
    let folder = || "/models/vader".to_owned();
    let none = |kinds: &[&str], below: &[(&str, usize)]| ModelProblem::NoStl {
        folder: folder(),
        kinds: kinds.iter().map(|k| (*k).to_owned()).collect(),
        below: below.iter().map(|(n, c)| ((*n).to_owned(), *c)).collect(),
    };
    let problems = [
        ModelProblem::Folder {
            folder: folder(),
            detail: detail(),
            other: None,
        },
        ModelProblem::NotFullPath("vader".into()),
        none(&[], &[]),
        none(&["3mf", "lys"], &[]),
        none(&["3mf"], &[("STL", 24)]),
        ModelProblem::UnknownFile {
            file: "arm.stl".into(),
            known: vec!["leg.stl".into()],
        },
        ModelProblem::TooLarge {
            bytes: 4_200_000_000,
            triangles: 84_000_000,
        },
        ModelProblem::NothingReadable(unread.to_vec()),
        ModelProblem::AllHidden,
    ];
    for words in all() {
        let sides: BTreeSet<_> = Side::ALL.iter().map(|s| words.side(*s)).collect();
        assert_eq!(sides.len(), Side::ALL.len());
        let mut texts: Vec<_> = stl.iter().map(|p| words.stl_problem(p).text).collect();
        for problem in &problems {
            let told = words.model_problem(problem);
            texts.push(format!("{} {}", told.text, told.detail.unwrap_or_default()));
        }
        for text in &texts {
            assert!(!text.contains("{$") && !text.contains("{ $"), "{text}");
        }
        assert!(texts[8].contains(".3mf"), "{}", texts[8]);
        assert!(
            texts[11].contains("4.2") || texts[11].contains("4,2"),
            "{}",
            texts[11]
        );
    }
}
