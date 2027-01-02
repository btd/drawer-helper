//! A sheet for swatches, from the shelf to the file.

mod common;

use std::{cell::RefCell, fs, path::PathBuf, rc::Rc};

use common::{
    core::{knight::Knight, paint, store_in, vallejo},
    *,
};
use gpui_kit::{TestAppContext, px, test::TestWindowExt};
use paint_core::{
    projects::ProjectMix, sheet::SheetRequest, shelf::PaintChange, swatches::PaintId,
};
use paint_desktop::state::Place;

const SAVED: &str = "Saved as swatch-sheet-";
const NO_PRIMER: &str = "You need a grey primer on your shelf. It shows the light in the photo.";

/// A knight whose paints are on the shelf, with a grey primer.
fn with_primer() -> Knight {
    let knight = knight();
    knight.save();
    own(&knight, &["74.601"]);
    knight
}

fn open_sheet(cx: &mut TestAppContext, knight: &Knight) -> Screen {
    let screen = shelf(cx, &data(knight));
    screen.click(cx, "swatch-sheet");
    screen.settle(cx);
    screen
}

fn files(knight: &Knight) -> Vec<PathBuf> {
    let Ok(all) = fs::read_dir(data(knight).join("swatch-sheets")) else {
        return Vec::new();
    };
    all.map(|f| f.unwrap().path()).collect()
}

fn on_sheet(screen: &Screen, cx: &TestAppContext) -> Vec<String> {
    let own = |desk: &paint_desktop::Desk, _: &gpui_kit::App| desk.state.on_sheet();
    let own = screen.desk.read_with(cx, own);
    own.into_iter().map(|p| p.code).collect()
}

fn worth(knight: &Knight) -> Vec<String> {
    let paints = store_in(&data(knight)).paints().unwrap();
    let worth = knight.store.worth_a_swatch(&paints).unwrap();
    worth.into_iter().map(|w| w.paint.code).collect()
}

fn pages(screen: &Screen, cx: &TestAppContext) -> usize {
    screen
        .desk
        .read_with(cx, |desk, _| desk.shown_sheet().len())
}

#[gpui_kit::test]
fn two_presses_make_the_file(cx: &mut TestAppContext) {
    let knight = with_primer();
    let screen = open_sheet(cx, &knight);
    screen.sees(
        cx,
        &["Worth a swatch", "Other paints", "Primer for the light"],
    );
    let worth = worth(&knight);
    assert!(!worth.is_empty());
    assert_eq!(on_sheet(&screen, cx), worth);
    for code in &worth {
        assert!(screen.is_current(cx, &format!("box-Vallejo-{code}")));
    }
    assert!(files(&knight).is_empty());
    screen.click(cx, "save-sheet");
    screen.settle(cx);
    let files = files(&knight);
    assert_eq!(files.len(), 1);
    assert!(screen.mentions(cx, SAVED));

    // The agent gets the same file.
    let store = store_in(&data(&knight));
    let sheet = store
        .sheet(&SheetRequest::default(), &knight.store)
        .unwrap();
    let theirs = store.save_sheet(&sheet).unwrap();
    assert!(fs::read(&files[0]).unwrap() == fs::read(theirs).unwrap());
}

#[gpui_kit::test]
fn the_file_can_be_opened_and_found(cx: &mut TestAppContext) {
    let knight = with_primer();
    let screen = open_sheet(cx, &knight);
    let (opened, shown) = (Rc::new(RefCell::new(vec![])), Rc::new(RefCell::new(vec![])));
    let (for_open, for_show) = (opened.clone(), shown.clone());
    screen.desk.update(cx, |desk, _| {
        desk.system.open_file = Rc::new(move |f, _| for_open.borrow_mut().push(f.to_owned()));
        desk.system.show_file = Rc::new(move |f, _| for_show.borrow_mut().push(f.to_owned()));
    });
    screen.click(cx, "save-sheet");
    screen.settle(cx);
    screen.click(cx, "open-sheet");
    screen.click(cx, "show-sheet");
    assert_eq!(*opened.borrow(), files(&knight));
    assert_eq!(*shown.borrow(), files(&knight));
}

#[gpui_kit::test]
fn the_page_follows_each_choice_which_stays(cx: &mut TestAppContext) {
    let knight = with_primer();
    let screen = open_sheet(cx, &knight);
    let id =
        |s: &Screen, cx: &TestAppContext| s.desk.read_with(cx, |desk, _| desk.shown_sheet()[0].id);
    let worth = worth(&knight);
    let first = id(&screen, cx);
    screen.click(cx, "save-sheet");
    screen.settle(cx);
    let taken = format!("box-Vallejo-{}", worth[0]);
    screen.click(cx, &taken);
    screen.settle(cx);
    assert!(!screen.is_current(cx, &taken));
    assert_eq!(on_sheet(&screen, cx), worth[1..]);
    assert_ne!(id(&screen, cx), first);
    // It says nothing about a sheet that looks different now.
    assert!(!screen.mentions(cx, SAVED));

    screen.press(cx, "escape");
    let place = |s: &Screen, cx: &TestAppContext| s.desk.read_with(cx, |d, _| d.state.place);
    assert_eq!(place(&screen, cx), Place::Shelf);
    screen.click(cx, "swatch-sheet");
    screen.settle(cx);
    assert_eq!(on_sheet(&screen, cx), worth[1..]);
    screen.click(cx, &taken);
    assert_eq!(on_sheet(&screen, cx).last(), Some(&worth[0]));
}

#[gpui_kit::test]
fn without_paints_only_the_primer_is_shown(cx: &mut TestAppContext) {
    let knight = knight();
    own(&knight, &["74.601"]);
    let screen = open_sheet(cx, &knight);
    screen.sees(cx, &["Choose the paints for the sheet."]);
    screen.sees_not(cx, &["Save as PDF", "Worth a swatch"]);
    assert_eq!(pages(&screen, cx), 1);
}

#[gpui_kit::test]
fn a_grey_primer_is_needed(cx: &mut TestAppContext) {
    let knight = knight();
    for paint in store_in(&data(&knight)).sheet_primers().unwrap().0 {
        take_off(&knight, &paint.code);
    }
    let screen = open_sheet(cx, &knight);
    screen.sees(cx, &[NO_PRIMER]);
    screen.sees_not(cx, &["Save as PDF", "Other paints"]);
    // As soon as someone else adds one, the sheet is there.
    own(&knight, &["74.601"]);
    screen.wait_until(cx, "the sheet", |s, cx| s.shows(cx, "Primer for the light"));
    screen.settle(cx);
    assert_eq!(pages(&screen, cx), 1);
    take_off(&knight, "74.601");
    screen.wait_for(cx, NO_PRIMER);
    screen.click(cx, "add-primer");
    screen.sees(cx, &["Shelf"]);
}

#[gpui_kit::test]
fn another_primer_can_be_chosen(cx: &mut TestAppContext) {
    let knight = with_primer();
    own(&knight, &["72.050"]);
    let screen = open_sheet(cx, &knight);
    assert!(screen.is_current(cx, "primer-Vallejo-74.601"));
    screen.click(cx, "primer-Vallejo-72.050");
    screen.settle(cx);
    assert!(screen.is_current(cx, "primer-Vallejo-72.050"));
    assert!(!screen.is_current(cx, "primer-Vallejo-74.601"));
    // The primer has no box, and the other one can have one.
    let has = |cx: &mut TestAppContext, id: &str| {
        let id = id.to_owned();
        screen.update(cx, |window, _| window.try_find(id).is_some())
    };
    assert!(has(cx, "box-Vallejo-74.601") && !has(cx, "box-Vallejo-72.050"));
}

#[gpui_kit::test]
fn more_paints_need_more_pages(cx: &mut TestAppContext) {
    let knight = with_primer();
    let store = store_in(&data(&knight));
    let all = store.paints().unwrap();
    let more = all.iter().filter(|p| p.code.starts_with("72.") && !p.owned);
    let more: Vec<_> = more.take(40).map(|p| p.code.clone()).collect();
    own(
        &knight,
        &more.iter().map(String::as_str).collect::<Vec<_>>(),
    );
    let screen = open_sheet(cx, &knight);
    screen.desk.update(cx, |desk, _| {
        for code in &more[..33] {
            let paint = paint(&store, code);
            desk.state
                .toggle_on_sheet(&paint_desktop::work::PaintId::of(&paint));
        }
    });
    screen.click(cx, &format!("box-Vallejo-{}", on_sheet(&screen, cx)[0]));
    screen.settle(cx);
    assert_eq!(pages(&screen, cx), 2);
    screen.sees(cx, &["Page 1 of 2"]);
    assert!(screen.is_current(cx, "sheet-page-0"));
    screen.click(cx, "sheet-page-1");
    assert!(screen.is_current(cx, "sheet-page-1"));
    // Back to one page, which is shown then.
    while on_sheet(&screen, cx).len() > 32 {
        let last = on_sheet(&screen, cx).pop().unwrap();
        screen.desk.update(cx, |desk, _| {
            let paint = paint(&store, &last);
            desk.state
                .toggle_on_sheet(&paint_desktop::work::PaintId::of(&paint));
        });
    }
    screen.click(cx, &format!("box-Vallejo-{}", on_sheet(&screen, cx)[0]));
    screen.settle(cx);
    assert_eq!(pages(&screen, cx), 1);
    assert_eq!(screen.desk.read_with(cx, |d, _| d.state.sheet.page), 0);
}

#[gpui_kit::test]
fn only_used_types_are_offered_and_unknown_colours_come_first(cx: &mut TestAppContext) {
    let knight = with_primer();
    own(&knight, &["72.052", "72.096"]);
    let store = store_in(&data(&knight));
    let change = PaintChange {
        measured_colour: Some(Some(serde_json::from_value("#102030".into()).unwrap())),
        ..Default::default()
    };
    let measured = "72.001";
    store.update(&vallejo(measured), change).unwrap();
    let screen = open_sheet(cx, &knight);
    let others = |s: &Screen, cx: &TestAppContext| -> Vec<String> {
        s.desk.read_with(cx, |desk, _| {
            let [_, others] = desk.state.for_sheet();
            others.iter().map(|p| PaintId::of(p).code).collect()
        })
    };
    let all = others(&screen, cx);
    assert_eq!(all.last().unwrap(), measured);
    assert!(all.contains(&"72.052".into()));
    let metallic = paint(&store, "72.052").product_type;
    store.set_kinds(&[metallic], &[]).unwrap();
    screen.wait_until(cx, "the change", |s, cx| {
        !others(s, cx).contains(&"72.052".into())
    });
}

#[gpui_kit::test]
fn a_change_of_the_shelf_is_taken_over(cx: &mut TestAppContext) {
    let knight = with_primer();
    let screen = open_sheet(cx, &knight);
    let first = on_sheet(&screen, cx)[0].clone();
    take_off(&knight, &first);
    screen.wait_until(cx, "the change", |s, cx| !on_sheet(s, cx).contains(&first));
    screen.settle(cx);
    assert_eq!(pages(&screen, cx), 1);
}

#[gpui_kit::test]
fn it_also_fits_a_narrow_window(cx: &mut TestAppContext) {
    let knight = with_primer();
    let screen = start_in(cx, &data(&knight), "ru", (480.0, 700.0));
    screen.refresh(cx);
    screen.press(cx, FIND);
    screen.settle(cx);
    screen.click(cx, "swatch-sheet");
    screen.settle(cx);
    screen.sees(cx, &["Лист для выкрасок", "Сохранить PDF"]);
    let (page, list) = (screen.find(cx, "sheet-page"), screen.find(cx, "save-sheet"));
    assert!(page.bounds().bottom() <= list.bounds().top());
}

#[gpui_kit::test]
fn the_groups_stand_close_together(cx: &mut TestAppContext) {
    let knight = with_primer();
    let screen = open_sheet(cx, &knight);
    let (last, first) = screen.desk.read_with(cx, |desk, _| {
        let [worth, others] = desk.state.for_sheet();
        (worth.last().unwrap().code.clone(), others[0].code.clone())
    });
    let bottom = screen
        .find(cx, &format!("box-Vallejo-{last}"))
        .bounds()
        .bottom();
    let top = screen
        .find(cx, &format!("box-Vallejo-{first}"))
        .bounds()
        .top();
    let between = top - bottom;
    assert!(between > px(24.0) && between < px(64.0), "{between:?}");
}

// Mixes

fn mixes_on_sheet(screen: &Screen, cx: &TestAppContext) -> usize {
    let own = |desk: &paint_desktop::Desk, _: &gpui_kit::App| desk.state.mixes_on_sheet().len();
    screen.desk.read_with(cx, own)
}

/// The number of the mix that the core proposes, with the codes of its paints.
fn proposed(knight: &Knight) -> (usize, Vec<String>) {
    let paints = store_in(&data(knight)).paints().unwrap();
    let mixes = knight.store.mixes(&paints).unwrap();
    let at = ProjectMix::proposed(&mixes).unwrap();
    let paints = mixes[at].ingredients.iter();
    (at, paints.map(|i| i.paint.code.clone()).collect())
}

#[gpui_kit::test]
fn one_mix_is_chosen_and_others_can_be(cx: &mut TestAppContext) {
    let knight = with_primer();
    let screen = open_sheet(cx, &knight);
    let (at, _) = proposed(&knight);
    screen.sees(cx, &["Mixes of your projects"]);
    assert_eq!(mixes_on_sheet(&screen, cx), 1);
    assert!(screen.is_current(cx, &format!("box-mix-{at}")));
    let other = if at == 0 { 1 } else { 0 };
    let other = format!("box-mix-{other}");
    screen.reach_and_press(cx, &other);
    screen.settle(cx);
    assert!(screen.is_current(cx, &other));
    assert_eq!(mixes_on_sheet(&screen, cx), 2);
    screen.reach_and_press(cx, &other);
    screen.settle(cx);
    assert_eq!(mixes_on_sheet(&screen, cx), 1);
    // Without mixes the page says nothing about drops, and there is still one.
    screen.reach_and_press(cx, &format!("box-mix-{at}"));
    screen.settle(cx);
    assert_eq!((mixes_on_sheet(&screen, cx), pages(&screen, cx)), (0, 1));
}

#[gpui_kit::test]
fn a_mix_brings_its_paints_which_can_be_taken_out(cx: &mut TestAppContext) {
    let knight = with_primer();
    let screen = open_sheet(cx, &knight);
    let (at, paints) = proposed(&knight);
    let (mix, code) = (format!("box-mix-{at}"), paints[0].clone());
    let card = format!("box-Vallejo-{code}");
    screen.sees_not(cx, &["For the mix"]);
    screen.click(cx, &card);
    screen.settle(cx);
    assert!(!on_sheet(&screen, cx).contains(&code));
    // It comes back only with the mix.
    screen.reach_and_press(cx, &mix);
    screen.settle(cx);
    assert!(!on_sheet(&screen, cx).contains(&code));
    screen.reach_and_press(cx, &mix);
    screen.settle(cx);
    assert_eq!(on_sheet(&screen, cx).last(), Some(&code));
    screen.sees(cx, &["For the mix"]);
    screen.reach_and_press(cx, &card);
    screen.settle(cx);
    assert!(!on_sheet(&screen, cx).contains(&code));
    assert!(screen.is_current(cx, &mix));
}

#[gpui_kit::test]
fn a_measured_mix_says_so_and_another_is_proposed(cx: &mut TestAppContext) {
    let knight = with_primer();
    let (at, _) = proposed(&knight);
    let paints = store_in(&data(&knight)).paints().unwrap();
    let mix = &knight.store.mixes(&paints).unwrap()[at];
    let parts: Vec<_> = (mix.ingredients.iter())
        .map(|i| (i.paint.code.as_str(), i.drops))
        .collect();
    core::write_mixes(&data(&knight), &[(parts, mix.predicted)]);
    let screen = open_sheet(cx, &knight);
    screen.sees(cx, &["Measured already"]);
    assert!(!screen.is_current(cx, &format!("box-mix-{at}")));
    assert!(mixes_on_sheet(&screen, cx) <= 1);
}
