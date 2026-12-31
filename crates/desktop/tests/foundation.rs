//! The values of the app, the colours of its elements, and that pages bring none of their own.

use std::{fs, path::Path};

use paint_desktop::{
    drawing::BRUSH,
    look::{
        colours::needs_edge,
        elements::{Kind, State, faces},
        foundation::*,
    },
};

const GREYS: [Colour; 11] = [
    GROUND, PANEL, CONTROL, HOVER, SELECTED, FIELD, OVER_ALL, TEXT, QUIET, EDGE, LINE,
];

#[test]
fn text_is_readable_on_every_surface() {
    for surface in Surface::ALL {
        for text in [TEXT, QUIET] {
            let contrast = text.contrast(surface.colour());
            assert!(contrast >= 4.5, "{text:?} on {surface:?}: {contrast}");
        }
    }
}

#[test]
fn rings_and_edges_are_visible_on_every_surface() {
    for surface in Surface::ALL {
        for ring in [ACCENT, EDGE] {
            let contrast = ring.contrast(surface.colour());
            assert!(contrast >= 3.0, "{ring:?} on {surface:?}: {contrast}");
        }
    }
}

#[test]
fn everything_but_the_accent_is_grey() {
    for grey in GREYS {
        assert_eq!(grey.0 % 0x01_01_01, 0, "{grey:?}");
    }
    assert_ne!(ACCENT.0 % 0x01_01_01, 0);
}

/// SC-002 of the design foundation.
#[test]
fn there_are_few_values() {
    let mut colours: Vec<_> = GREYS.iter().chain([&ACCENT]).map(|c| c.0).collect();
    colours.sort_unstable();
    colours.dedup();
    assert!(colours.len() <= 12);
    let sizes = Style::ALL.map(|style| style.size().map(|v| v as u32));
    assert_eq!(sizes, [[20, 26], [16, 22], [14, 20], [12, 16]]);
    let distances = [TIGHT, GROUP, INSIDE, AROUND, APART].map(f32::from);
    assert_eq!(distances, [4.0, 8.0, 12.0, 16.0, 24.0]);
    let corners = [CORNER_SMALL, CORNER, CORNER_LARGE].map(f32::from);
    assert_eq!(corners, [4.0, 8.0, 12.0]);
    assert_eq!(FACE + RING + RING, PRESS);
    assert_eq!(BRUSH, 16.0);
}

#[test]
fn a_higher_layer_is_lighter() {
    for pair in [FIELD, GROUND, PANEL, OVER_ALL, CONTROL, HOVER, SELECTED].windows(2) {
        assert!(pair[0].0 < pair[1].0, "{pair:?}");
    }
}

fn fill(kind: Kind, state: State, is_selected: bool) -> Option<Colour> {
    faces(kind, state, is_selected).fill
}

#[test]
fn elements_have_the_colours_of_the_contract() {
    use Kind::*;
    let expected = [
        (Main, false, [Some(TEXT), Some(QUIET), Some(QUIET)]),
        (Button, false, [Some(CONTROL), Some(HOVER), Some(SELECTED)]),
        (Quiet, false, [None, Some(HOVER), Some(SELECTED)]),
        (Choice, false, [None, Some(HOVER), Some(SELECTED)]),
        (Choice, true, [Some(SELECTED); 3]),
        (OnOff, false, [None, Some(HOVER), Some(SELECTED)]),
        (OnOff, true, [None, Some(HOVER), Some(SELECTED)]),
        (Field, false, [Some(FIELD); 3]),
        (Row, false, [None, Some(HOVER), Some(SELECTED)]),
        (Row, true, [Some(SELECTED); 3]),
        (Picture, false, [None, Some(HOVER), Some(SELECTED)]),
        (Picture, true, [None, Some(HOVER), Some(SELECTED)]),
    ];
    for (kind, is_selected, fills) in expected {
        let states = [State::Rest, State::Hovered, State::Pressed];
        let shown = states.map(|state| fill(kind, state, is_selected));
        assert_eq!(shown, fills, "{kind:?}, selected: {is_selected}");
    }
}

#[test]
fn text_is_readable_in_every_state() {
    for kind in Kind::ALL {
        for state in State::ALL {
            for is_selected in [false, true] {
                let faces = faces(kind, state, is_selected);
                let around = match kind {
                    Kind::Choice => vec![FIELD],
                    _ => vec![GROUND, PANEL, OVER_ALL],
                };
                for behind in faces.fill.map_or(around, |fill| vec![fill]) {
                    let contrast = faces.text.contrast(behind);
                    assert!(contrast >= 4.5, "{kind:?} {state:?}: {contrast}");
                }
            }
        }
    }
}

#[test]
fn the_focus_is_a_ring_and_changes_nothing_else() {
    for kind in Kind::ALL {
        for is_selected in [false, true] {
            let rest = faces(kind, State::Rest, is_selected);
            let focused = faces(kind, State::Focused, is_selected);
            assert_eq!(rest.outer_ring, None);
            assert_eq!(focused.outer_ring, Some(ACCENT));
            assert_eq!((rest.fill, rest.text), (focused.fill, focused.text));
            assert_eq!(rest.inner_ring, focused.inner_ring);
        }
    }
}

#[test]
fn what_is_selected_has_exactly_one_sign() {
    for kind in [Kind::Choice, Kind::Row, Kind::Picture] {
        let [other, chosen] = [false, true].map(|is| faces(kind, State::Rest, is));
        let signs = [
            chosen.fill != other.fill,
            chosen.inner_ring != other.inner_ring,
        ];
        assert_eq!(signs.iter().filter(|s| **s).count(), 1, "{kind:?}");
    }
}

/// A button is filled, a choice lies in a track, and what is on or off has a box.
#[test]
fn a_button_a_choice_and_a_box_differ_in_shape() {
    assert!(fill(Kind::Button, State::Rest, false).is_some());
    for is_on in [false, true] {
        assert_eq!(fill(Kind::OnOff, State::Rest, is_on), None);
    }
    assert_eq!(fill(Kind::Choice, State::Rest, false), None);
    let track = FIELD.contrast(CONTROL);
    assert!(track >= 1.3, "a track looks like a button: {track}");
}

#[test]
fn only_a_colour_that_would_disappear_has_an_edge() {
    for (colour, expected) in [
        (0x00_00_00, true),
        (0x1c_1c_1c, true),
        (0xff_ff_ff, false),
        (0x90_20_20, false),
        (0x77_77_77, false),
    ] {
        assert_eq!(
            needs_edge(Colour(colour), Surface::Panel),
            expected,
            "{colour:x}"
        );
    }
    assert!(!needs_edge(Colour(0x48_48_48), Surface::Panel));
    assert!(needs_edge(Colour(0x48_48_48), Surface::Selected));
}

/// Pages that still have values of their own.
const NOT_DONE: [&str; 20] = [
    "dropping.rs",
    "lib.rs",
    "drawing.rs",
    "turning.rs",
    "views/choose.rs",
    "views/colour.rs",
    "views/create.rs",
    "views/mixing.rs",
    "views/mod.rs",
    "views/model.rs",
    "views/offers.rs",
    "views/outline.rs",
    "views/paint.rs",
    "views/project.rs",
    "views/projects.rs",
    "views/refine.rs",
    "views/settings.rs",
    "views/shelf.rs",
    "views/shopping.rs",
    "views/step.rs",
];

/// Files with numbers and colours that do not come from the foundation: marks on pictures, and the
/// window buttons of Windows.
const OWN_NUMBERS: [&str; 3] = ["drawing.rs", "turning.rs", "chrome.rs"];

/// What a line sets by itself instead of taking it from the foundation.
fn own_values(line: &str, may_have_numbers: bool) -> Vec<String> {
    let mut found = vec![];
    let code = line.trim_start();
    if code.starts_with("//") {
        return found;
    }
    for method in [
        "border",
        "rounded",
        "text_size",
        "line_height",
        "font_weight",
        "opacity",
        "shadow",
    ] {
        for (at, _) in code.match_indices(&format!(".{method}")) {
            let name = name_at(&code[at + 1..]);
            let is_same = name == method || name.starts_with(&format!("{method}_"));
            if is_same && code[at + 1 + name.len()..].starts_with('(') {
                found.push(name.to_owned());
            }
        }
    }
    for (at, _) in code.match_indices('.') {
        let name = name_at(&code[at + 1..]);
        let Some((start, size)) = name.rsplit_once('_') else {
            continue;
        };
        let is_number = size.starts_with(|c: char| c.is_ascii_digit()) && size != "0";
        let is_named = matches!(size, "xs" | "sm" | "md" | "lg" | "xl");
        if (is_number || is_named)
            && start != "flex"
            && code[at + 1 + name.len()..].starts_with('(')
        {
            found.push(name.to_owned());
        }
    }
    if may_have_numbers {
        return found;
    }
    for call in ["rgb(", "rgba(", "hsla("] {
        found.extend(code.contains(call).then(|| call.to_owned()));
    }
    for (at, _) in code.match_indices("px(") {
        let rest = &code[at + 3..];
        let is_other = code[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_');
        if !is_other && rest.starts_with(|c: char| c.is_ascii_digit()) && !rest.starts_with("0.0)")
        {
            found.push(format!("px({}", rest.split(')').next().unwrap_or_default()));
        }
    }
    for (at, _) in code.match_indices("0x") {
        let digits = code[at + 2..].bytes().filter(|b| *b != b'_');
        if digits.take_while(u8::is_ascii_hexdigit).count() == 6 {
            found.push("0x…".into());
        }
    }
    let is_length =
        code.contains("const ") && [": f32 =", ": Pixels ="].iter().any(|t| code.contains(t));
    found.extend(is_length.then(|| code.to_owned()));
    found
}

fn name_at(text: &str) -> &str {
    let end = text.find(|c: char| !c.is_alphanumeric() && c != '_');
    &text[..end.unwrap_or(text.len())]
}

fn sources(folder: &Path, prefix: &str, all: &mut Vec<(String, String)>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let name = format!("{prefix}{}", path.file_name().unwrap().to_str().unwrap());
        if path.is_dir() {
            if name != "look" {
                sources(&path, &format!("{name}/"), all);
            }
        } else {
            all.push((name, fs::read_to_string(&path).unwrap()));
        }
    }
}

#[test]
fn pages_have_no_values_of_their_own() {
    let mut all = vec![];
    sources(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        "",
        &mut all,
    );
    assert!(all.len() > 30);
    for name in NOT_DONE.iter().chain(&OWN_NUMBERS) {
        assert!(all.iter().any(|(file, _)| file == name), "{name} is gone");
    }
    let mut faults = vec![];
    for (file, text) in &all {
        // Only the look of the window matters, and only places that draw have lengths.
        let is_drawn = file.starts_with("views/") || text.contains("look::");
        if !is_drawn {
            continue;
        }
        let text = text.split("#[cfg(test)]").next().unwrap();
        let may_have_numbers = OWN_NUMBERS.contains(&file.as_str());
        let lines = text.lines().enumerate();
        let own: Vec<_> = lines
            .flat_map(|(index, line)| {
                let own = own_values(line, may_have_numbers);
                own.into_iter()
                    .map(move |value| format!("{file}:{}: {value}", index + 1))
            })
            .collect();
        match (NOT_DONE.contains(&file.as_str()), own.is_empty()) {
            (false, false) => faults.extend(own),
            (true, true) => faults.push(format!("{file} is done: take it off the list")),
            _ => {}
        }
    }
    assert!(faults.is_empty(), "\n{}", faults.join("\n"));
}

#[test]
fn own_values_are_found() {
    for line in [
        ".gap_3()",
        ".p_6().child(x)",
        ".rounded(CORNER)",
        ".border_1()",
        ".border_color(x)",
        ".text_sm()",
        ".text_size(px(size))",
        ".font_weight(x)",
        ".shadow_md()",
        ".opacity(0.5)",
        ".w(px(420.0))",
        "div().bg(rgb(x))",
        "let grey = 0x1b_1b_1b;",
        "const PANEL: f32 = 420.0;",
    ] {
        assert!(!own_values(line, false).is_empty(), "{line}");
    }
    for line in [
        ".flex_1().min_w_0().size_full()",
        ".gap(GROUP).p(AROUND)",
        ".w(px(width)).min_h(px(0.0))",
        "// .gap_3() is not allowed",
        "const MOST: usize = 8;",
        "let border = rounded.0;",
    ] {
        assert_eq!(own_values(line, false), Vec::<String>::new(), "{line}");
    }
    assert!(own_values(".w(px(46.0))", true).is_empty());
}

/// The sheet shows every value and every element.
#[test]
fn the_sheet_is_complete() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"));
    let read = |file: &str| fs::read_to_string(folder.join(file)).unwrap();
    let sheet = read("tests/sheet/mod.rs");
    let shown: Vec<&str> = sheet
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .collect();
    let mut missing = vec![];
    for (file, start) in [
        ("src/look/foundation.rs", "pub const "),
        ("src/look/elements.rs", "pub fn "),
        ("src/look/colours.rs", "pub fn "),
    ] {
        let source = read(file);
        let names = source.lines().filter_map(|line| line.strip_prefix(start));
        let names: Vec<_> = names.map(name_at).collect();
        assert!(names.len() > 10, "{file}");
        // These two are only used by the elements.
        let names = names
            .iter()
            .filter(|n| !["faces", "needs_edge"].contains(n));
        missing.extend(names.filter(|n| !shown.contains(n)).map(|n| n.to_string()));
    }
    assert!(missing.is_empty(), "not on the sheet: {missing:?}");
}
