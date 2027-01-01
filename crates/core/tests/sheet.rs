//! The swatch sheet to print, and finding it in a photo.

mod common;

use common::*;
use paint_core::{
    catalogue::{PaintRef, ResolvedPaint, built_in},
    projects::ProjectStore,
    sheet::{
        MOST, SheetRequest, SwatchSheet,
        code::{self, CodeProblem},
    },
    shelf::{NewPaint, ShelfStore},
    swatches::PaintId,
};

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

#[test]
fn every_paint_can_be_written_and_read() {
    let mut paints: Vec<_> = built_in().iter().map(|p| id(&p.vendor, &p.code)).collect();
    let mut random = Random::new(1);
    for _ in 0..20 {
        for at in (1..paints.len()).rev() {
            paints.swap(at, (random.unit() * at as f64) as usize);
        }
        for page in paints.chunks(MOST + 1) {
            is_same(&code::read(&code::write(page)).unwrap(), page);
        }
    }
}

#[test]
fn the_text_is_short() {
    let paints = [id("Vallejo", GREY)].into_iter().chain(game_color(0, 32));
    let text = code::write(&paints.collect::<Vec<_>>());
    assert!(text.starts_with("PH1:VALLEJO:74.601+"));
    assert!(text.len() <= 149, "{} {text}", text.len());
    let text = code::write(&[id("A", "72.019"), id("A", "72.051"), id("B", "WP1")]);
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
    is_same(&code::read(&code::write(&paints)).unwrap(), &paints);
}

#[test]
fn other_codes_are_told_apart() {
    for other in ["https://example.com", "", "PHONE:1", "PH:1", "WIFI:S:x"] {
        assert_eq!(code::read(other), Err(CodeProblem::Other), "{other}");
    }
    assert_eq!(code::read("PH2:what:ever"), Err(CodeProblem::Newer));
    for damaged in [
        "PH1:",
        "PH1:VALLEJO",
        "PH1:VALLEJO:",
        "PH1:A:1+",
        "PH1:A:%4",
        "PH1:A:%é",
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
            paints: paints.iter().map(|c| vallejo(c)).collect(),
            primer: primer.map(vallejo),
            note: None,
        };
        let sheet = self.store.sheet(&request, &self.projects);
        sheet.map_err(|e| e.to_string())
    }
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
        paints: vec![vallejo("72.051")],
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

fn read_page(page: &image::GrayImage) -> Vec<PaintId> {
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
        assert!(read[0].code == GREY);
        is_same(&read[1..], own);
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
    assert_eq!(read_page(&sheet.page(0).unwrap()).len(), 1);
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
