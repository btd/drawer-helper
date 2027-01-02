//! The swatch sheet to print, and finding it in a photo.

mod common;

use common::{
    photo_of::{self, GREY_PRIMER, PRIMED, Painted, Shot, cell_of, take},
    *,
};
use std::sync::Arc;

use paint_core::{
    advice::Ingredient,
    catalogue::{PaintRef, ResolvedPaint, built_in},
    colour::{Colour, delta_e},
    measure::{BoxRef, MeasureRequest, Measurement, Outcome, Tile},
    message::{MeasureWarning, SheetProblem, TileProblem},
    photo::Picture,
    project::OwnIngredient,
    projects::ProjectStore,
    sheet::{
        Content, MOST, SheetRequest, SwatchSheet,
        code::{self, CodeProblem, Printed},
        find,
        found::{BoxState, FoundBox, FoundSheet},
    },
    shelf::{NewPaint, PaintChange, ShelfStore},
    swatches::{PaintId, Part},
};
use qrcodegen::{QrCode, QrCodeEcc};

const GREY: &str = "74.601";

fn id(vendor: &str, code: &str) -> PaintId {
    PaintId {
        vendor: vendor.into(),
        code: code.into(),
    }
}

fn game_color(from: usize, count: usize) -> Vec<PaintId> {
    let paints = built_in().iter().filter(|p| p.code.starts_with("72."));
    let paints = paints.map(|p| id(&p.vendor, &p.code));
    paints.skip(from).take(count).collect()
}

fn is_same(read: &[PaintId], written: &[PaintId]) {
    assert_eq!(read.len(), written.len());
    for (a, b) in read.iter().zip(written) {
        assert!(a.vendor.eq_ignore_ascii_case(&b.vendor), "{a:?} {b:?}");
        assert!(a.code.eq_ignore_ascii_case(&b.code), "{a:?} {b:?}");
    }
}

/// A page with these, the primer first.
fn printed(paints: &[PaintId]) -> Printed {
    Printed {
        primer: paints[0].clone(),
        paints: paints[1..].to_vec(),
        mixes: Vec::new(),
    }
}

fn part(paint: &PaintId, drops: u8) -> Part {
    Part {
        vendor: paint.vendor.clone(),
        code: paint.code.clone(),
        drops,
    }
}

fn is_same_page(read: &Printed, written: &Printed) {
    let all = |page: &Printed| {
        let of_mixes = page.mixes.iter().flatten().map(|p| id(&p.vendor, &p.code));
        let paints = [&page.primer].into_iter().chain(&page.paints).cloned();
        paints.chain(of_mixes).collect::<Vec<_>>()
    };
    is_same(&all(read), &all(written));
    let drops = |page: &Printed| -> Vec<Vec<u8>> {
        let mixes = page.mixes.iter();
        mixes.map(|m| m.iter().map(|p| p.drops).collect()).collect()
    };
    assert_eq!(drops(read), drops(written));
    assert_eq!(read.paints.len(), written.paints.len());
}

fn comes_back(page: &Printed) {
    is_same_page(&code::read(&code::write(page)).unwrap(), page);
}

#[test]
fn every_paint_can_be_written_and_read() {
    let mut paints: Vec<_> = built_in().iter().map(|p| id(&p.vendor, &p.code)).collect();
    let mut random = Random::new(1);
    for _ in 0..20 {
        for at in (1..paints.len()).rev() {
            paints.swap(at, (random.unit() * at as f64) as usize);
        }
        for page in paints.chunks(MOST + 1) {
            comes_back(&printed(page));
        }
    }
}

#[test]
fn the_text_is_short() {
    let paints = [id("Vallejo", GREY)].into_iter().chain(game_color(0, 32));
    let text = code::write(&printed(&paints.collect::<Vec<_>>()));
    assert!(text.starts_with("PH1:VALLEJO:74.601+"));
    assert!(text.len() <= 149, "{} {text}", text.len());
    let paints = [id("A", "72.019"), id("A", "72.051"), id("B", "WP1")];
    let text = code::write(&printed(&paints));
    assert_eq!(text, "PH1:A:72.019+51:B:WP1");
}

#[test]
fn odd_makers_and_codes_survive() {
    let paints = [
        id("Моя: краска +1", "10%"),
        id("Моя: краска +1", "*7"),
        id("Моя: краска +1", "7"),
        id("Моя: краска +1", "a:b+c"),
        id("Моя: краска +1", "é"),
        id("Моя: краска +1", "è"),
        id("Other", "è"),
    ];
    comes_back(&printed(&paints));
    let parts = [(0, 1), (3, 2), (6, 3)].map(|(at, drops)| part(&paints[at], drops));
    comes_back(&Printed {
        mixes: vec![parts.to_vec()],
        ..printed(&paints[..2])
    });
}

#[test]
fn mixes_can_be_written_and_read() {
    let all = game_color(0, 60);
    let mut random = Random::new(2);
    let mut up_to = |most: usize| (random.unit() * most as f64) as usize;
    for _ in 0..300 {
        let paints = up_to(MOST);
        let mixes = (0..1 + up_to(MOST - paints)).map(|_| {
            let first = up_to(all.len());
            let parts = (0..2 + up_to(2)).map(|n| {
                let paint = &all[(first + n * 7) % all.len()];
                part(paint, 1 + up_to(2) as u8)
            });
            parts.collect()
        });
        let mixes = mixes.collect();
        comes_back(&Printed {
            mixes,
            ..printed(&game_color(up_to(20), paints + 1))
        });
    }
}

#[test]
fn the_text_of_mixes_is_short() {
    let [primer, night, white, blue] =
        [GREY, "72.019", "72.001", "72.021"].map(|code| id("Vallejo", code));
    let page = Printed {
        mixes: vec![
            vec![part(&blue, 2), part(&white, 1)],
            vec![part(&night, 1), part(&blue, 1)],
        ],
        ..printed(&[primer, night, white])
    };
    let text = code::write(&page);
    assert_eq!(text, "PH2:2/2-3.1-2/1-1.1-3:VALLEJO:74.601+2.019+01+21");
}

#[test]
fn other_codes_are_told_apart() {
    for other in ["https://example.com", "", "PHONE:1", "PH:1", "WIFI:S:x"] {
        assert_eq!(code::read(other), Err(CodeProblem::Other), "{other}");
    }
    assert_eq!(code::read("PH3:what:ever"), Err(CodeProblem::Newer));
    for damaged in [
        "PH1:",
        "PH1:VALLEJO",
        "PH1:VALLEJO:",
        "PH1:A:1+",
        "PH1:A:%4",
        "PH1:A:%é",
        "PH2:what:ever",
        "PH2:0:A:1+2+3",
        "PH2:3/1-1.1-2:A:1+2+3",
        "PH2:0/1-1.1-3:A:1+2+3",
        "PH2:0/1-1.1-1:A:1+2+3",
        "PH2:0/0-1.1-2:A:1+2+3",
        "PH2:0/4-1.3-2:A:1+2+3",
        "PH2:0/1-1:A:1+2+3",
        "PH2:0/1-1.1-2.1-3.1-4:A:1+2+3+4+5",
        "PH2:0/1-1.1-2",
        "PH2:0/:A:1+2+3",
    ] {
        assert_eq!(code::read(damaged), Err(CodeProblem::Damaged), "{damaged}");
    }
}

// What is on a sheet

struct Desk {
    _dir: tempfile::TempDir,
    store: ShelfStore,
    projects: ProjectStore,
}

fn desk(codes: &[&str]) -> Desk {
    let dir = tempfile::tempdir().unwrap();
    let store = store_in(dir.path());
    let new = |code: &&str| NewPaint {
        paint: PaintRef {
            code: Some((*code).into()),
            ..Default::default()
        },
        ..Default::default()
    };
    store.add(codes.iter().map(new).collect()).unwrap();
    Desk {
        projects: ProjectStore::new(dir.path()),
        store,
        _dir: dir,
    }
}

impl Desk {
    fn sheet(&self, paints: &[&str], primer: Option<&str>) -> Result<SwatchSheet, String> {
        let request = SheetRequest {
            paints: (!paints.is_empty()).then(|| paints.iter().map(|c| vallejo(c)).collect()),
            primer: primer.map(vallejo),
            ..Default::default()
        };
        let sheet = self.store.sheet(&request, &self.projects);
        sheet.map_err(|e| e.to_string())
    }
}

impl Desk {
    fn with_mixes(&self, paints: &[&str], mixes: &[&[(&str, f64)]]) -> Result<SwatchSheet, String> {
        let request = SheetRequest {
            paints: (!paints.is_empty()).then(|| paints.iter().map(|c| vallejo(c)).collect()),
            mixes: mixes.iter().map(|m| own_mix(m)).collect(),
            ..Default::default()
        };
        let sheet = self.store.sheet(&request, &self.projects);
        sheet.map_err(|e| e.to_string())
    }
}

fn own_mix(mix: &[(&str, f64)]) -> Vec<OwnIngredient> {
    let part = |(code, drops): &(&str, f64)| OwnIngredient {
        paint: vallejo(code),
        drops: *drops,
    };
    mix.iter().map(part).collect()
}

#[test]
fn a_sheet_with_only_mixes_gets_their_paints() {
    let desk = desk(&["72.021", "72.001", "72.019", "72.051", GREY]);
    let mixes: [&[(&str, f64)]; 2] = [
        &[("72.021", 2.0), ("72.001", 1.0)],
        &[("72.019", 1.0), ("72.001", 1.0)],
    ];
    let sheet = desk.with_mixes(&[], &mixes).unwrap();
    assert_eq!(codes(&sheet.paints), ["72.021", "72.001", "72.019"]);
    let added: Vec<_> = sheet.added.iter().map(|p| p.code.as_str()).collect();
    assert_eq!(added, codes(&sheet.paints));
    assert_eq!(sheet.mixes.len(), 2);
    assert!(sheet.not_measured().is_empty());
    assert!(sheet.note.contains("do not thin"), "{}", sheet.note);

    // With paints, only what was asked for.
    let sheet = desk.with_mixes(&["72.051", "72.001"], &mixes).unwrap();
    assert_eq!(codes(&sheet.paints), ["72.051", "72.001"]);
    assert!(sheet.added.is_empty());
    let missing: Vec<_> = sheet
        .not_measured()
        .iter()
        .map(|p| p.code.as_str())
        .collect();
    assert_eq!(missing, ["72.021", "72.019"]);

    // An empty list of paints adds nothing.
    let alone = SheetRequest {
        paints: Some(Vec::new()),
        mixes: vec![own_mix(mixes[0])],
        ..Default::default()
    };
    let sheet = desk.store.sheet(&alone, &desk.projects).unwrap();
    assert!(sheet.paints.is_empty() && sheet.added.is_empty());

    // A measured paint needs no box.
    let change = PaintChange {
        measured_colour: Some(Some(Colour::Hex("#203080".into()))),
        ..Default::default()
    };
    desk.store.update(&vallejo("72.021"), change).unwrap();
    let sheet = desk.with_mixes(&[], &mixes[..1]).unwrap();
    assert_eq!(codes(&sheet.paints), ["72.001"]);
}

#[test]
fn wrong_mixes_are_named() {
    let desk = desk(&["72.021", "72.001", "73.201", GREY]);
    let problem = |mixes: &[&[(&str, f64)]]| desk.with_mixes(&[], mixes).unwrap_err();
    let not_owned = problem(&[&[("72.021", 1.0), ("72.019", 1.0)]]);
    assert!(not_owned.contains("Night Blue is not owned"), "{not_owned}");
    let twice = problem(&[
        &[("72.021", 1.0), ("72.001", 1.0)],
        &[("72.001", 2.0), ("72.021", 2.0)],
    ]);
    assert!(twice.contains("is given twice"), "{twice}");
    let wash = problem(&[&[("72.021", 1.0), ("73.201", 1.0)]]);
    assert!(wash.contains("cannot be mixed"), "{wash}");
    let drops = problem(&[&[("72.021", 5.0), ("72.001", 2.0)]]);
    assert!(drops.contains("at most 6"), "{drops}");
    let one = problem(&[&[("72.021", 1.0)]]);
    assert!(one.contains("at least 2 paints"), "{one}");
}

fn codes(paints: &[ResolvedPaint]) -> Vec<&str> {
    paints.iter().map(|p| p.code.as_str()).collect()
}

#[test]
fn a_sheet_has_the_named_paints_in_their_order() {
    let desk = desk(&["72.051", "72.001", "72.019", GREY]);
    let sheet = desk.sheet(&["72.019", "72.001"], None).unwrap();
    assert_eq!(codes(&sheet.paints), ["72.019", "72.001"]);
    assert_eq!(sheet.primer.code, GREY);
    assert!(sheet.note.starts_with("Paint each box"));
}

#[test]
fn wrong_paints_are_named() {
    let desk = desk(&["72.051", "72.001", GREY]);
    let problem = |paints: &[&str]| desk.sheet(paints, None).unwrap_err();
    assert!(problem(&["72.019"]).contains("Night Blue is not owned"));
    assert!(problem(&["72.051", "72.001", "72.051"]).contains("Black is given twice"));
    assert!(problem(&["99.999"]).contains("no paint matches"));
    assert!(problem(&[GREY]).contains("is the primer"));
    assert!(problem(&[]).contains("Name the paints"));
    let request = SheetRequest {
        paints: Some(vec![vallejo("72.051")]),
        note: Some("long ".repeat(200)),
        ..Default::default()
    };
    let problem = desk.store.sheet(&request, &desk.projects).unwrap_err();
    assert!(problem.to_string().contains("too long"));
}

#[test]
fn only_a_grey_paint_shows_the_light() {
    let own = desk(&["72.051", "74.600", "74.602"]);
    let problem = own.sheet(&["72.051"], None).unwrap_err();
    assert!(
        problem.contains("needs an owned neutral grey primer"),
        "{problem}"
    );
    assert!(problem.contains("White is too light"), "{problem}");
    assert!(problem.contains("Black is too dark"), "{problem}");
    let problem = own.sheet(&["72.051"], Some("74.600")).unwrap_err();
    assert!(problem.contains("too light"), "{problem}");
    let blue = desk(&["72.021", "72.051", GREY]);
    let problem = blue.sheet(&["72.051"], Some("72.021")).unwrap_err();
    assert!(problem.contains("not neutral"), "{problem}");
    let night = desk(&["72.019", "72.051", GREY]);
    let problem = night.sheet(&["72.051"], Some("72.019")).unwrap_err();
    assert!(problem.contains("too dark"), "{problem}");
    let gun = desk(&["72.054", "72.051", GREY]);
    let problem = gun.sheet(&["72.051"], Some("72.054")).unwrap_err();
    assert!(problem.contains("not a matt paint"), "{problem}");
}

#[test]
fn the_primer_of_the_last_photo_is_proposed() {
    let desk = desk(&["72.021", "72.019", "72.050", GREY]);
    let (fitting, proposed) = desk.store.sheet_primers().unwrap();
    assert_eq!(codes(&fitting), [GREY, "72.050"]);
    assert_eq!(proposed.unwrap().code, GREY);
    let card = Card::new()
        .patch(cell(0, 0), [130; 3])
        .patch(cell(1, 1), [20, 40, 120]);
    let dir = tempfile::tempdir().unwrap();
    let photo = card.save(dir.path(), "card.png");
    let references = vec![paint_reference(cell(0, 0), "72.050")];
    let tiles = vec![tile(cell(1, 1), "72.021")];
    let request = request(&photo, references, tiles);
    desk.store.save_photo(&request, None).unwrap();
    let (_, proposed) = desk.store.sheet_primers().unwrap();
    assert_eq!(proposed.unwrap().code, "72.050");
}

// The page

fn sheet_of(paints: usize) -> SwatchSheet {
    let all = game_color(0, paints);
    let mut codes: Vec<_> = all.iter().map(|p| p.code.as_str()).collect();
    codes.push(GREY);
    let own = desk(&codes);
    own.sheet(&codes[..paints], None).unwrap()
}

fn read_page(page: &image::GrayImage) -> Printed {
    let (width, height) = page.dimensions();
    let mut picture =
        rqrr::PreparedImage::prepare_from_greyscale(width as usize, height as usize, |x, y| {
            page.get_pixel(x as u32, y as u32).0[0]
        });
    let codes = picture.detect_grids();
    assert_eq!(codes.len(), 1);
    code::read(&codes[0].decode().unwrap().1).unwrap()
}

#[test]
fn each_page_says_what_is_on_it() {
    let sheet = sheet_of(33);
    assert_eq!(sheet.pages(), 2);
    let paints: Vec<_> = sheet.paints.iter().map(PaintId::of).collect();
    for (number, own) in paints.chunks(MOST).enumerate() {
        let read = read_page(&sheet.page(number).unwrap());
        assert!(read.primer.code == GREY);
        is_same(&read.paints, own);
    }
}

#[test]
fn nothing_is_printed_in_a_box() {
    let page = sheet_of(32).page(0).unwrap();
    let dots = |mm: f64| (mm / 25.4 * 300.0) as u32;
    let white = |x: f64, y: f64, side: f64| {
        let inside = |from: f64| dots(from + 0.5)..dots(from + side - 0.5);
        inside(y).all(|py| inside(x).all(|px| page.get_pixel(px, py).0[0] == 255))
    };
    for row in 0..6 {
        for column in 0..6 {
            let (x, y) = (
                13.8 + f64::from(column) * 31.68,
                54.0 + f64::from(row) * 39.0,
            );
            assert!(white(x, y, 24.0), "{column} {row}");
            assert!(!white(x, y + 24.0, 12.0), "no name at {column} {row}");
        }
    }
}

#[test]
fn a_sheet_without_paints_can_be_looked_at() {
    let sheet = SwatchSheet {
        paints: Vec::new(),
        ..sheet_of(1)
    };
    assert_eq!(sheet.pages(), 1);
    assert!(read_page(&sheet.page(0).unwrap()).paints.is_empty());
}

/// Mixes of three different paints.
fn mixes_of_three(store: &ShelfStore, count: usize) -> Vec<Vec<Ingredient>> {
    let all = game_color(0, 96);
    let paints = store.paints().unwrap();
    let mixable = |p: &PaintId| (paints.iter()).any(|own| own.code == p.code && own.mixable);
    let all: Vec<_> = all.into_iter().filter(mixable).collect();
    let mix = |n: usize| {
        let code = |k: usize| all[(n * 3 + k) % all.len()].code.clone();
        let codes = [code(0), code(1), code(2)];
        ingredients(store, &[(&codes[0], 2), (&codes[1], 1), (&codes[2], 3)])
    };
    (0..count).map(mix).collect()
}

#[test]
fn mixes_come_after_the_paints_on_the_pages() {
    let own = sheet_of(30);
    let desk = desk(&[]);
    let sheet = SwatchSheet {
        mixes: mixes_of_three(&desk.store, 5),
        ..own
    };
    assert_eq!(sheet.pages(), 2);
    let pages = [0, 1].map(|page| read_page(&sheet.page(page).unwrap()));
    let boxes = pages.each_ref().map(|p| (p.paints.len(), p.mixes.len()));
    assert_eq!(boxes, [(30, 2), (0, 3)]);
    let written: Vec<Vec<Part>> = (sheet.mixes.iter())
        .map(|m| m.iter().map(Part::of).collect())
        .collect();
    let read: Vec<_> = pages.into_iter().flat_map(|p| p.mixes).collect();
    let drops = |all: &[Vec<Part>]| -> Vec<Vec<(String, u8)>> {
        let mix = |m: &Vec<Part>| m.iter().map(|p| (p.code.clone(), p.drops)).collect();
        all.iter().map(mix).collect()
    };
    assert_eq!(drops(&read), drops(&written));
}

#[test]
fn the_longest_names_of_mixes_stay_in_their_place() {
    let desk = desk(&[]);
    let mut paints = desk.store.paints().unwrap();
    paints.retain(|p| p.mixable);
    paints.sort_by_key(|p| std::cmp::Reverse(p.name.chars().count()));
    let long: Vec<_> = paints.iter().take(3).collect();
    let mix = long.iter().map(|p| Ingredient {
        paint: (*p).clone(),
        drops: 2,
    });
    let mix: Vec<_> = mix.collect();
    let sheet = SwatchSheet {
        paints: Vec::new(),
        mixes: vec![mix; MOST],
        ..sheet_of(1)
    };
    let page = sheet.page(0).unwrap();
    let dots = |mm: f64| (mm / 25.4 * 300.0) as u32;
    let is_white = |x: f64, y: f64, wide: f64, high: f64| {
        let mut rows = dots(y)..dots(y + high);
        rows.all(|py| (dots(x)..dots(x + wide)).all(|px| page.get_pixel(px, py).0[0] == 255))
    };
    for row in 0..6 {
        let top = 54.0 + f64::from(row) * 39.0;
        for column in 0..6 {
            let left = 13.8 + f64::from(column) * 31.68;
            assert!(
                is_white(left + 0.5, top + 0.5, 23.0, 23.0),
                "{column} {row}"
            );
            // Between the texts of two boxes.
            assert!(
                column == 0 || is_white(left - 3.94, top + 24.5, 0.2, 14.0),
                "{column} {row}"
            );
        }
        assert!(is_white(12.0, top + 38.3, 184.0, 0.4), "{row}");
    }
}

// The file

fn find(bytes: &[u8], text: &str) -> Vec<usize> {
    let own = bytes.windows(text.len()).enumerate();
    own.filter(|(_, w)| *w == text.as_bytes())
        .map(|(at, _)| at)
        .collect()
}

#[test]
fn the_file_holds_the_pages() {
    use std::io::Read as _;
    let own = desk(&["72.051", "72.001", GREY]);
    let sheet = own.sheet(&["72.051", "72.001"], None).unwrap();
    let file = own.store.save_sheet(&sheet).unwrap();
    let bytes = std::fs::read(&file).unwrap();
    assert!(bytes.starts_with(b"%PDF-1.4"));
    assert_eq!(find(&bytes, "/Type /Page ").len(), 1);
    let start = find(&bytes, "/FlateDecode")[0];
    let start = start + find(&bytes[start..], "stream\n")[0] + 7;
    let mut pixels = Vec::new();
    let mut unpacked = flate2::read::ZlibDecoder::new(&bytes[start..]);
    unpacked.read_to_end(&mut pixels).unwrap();
    assert_eq!(pixels, sheet.page(0).unwrap().into_raw());

    let table = *find(&bytes, "xref\n").first().unwrap();
    let text = String::from_utf8_lossy(&bytes[table..]).into_owned();
    let places = text.lines().skip(3).take_while(|l| l.ends_with(" n "));
    let mut count = 0;
    for (number, line) in places.enumerate() {
        let place: usize = line[..10].parse().unwrap();
        let object = format!("{} 0 obj", number + 1);
        assert!(bytes[place..].starts_with(object.as_bytes()), "{object}");
        count += 1;
    }
    assert_eq!(count, 5);

    let second = own.store.save_sheet(&sheet).unwrap();
    assert_ne!(file, second);
    assert_eq!(file.parent(), second.parent());
}

// A photo of a page

/// A sheet with this many paints, painted in colours that are not those of the catalogue.
struct Scene {
    sheet: SwatchSheet,
    page: image::GrayImage,
    colours: [Option<[u8; 3]>; 36],
}

impl Scene {
    fn new(seed: u64, paints: usize) -> Self {
        let sheet = sheet_of(paints);
        let page = sheet.page(0).unwrap();
        let mut random = Random::new(seed + 77);
        let mut colours = [None; 36];
        for cell in PRIMED {
            colours[cell] = Some(GREY_PRIMER);
        }
        for paint in 0..paints {
            // Every fifth box is not painted.
            let colour = [0; 3].map(|_: i32| (25.0 + 200.0 * random.unit()) as u8);
            colours[cell_of(paint)] = (paint % 5 != 4).then_some(colour);
        }
        Self {
            sheet,
            page,
            colours,
        }
    }

    fn painted(&self) -> Painted<'_> {
        Painted {
            page: &self.page,
            colours: self.colours,
        }
    }

    fn photo(&self, shot: &Shot) -> image::RgbImage {
        through_jpeg(&take(&[(shot, &self.painted())]))
    }
}

fn through_jpeg(photo: &image::RgbImage) -> image::RgbImage {
    let dir = tempfile::tempdir().unwrap();
    let file = photo_of::save(photo, dir.path(), "photo.jpg");
    image::open(file).unwrap().into_rgb8()
}

fn middle_of(area: &paint_core::photo::Area) -> [f64; 2] {
    let [left, top, right, bottom] = area.0;
    [(left + right) / 2.0, (top + bottom) / 2.0]
}

/// The corners of what is measured have to be on the box.
fn is_on(shot: &Shot, cell: usize, area: &paint_core::photo::Area) -> bool {
    let [x, y] = middle_of(area);
    let [left, top, ..] = area.0;
    let (wide, high) = ((x - left) * 0.6, (y - top) * 0.6);
    let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
    let mut corners = corners.iter().map(|(h, v)| [x + h * wide, y + v * high]);
    corners.all(|at| shot.is_on_cell(cell, at))
}

/// Whether the sheet was found. Never a wrong paint or place.
fn recognised(seed: u64) -> Result<(), String> {
    let paints = [32, 20, 10, 3][seed as usize % 4];
    let scene = Scene::new(seed, paints);
    let shot = Shot::new(seed);
    let found = find::find(&scene.photo(&shot)).map_err(|e| format!("{seed}: {e:?} {shot:?}"))?;
    let paint = |(content, _): &(Content, _)| match content {
        Content::Paint(paint) => paint.clone(),
        Content::Mix(mix) => panic!("{mix:?}"),
    };
    let read: Vec<_> = found.boxes.iter().map(paint).collect();
    let printed: Vec<_> = scene.sheet.paints.iter().map(PaintId::of).collect();
    is_same(&read, &printed);
    assert_eq!(found.primer.code, GREY);
    for (place, cell) in found.primer_places.iter().zip(PRIMED) {
        assert!(is_on(&shot, cell, &place.area), "{seed} {cell} {shot:?}");
    }
    for (number, (_, place)) in found.boxes.iter().enumerate() {
        let cell = cell_of(number);
        assert!(is_on(&shot, cell, &place.area), "{seed} {cell} {shot:?}");
    }
    Ok(())
}

/// Runs each number on one of several threads.
fn side_by_side<T: Send>(numbers: std::ops::Range<u64>, run: impl Fn(u64) -> T + Sync) -> Vec<T> {
    let next = std::sync::atomic::AtomicU64::new(numbers.start);
    let run = &run;
    let mut all: Vec<(u64, T)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..4)
            .map(|_| {
                let (next, end) = (&next, numbers.end);
                scope.spawn(move || {
                    let take = || next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let numbers = std::iter::repeat_with(take).take_while(|n| *n < end);
                    numbers.map(|n| (n, run(n))).collect::<Vec<_>>()
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|w| w.join().unwrap())
            .collect()
    });
    all.sort_by_key(|(number, _)| *number);
    all.into_iter().map(|(_, result)| result).collect()
}

#[test]
fn a_sheet_is_found_in_a_photo() {
    let missed: Vec<_> = side_by_side(0..12, recognised);
    let missed: Vec<_> = missed.into_iter().filter_map(Result::err).collect();
    assert!(missed.len() <= 1, "{missed:#?}");
}

#[test]
#[ignore = "takes long"]
fn nearly_all_sheets_are_found() {
    let missed: Vec<_> = side_by_side(0..50, recognised);
    let missed: Vec<_> = missed.into_iter().filter_map(Result::err).collect();
    println!("{missed:#?}");
    assert!(missed.len() <= 2, "{missed:#?}");
}

// Problems

fn problem_of(photo: &image::RgbImage) -> SheetProblem {
    find::find(&through_jpeg(photo)).unwrap_err()
}

#[test]
fn a_sheet_that_cannot_be_read_is_still_recognised() {
    let problems = side_by_side(0..8, |seed| {
        let scene = Scene::new(seed, 32);
        let shot = Shot {
            blurred: 3.5,
            ..Shot::new(seed + 1)
        };
        find::find(&scene.photo(&shot)).err()
    });
    let problems: Vec<_> = problems.into_iter().flatten().collect();
    assert!(problems.len() >= 2, "{problems:?}");
    let mut all = problems.iter();
    assert!(all.all(|p| *p == SheetProblem::Unreadable), "{problems:?}");
}

#[test]
fn a_photo_without_a_sheet_is_none() {
    let empty = sheet_of(1).page(0).unwrap();
    let white = image::GrayImage::from_pixel(empty.width(), empty.height(), image::Luma([255]));
    // Dots as on dice, and a page with the discs but nothing else.
    let mut dots = white.clone();
    let mut discs = white.clone();
    for (x, y, pixel) in dots.enumerate_pixels_mut() {
        if (x % 200).abs_diff(100).pow(2) + (y % 200).abs_diff(100).pow(2) < 35 * 35 {
            pixel.0[0] = 0;
        }
    }
    for (x, y, pixel) in discs.enumerate_pixels_mut() {
        let is_edge = !(300..2180).contains(&x) && !(300..3208).contains(&y);
        pixel.0[0] = if is_edge {
            empty.get_pixel(x, y).0[0]
        } else {
            255
        };
    }
    let problems = side_by_side(0..9, |number| {
        let page = [&white, &dots, &discs][number as usize % 3];
        let mut random = Random::new(number);
        let colours = [(); 36].map(|()| {
            let colour = [0; 3].map(|_: i32| (250.0 * random.unit()) as u8);
            (random.unit() < 0.5).then_some(colour)
        });
        problem_of(&take(&[(&Shot::new(number), &Painted { page, colours })]))
    });
    assert_eq!(problems, [SheetProblem::NoSheet; 9]);
}

#[test]
fn a_missing_corner_is_named() {
    let scene = Scene::new(1, 20);
    let corners = [[8.0, 8.0], [202.0, 8.0], [202.0, 289.0], [8.0, 289.0]];
    let problems = side_by_side(0..4, |number| {
        let shot = Shot {
            covered: Some((corners[number as usize], 9.0)),
            tilted: 10.0,
            ..Shot::new(number)
        };
        problem_of(&take(&[(&shot, &scene.painted())]))
    });
    assert_eq!(problems, [SheetProblem::CornerMissing; 4]);
}

#[test]
fn a_sheet_of_a_newer_version_is_told() {
    let mut scene = Scene::new(1, 3);
    let code = QrCode::encode_text("PH3:VALLEJO:74.601+72.021", QrCodeEcc::Medium).unwrap();
    let dots = f64::from(scene.page.width()) / 210.0;
    for y in 0..(36.0 * dots) as u32 {
        for x in 0..(36.0 * dots) as u32 {
            let module = |at: u32| (f64::from(at) / (36.0 * dots) * f64::from(code.size())) as i32;
            let shade = if code.get_module(module(x), module(y)) {
                0
            } else {
                255
            };
            let [left, top] = [158.0, 12.0].map(|mm: f64| (mm * dots) as u32);
            scene
                .page
                .put_pixel(left + x, top + y, image::Luma([shade]));
        }
    }
    let photo = scene.photo(&Shot::plain(1));
    assert_eq!(problem_of(&photo), SheetProblem::NewerSheet);
}

#[test]
fn two_sheets_are_too_many() {
    let (one, other) = (Scene::new(1, 10), Scene::new(2, 20));
    let shot = |at: f64| Shot {
        filled: 0.95,
        at: [at, 0.0],
        ..Shot::plain(1)
    };
    let (left, right) = (shot(-0.5), shot(0.5));
    let both = [(&left, &one.painted()), (&right, &other.painted())];
    assert_eq!(problem_of(&take(&both)), SheetProblem::SeveralSheets);
}

// Colours

struct Opened {
    dir: tempfile::TempDir,
    store: ShelfStore,
    request: MeasureRequest,
}

/// The photo in a folder with an empty shelf.
fn opened(photo: &image::RgbImage) -> Opened {
    let dir = tempfile::tempdir().unwrap();
    Opened {
        store: store_in(dir.path()),
        request: request(&photo_of::save(photo, dir.path(), "1.jpg"), vec![], vec![]),
        dir,
    }
}

impl Opened {
    fn sheet(&self) -> FoundSheet {
        let picture = Picture::open(&self.request.photo).unwrap();
        self.store.find_sheet(&Arc::new(picture)).unwrap()
    }

    fn measure(&self) -> Result<Measurement, String> {
        self.store.measure(&self.request).map_err(|e| e.to_string())
    }
}

/// How far the measured colours are from the true ones. Every box without paint was recognised.
fn colours_are_off(seed: u64) -> Vec<f64> {
    let scene = Scene::new(seed, [32, 20, 10, 6][seed as usize % 4]);
    let shot = Shot::new(seed);
    let photo = scene.photo(&shot);
    if find::find(&photo).is_err() {
        return Vec::new();
    }
    let measurement = opened(&photo).measure().unwrap();
    let sheet = measurement.sheet.as_ref().unwrap();
    for (number, own) in sheet.boxes.iter().enumerate() {
        let is_painted = scene.colours[cell_of(number)].is_some();
        let is_light = own.known[0].lab().is_none_or(|c| c.l >= 85.0);
        let expected = match (is_painted, is_light) {
            (true, _) => BoxState::Painted,
            (false, true) => BoxState::Unsure,
            (false, false) => BoxState::Empty,
        };
        assert_eq!(own.state, expected, "{seed} {number} {:?}", own.name());
    }
    let of = |tile: &Tile| {
        let paint = PaintId::of(tile.paint.as_ref().unwrap());
        let number = sheet
            .boxes
            .iter()
            .position(|b| b.paint() == Some(&paint))
            .unwrap();
        delta_e(
            tile.colour.unwrap(),
            lab(scene.colours[cell_of(number)].unwrap()),
        )
    };
    measurement.tiles.iter().map(of).collect()
}

fn check_colours(seeds: std::ops::Range<u64>) {
    let all: Vec<f64> = side_by_side(seeds, colours_are_off).concat();
    let good = all.iter().filter(|off| **off <= 2.0).count();
    println!(
        "{good} of {}, worst {:.1}",
        all.len(),
        all.iter().copied().fold(0.0, f64::max)
    );
    assert!(all.len() > 100);
    assert!(
        good as f64 >= 0.95 * all.len() as f64,
        "{good} of {} {all:.1?}",
        all.len()
    );
}

#[test]
fn the_colours_of_a_sheet_are_right() {
    check_colours(0..12);
}

#[test]
#[ignore = "takes long"]
fn the_colours_of_all_sheets_are_right() {
    check_colours(0..50);
}

// Measuring and saving

const BLUE: [u8; 3] = [40, 60, 130];
const RED: [u8; 3] = [150, 40, 40];
const UNKNOWN: &str = "99.999";

/// In this order: two painted ones, a dark one that is empty, and a white one, a wash and an unknown
/// paint that are empty.
fn mixed() -> Scene {
    let codes = ["72.021", "72.051", "72.019", "72.001", "73.201"];
    let mut owned = codes.to_vec();
    owned.push(GREY);
    let mut sheet = desk(&owned).sheet(&codes, None).unwrap();
    sheet.paints.push(ResolvedPaint {
        code: UNKNOWN.into(),
        ..sheet.paints[0].clone()
    });
    let mut colours = [None; 36];
    for cell in PRIMED {
        colours[cell] = Some(GREY_PRIMER);
    }
    colours[cell_of(0)] = Some(RED);
    colours[cell_of(1)] = Some(BLUE);
    Scene {
        page: sheet.page(0).unwrap(),
        sheet,
        colours,
    }
}

fn names(boxes: &FoundSheet, state: BoxState) -> Vec<&str> {
    boxes
        .with(state)
        .map(|b| b.paint().unwrap().code.as_str())
        .collect()
}

fn measured(measurement: &Measurement) -> Vec<&str> {
    let tiles = measurement.with(Outcome::Measured);
    tiles
        .map(|t| t.paint.as_ref().unwrap().code.as_str())
        .collect()
}

#[test]
fn the_user_says_what_cannot_be_seen() {
    let mut own = opened(&mixed().photo(&Shot::plain(1)));
    let sheet = own.sheet();
    assert_eq!(names(&sheet, BoxState::Painted), ["72.021", "72.051"]);
    assert_eq!(names(&sheet, BoxState::Empty), ["72.019"]);
    assert_eq!(
        names(&sheet, BoxState::Unsure),
        ["72.001", "73.201", UNKNOWN]
    );
    assert_eq!(sheet.primer_places.len(), 4);
    let first = own.measure().unwrap();
    assert_eq!(measured(&first), ["72.021", "72.051"]);
    assert_eq!(first.references.len(), 4);

    own.request.leave_out = vec![vallejo("72.051").into(), vallejo("73.201").into()];
    own.request.painted = vec![vallejo("72.001").into(), vallejo("72.019").into()];
    let second = own.measure().unwrap();
    assert_eq!(measured(&second), ["72.021", "72.019", "72.001"]);
    let sheet = second.sheet.unwrap();
    assert!(names(&sheet, BoxState::Empty).is_empty());
    assert_eq!(names(&sheet, BoxState::Unsure), [UNKNOWN]);

    // An unknown paint is shown and not saved.
    own.request.painted.push(vallejo(UNKNOWN).into());
    let third = own.measure().unwrap();
    let unsure: Vec<_> = third.with(Outcome::Unsure).collect();
    assert_eq!(unsure.len(), 1);
    assert!(unsure[0].name().contains(UNKNOWN));
    let saved = own.store.save_photo(&own.request, None).unwrap();
    assert_eq!((saved.saved.len(), saved.not_saved.len()), (3, 1));

    own.request.leave_out = vec![vallejo("72.090").into()];
    let problem = own.measure().unwrap_err();
    assert!(problem.contains("72.090 is not on the sheet"), "{problem}");
    own.request.tiles = vec![tile([0.1, 0.1, 0.2, 0.2], "72.021")];
    let problem = own.measure().unwrap_err();
    assert!(problem.contains("only allowed without tiles"), "{problem}");
}

#[test]
fn a_sheet_is_saved_like_places_that_were_pressed() {
    let photo = mixed().photo(&Shot::plain(1));
    let (own, pressed) = (opened(&photo), opened(&photo));
    let sheet = own.sheet();
    own.store.save_photo(&own.request, None).unwrap();
    let tiles: Vec<_> = sheet.with(BoxState::Painted).map(FoundBox::tile).collect();
    let by_hand = request(&pressed.request.photo, sheet.references(), tiles);
    pressed.store.save_photo(&by_hand, None).unwrap();
    let file =
        |own: &Opened| std::fs::read_to_string(own.dir.path().join("swatches.json")).unwrap();
    assert_eq!(file(&own), file(&pressed));
    // Another colour of the primer moves the readings, as for every reference.
    let red = || paint(&own.store, "72.021").lab().unwrap();
    let before = red();
    let darker = PaintChange {
        measured_colour: Some(Some(Colour::Hex("#909090".into()))),
        ..Default::default()
    };
    own.store.update(&vallejo(GREY), darker).unwrap();
    assert!(red().l < before.l - 3.0, "{before:?} {:?}", red());
}

#[test]
fn only_good_places_of_the_primer_are_used() {
    let mut scene = mixed();
    // One is not painted, one shines.
    scene.colours[PRIMED[1]] = None;
    let shot = Shot {
        glare: Some((photo_of::middle(PRIMED[2]), 9.0)),
        light: [0.7, 0.1, 0.0],
        ..Shot::plain(1)
    };
    let own = opened(&scene.photo(&shot));
    assert_eq!(own.sheet().primer_places.len(), 2);
    let measurement = own.measure().unwrap();
    for (tile, colour) in measurement.tiles.iter().zip([RED, BLUE]) {
        let off = delta_e(tile.colour.unwrap(), lab(colour));
        assert!(off < 2.0, "{off}");
    }

    for cell in PRIMED {
        scene.colours[cell] = None;
    }
    let mut own = opened(&scene.photo(&Shot::plain(1)));
    assert!(own.sheet().primer_places.is_empty());
    let problem = own.measure().unwrap_err();
    assert!(problem.contains("no place for the primer"), "{problem}");
    // Something else that is neutral, here the red box as if it were grey.
    let red = own.sheet().boxes[0].area;
    own.request.references = vec![grey_reference(red.0, 120)];
    assert_eq!(measured(&own.measure().unwrap()), ["72.021", "72.051"]);
}

#[test]
fn a_reflection_costs_only_its_box() {
    let shot = Shot {
        glare: Some((photo_of::middle(cell_of(0)), 8.0)),
        ..Shot::plain(1)
    };
    let measurement = opened(&mixed().photo(&shot)).measure().unwrap();
    assert_eq!(measured(&measurement), ["72.051"]);
    let not_measured: Vec<_> = measurement.with(Outcome::NotMeasured).collect();
    assert_eq!(not_measured.len(), 1);
    assert_eq!(not_measured[0].message, Some(TileProblem::Overexposed));
}

#[test]
fn strongly_uneven_light_is_told() {
    let shot = Shot {
        light: [0.6, 0.35, 0.0],
        ..Shot::plain(1)
    };
    let measurement = opened(&mixed().photo(&shot)).measure().unwrap();
    assert!(measurement.warnings.contains(&MeasureWarning::UnevenLight));
}

#[test]
fn a_sheet_without_paint_has_nothing_to_save() {
    let mut scene = mixed();
    scene.colours[cell_of(0)] = None;
    scene.colours[cell_of(1)] = None;
    let own = opened(&scene.photo(&Shot::plain(1)));
    assert!(own.measure().unwrap().tiles.is_empty());
    let problem = own.store.save_photo(&own.request, None).unwrap_err();
    assert!(
        problem
            .to_string()
            .contains("No box of the sheet is painted")
    );
}

// Mixes

const MIXED_BLUE: [u8; 3] = [70, 100, 160];

#[test]
fn mixes_of_a_sheet_are_measured_with_its_paints() {
    let photo = photo_of::photo_with_mixes(
        &[("72.021", Some(BLUE)), ("72.001", None)],
        &[
            (&[("72.021", 2), ("72.001", 1)], Some(MIXED_BLUE)),
            (&[("72.019", 1), ("72.021", 1)], None),
            (&[("72.001", 5), ("72.005", 1)], None),
        ],
        &Shot::plain(1),
    );
    let mut own = opened(&photo);
    let sheet = own.sheet();
    let names = |sheet: &FoundSheet, state| -> Vec<String> {
        sheet.with(state).map(FoundBox::name).collect()
    };
    let blue_and_white = "2 drops Magic Blue + 1 drop Dead White";
    let dark = "1 drop Night Blue + 1 drop Magic Blue";
    assert_eq!(names(&sheet, BoxState::Painted)[1], blue_and_white);
    assert_eq!(names(&sheet, BoxState::Empty), [dark]);
    // So much white looks like paper.
    assert_eq!(names(&sheet, BoxState::Unsure).len(), 2);

    let first = own.measure().unwrap();
    assert_eq!(first.tiles.len(), 2);
    let mix = &first.tiles[1];
    assert_eq!(mix.name(), blue_and_white);
    assert!(delta_e(mix.colour.unwrap(), lab(MIXED_BLUE)) < 2.0);
    assert!(mix.mix.as_ref().unwrap().expected.is_some());

    // The order of the paints does not matter.
    own.request.painted = vec![BoxRef::Mix(own_mix(&[("72.021", 1.0), ("72.019", 1.0)]))];
    own.request.leave_out = vec![BoxRef::Mix(own_mix(&[("72.001", 1.0), ("72.021", 2.0)]))];
    let second = own.measure().unwrap();
    let measured: Vec<_> = second.tiles.iter().map(Tile::name).collect();
    assert_eq!(measured[1..], [dark]);
    own.request.leave_out = vec![BoxRef::Mix(own_mix(&[("72.001", 2.0), ("72.021", 1.0)]))];
    let problem = own.measure().unwrap_err();
    assert!(problem.contains("is not on the sheet"), "{problem}");

    own.request.leave_out.clear();
    own.request.painted.clear();
    let saved = own.store.save_photo(&own.request, None).unwrap();
    assert_eq!((saved.saved.len(), saved.mixes.len()), (1, 1));
}

#[test]
fn a_mix_with_an_unknown_paint_is_shown_and_not_saved() {
    let mut scene = mixed();
    let mut mix = ingredients(&desk(&[]).store, &[("72.021", 1), ("72.001", 1)]);
    mix[1].paint.code = UNKNOWN.into();
    scene.sheet.paints.truncate(1);
    scene.sheet.mixes = vec![mix.clone(), mix];
    scene.sheet.mixes[1][0].drops = 2;
    scene.page = scene.sheet.page(0).unwrap();
    scene.colours[cell_of(1)] = Some(BLUE);
    let own = opened(&scene.photo(&Shot::plain(1)));
    let sheet = own.sheet();
    assert_eq!(sheet.with(BoxState::Painted).count(), 2);
    let unsure: Vec<_> = sheet.with(BoxState::Unsure).map(FoundBox::name).collect();
    assert!(unsure[0].contains("99.999 (not known)"), "{unsure:?}");
    let measurement = own.measure().unwrap();
    let unsure: Vec<_> = measurement.with(Outcome::Unsure).collect();
    assert_eq!(unsure.len(), 1);
    assert!(unsure[0].name().contains(UNKNOWN), "{}", unsure[0].name());
    let saved = own.store.save_photo(&own.request, None).unwrap();
    assert_eq!((saved.mixes.len(), saved.not_saved.len()), (0, 1));
}

#[test]
fn a_full_page_of_mixes_is_read() {
    let store = desk(&[]).store;
    let sheet = SwatchSheet {
        paints: Vec::new(),
        mixes: mixes_of_three(&store, MOST),
        ..sheet_of(1)
    };
    let page = sheet.page(0).unwrap();
    let boxes = read_page(&page).mixes.len();
    assert!((8..MOST).contains(&boxes), "{boxes}");
    let missed = side_by_side(0..12, |seed| {
        let mut random = Random::new(seed + 7);
        let mut colours =
            [(); 36].map(|()| Some([0; 3].map(|_: i32| (25.0 + 200.0 * random.unit()) as u8)));
        for cell in PRIMED {
            colours[cell] = Some(GREY_PRIMER);
        }
        let shot = Shot::new(seed);
        let painted = Painted {
            page: &page,
            colours,
        };
        let found = find::find(&through_jpeg(&take(&[(&shot, &painted)])));
        match found {
            Ok(found) => {
                assert_eq!(found.boxes.len(), boxes);
                None
            }
            Err(problem) => Some((seed, problem)),
        }
    });
    let missed: Vec<_> = missed.into_iter().flatten().collect();
    assert!(missed.len() <= 1, "{missed:?}");
}
