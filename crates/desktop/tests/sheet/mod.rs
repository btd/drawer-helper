//! One sheet with all values and all elements in all their states, drawn by the elements of the
//! app. Only for looking at it, so its texts are not translated.

use std::sync::Arc;

use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Div, Entity, IntoElement, Pixels, Render,
    RenderImage, ScrollHandle, SharedString, Window,
    component::input::{InputState, TextareaState},
    div,
    prelude::*,
    px,
};
use image::{Frame, RgbaImage};
use paint_core::{
    catalogue::ResolvedPaint,
    colour::{Colour as Given, Lab},
    plan::Tones,
};
use paint_desktop::{
    icons::IconName,
    look::{
        colours::{
            MixCard, Picture, Room, card, colour, colour_button, dot, mix_card, needs_edge, paint,
            paint_card, paint_tick_card, paint_to_buy, paint_to_refine, pair, picture_card,
            preview, preview_row, project_card, row, thumbnail, tick_card, tile, tones,
            wide_colour, with_button,
        },
        elements::*,
        foundation::*,
        start,
    },
    words::{LANGUAGES, Words},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Foundation,
    Elements,
    Colours,
}

impl Part {
    pub const ALL: [Self; 3] = [Self::Foundation, Self::Elements, Self::Colours];

    pub fn name(self) -> &'static str {
        match self {
            Self::Foundation => "sheet-foundation",
            Self::Elements => "sheet-elements",
            Self::Colours => "sheet-colours",
        }
    }

    pub fn height(self) -> f32 {
        match self {
            Self::Foundation => 1460.0,
            Self::Elements => 1800.0,
            Self::Colours => 3640.0,
        }
    }
}

pub struct Sheet {
    part: Part,
    words: Words,
    paints: Vec<ResolvedPaint>,
    pictures: Vec<Arc<RenderImage>>,
    empty: Entity<InputState>,
    typed: Entity<InputState>,
    tall: Entity<TextareaState>,
    scroll: ScrollHandle,
}

/// Looks a little like a render of a miniature.
fn miniature(cloak: [u8; 3], turn: f32) -> Arc<RenderImage> {
    let picture = RgbaImage::from_fn(300, 400, |x, y| {
        let (x, y) = (x as f32 / 300.0 - 0.5, y as f32 / 400.0);
        let light = 1.0 - (x + 0.2 * turn).abs() * 1.4;
        let is_head = x.powi(2) + ((y - 0.24) * 1.3).powi(2) < 0.012;
        let is_cloak = y > 0.33 && y < 0.82 && x.abs() < 0.08 + (y - 0.33) * 0.5;
        let is_base = (x / 0.36).powi(2) + ((y - 0.84) / 0.07).powi(2) < 1.0;
        let [r, g, b] = if is_head {
            [205, 160, 130]
        } else if is_cloak {
            cloak
        } else if is_base {
            [70, 62, 52]
        } else {
            return image::Rgba([150, 150, 154, 255]);
        };
        // The window needs the channels in this order.
        let of = |v: u8| (f32::from(v) * light.clamp(0.25, 1.0)) as u8;
        image::Rgba([of(b), of(g), of(r), 255])
    });
    Arc::new(RenderImage::new(vec![Frame::new(picture)]))
}

fn lab(hex: &str) -> Lab {
    Given::Hex(hex.into()).lab()
}

impl Sheet {
    pub fn new(
        part: Part,
        paints: Vec<ResolvedPaint>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut line = |text: &'static str| {
            cx.new(|cx| {
                let state = InputState::new(window, cx);
                state
                    .default_value(text)
                    .placeholder("Name or code of a paint")
            })
        };
        let (empty, typed) = (line(""), line("Bloody Red"));
        let tall = cx
            .new(|cx| TextareaState::new(window, cx).default_value("Varnish it before the wash."));
        Self {
            part,
            words: Words::new(&LANGUAGES[0]),
            paints,
            pictures: vec![
                miniature([140, 30, 36], 0.0),
                miniature([40, 60, 140], 1.0),
                miniature([60, 110, 60], -1.0),
            ],
            empty,
            typed,
            tall,
            scroll: ScrollHandle::new(),
        }
    }

    fn paint(&self, code: &str) -> &ResolvedPaint {
        let paint = self.paints.iter().find(|p| p.code == code);
        paint.expect("is in the catalogue")
    }

    fn picture(&self, index: usize) -> Picture {
        Picture::Shown(self.pictures[index].clone())
    }
}

fn across() -> Div {
    div().flex().flex_wrap().items_start().min_w_0()
}

fn down() -> Div {
    div().flex().flex_col().min_w_0()
}

fn group(name: &str, content: impl IntoElement) -> Div {
    panel()
        .child(panel_heading(name.to_owned(), vec![]))
        .child(content)
}

/// A value with its name and use.
fn value(name: &str, what: impl Into<SharedString>, shown: impl IntoElement) -> Div {
    let what = what.into();
    let texts = down()
        .child(name_of(name))
        .when(!what.is_empty(), |d| d.child(small(what)));
    down().gap(GROUP).child(shown).child(texts)
}

fn name_of(content: &str) -> impl IntoElement + use<> {
    name(content.to_owned())
}

fn points(value: Pixels) -> String {
    format!("{}", f32::from(value))
}

fn foundation() -> Div {
    let colours = [
        ("Ground", GROUND, "Behind all panels"),
        ("Panel", PANEL, "Areas with content, cards"),
        ("Over all", OVER_ALL, "Bar, menus, messages"),
        ("Control", CONTROL, "Buttons, marks"),
        ("Pointer on it", HOVER, "Under the pointer"),
        ("Selected", SELECTED, "Chosen row or value"),
        ("Field", FIELD, "Text fields, tracks"),
        ("Line", LINE, "Between groups, rarely"),
        ("Edge", EDGE, "Around hidden colours"),
        ("Quiet text", QUIET, "What explains"),
        ("Text", TEXT, "What is read first"),
        ("Accent", ACCENT, "Focus, current picture"),
    ];
    let colours = colours.into_iter().map(|(name, colour, what)| {
        let field = div()
            .h(COLOUR_MEDIUM)
            .rounded(CORNER)
            .bg(colour)
            .when(needs_edge(colour, Surface::Panel), |d| {
                d.border(THIN).border_color(EDGE)
            });
        let what = format!("#{:06x}. {what}", colour.0);
        value(name, what, field).w(px(205.0))
    });
    let styles = [
        (
            Style::Large,
            "Large",
            "Name of the place or area, number of drops",
        ),
        (
            Style::Heading,
            "Heading",
            "Names of groups, and of paints in a recipe",
        ),
        (Style::Normal, "Normal", "Everything else"),
        (Style::Small, "Small", "Only secondary lines"),
    ];
    let styles = styles.map(|(style, name, what)| {
        let [size, line] = style.size();
        let example = style
            .on(div())
            .child(normal_in(style, "Red cloak, 3 drops"));
        across()
            .items_center()
            .gap(AROUND)
            .child(div().w(px(260.0)).child(example))
            .child(small(format!("{name}, {size} / {line}. {what}")))
    });
    let strong = across()
        .items_center()
        .gap(AROUND)
        .child(div().w(px(260.0)).child(name_of("Red cloak, 3 drops")))
        .child(small(format!("Normal for names, weight {}", STRONG.0)));
    let distances = [
        ("Tight", TIGHT, "Lines that belong together"),
        ("Group", GROUP, "Elements of one group, panels"),
        ("Inside", INSIDE, "Inside cards and buttons"),
        ("Around", AROUND, "Inside panels"),
        ("Apart", APART, "Between groups"),
    ];
    let distances = distances.map(|(name, distance, what)| {
        let block = || div().w(APART).h(FACE).rounded(CORNER_SMALL).bg(SELECTED);
        let shown = div().flex().gap(distance).child(block()).child(block());
        let what = format!("{}. {what}", points(distance));
        value(name, what, shown).w(px(240.0))
    });
    let corners = [
        ("Small", CORNER_SMALL, "Dots, marks"),
        ("Normal", CORNER, "Buttons, fields, colours, pictures"),
        ("Large", CORNER_LARGE, "Panels, cards, messages"),
    ];
    let corners = corners.map(|(name, corner, what)| {
        let shown = div().size(COLOUR_SMALL).rounded(corner).bg(SELECTED);
        value(name, format!("{}. {what}", points(corner)), shown).w(px(205.0))
    });
    let sizes = [
        ("Icon", ICON),
        ("Dot", DOT),
        ("Button", FACE),
        ("To press", PRESS),
        ("Colour", COLOUR_SMALL),
        ("Sign", SIGN),
        ("Drops", DROPS),
        ("Row", ROW),
        ("Preview", PREVIEW),
        ("Colour", COLOUR_MEDIUM),
        ("Colour", COLOUR_LARGE),
        ("Tall field", TALL_FIELD),
        ("Thumbnail", THUMBNAIL),
        ("Card to tick", TICK_CARD),
        ("Card", CARD_PICTURE),
    ];
    let sizes = sizes.map(|(name, size)| {
        let shown = div().w(APART).h(size).rounded(CORNER_SMALL).bg(SELECTED);
        value(name, points(size), shown).w(px(96.0))
    });
    let widths = [
        ("Name", NAME),
        ("Narrow side", SIDE_NARROW),
        ("Card", CARD),
        ("Wide side", SIDE_WIDE),
        ("Low picture", PICTURE_LOW),
        ("Smallest window", SMALLEST),
        ("Column", COLUMN),
        ("Middle window", MIDDLE),
        ("Wide window", WIDE),
    ];
    let widths = widths.map(|(name, width)| {
        let shown = div().w(width).h(TIGHT).rounded(CORNER_SMALL).bg(SELECTED);
        across()
            .items_center()
            .gap(INSIDE)
            .child(shown)
            .child(small(format!("{name} {}", points(width))))
    });
    let rings = format!(
        "Ring {}, gap between two rings {}, thin edge and line {}.",
        points(RING),
        points(RING_GAP),
        points(THIN)
    );
    let text = down().gap(INSIDE).children(styles).child(strong);
    down()
        .gap(GROUP)
        .child(group("Colours", across().gap(AROUND).children(colours)))
        .child(
            div()
                .flex()
                .gap(GROUP)
                .child(group("Text", text).flex_1())
                .child(
                    group(
                        "Corners",
                        across().gap(AROUND).children(corners).child(small(rings)),
                    )
                    .flex_1(),
                ),
        )
        .child(group("Distances", across().gap(AROUND).children(distances)))
        .child(group(
            "Sizes",
            down()
                .gap(AROUND)
                .child(across().items_end().gap(AROUND).children(sizes))
                .child(down().gap(TIGHT).children(widths)),
        ))
}

fn normal_in(style: Style, content: &str) -> AnyElement {
    let content = content.to_owned();
    match style {
        Style::Large => large(content).into_any_element(),
        Style::Heading => heading(content).into_any_element(),
        Style::Normal => normal(content).into_any_element(),
        Style::Small => small(content).into_any_element(),
    }
}

/// The states of an element in columns.
fn states(name: &str, rule: &str, shown: Vec<AnyElement>) -> Div {
    let about = down()
        .w(SIDE_NARROW)
        .flex_none()
        .when(!name.is_empty(), |d| d.child(name_of(name)))
        .when(!rule.is_empty(), |d| d.child(small(rule.to_owned())));
    let shown = shown
        .into_iter()
        .map(|e| div().flex().flex_1().min_w_0().child(e));
    div()
        .flex()
        .items_center()
        .gap(AROUND)
        .child(about)
        .children(shown)
}

fn nothing() -> AnyElement {
    div().into_any_element()
}

/// At rest, under the pointer, pressed and with the focus.
fn all_states(name: &str, draw: impl Fn(String, bool) -> AnyElement) -> Vec<AnyElement> {
    let id = |what: &str| format!("{name}-{what}");
    let mut all: Vec<_> = State::ALL
        .into_iter()
        .map(|state| posed(state, || draw(id(&format!("{state:?}")), false)))
        .collect();
    all.push(posed(State::Rest, || draw(id("selected"), true)));
    all.push(posed(State::Focused, || draw(id("both"), true)));
    all
}

/// For an element that is never selected.
fn four_states(name: &str, draw: impl Fn(String) -> AnyElement) -> Vec<AnyElement> {
    let mut all = all_states(name, |id, _| draw(id));
    all.truncate(4);
    all.extend([nothing(), nothing()]);
    all
}

impl Sheet {
    fn elements(&self, window: &mut Window, cx: &mut App) -> Div {
        let under_pointer = tooltip("Close".into())(window, cx);
        let (window, cx) = (&*window, &*cx);
        let red = Some(lab("#8c1e24"));
        let heads = [
            "At rest",
            "Pointer on it",
            "Pressed",
            "Focus",
            "Selected",
            "Selected, focus",
        ];
        let heads = heads.map(|head| small(head).into_any_element());
        let buttons = down()
            .gap(INSIDE)
            .child(states("", "", heads.into()))
            .child(states(
                "Main button",
                "At most one per place",
                four_states("main", |id| {
                    main_button(id, IconName::Plus, "Add area", cx).into_any_element()
                }),
            ))
            .child(states(
                "Normal button",
                "Everything that changes something",
                four_states("button", |id| {
                    button(id, IconName::Pencil, "Change", cx).into_any_element()
                }),
            ))
            .child(states(
                "Plus and minus",
                "Pressed often, so it is larger",
                four_states("sign", |id| {
                    sign_button(id, "One drop more", "+", cx).into_any_element()
                }),
            ))
            .child(states(
                "Quiet button",
                "Top bar, heading, bar on a picture, message",
                four_states("quiet", |id| {
                    quiet_button(id, IconName::Palette, "Shelf", cx).into_any_element()
                }),
            ))
            .child(states(
                "Button without text",
                "Its name appears under the pointer",
                four_states("bare", |id| {
                    bare_button(id, IconName::X, "Close", cx).into_any_element()
                }),
            ))
            .child(states(
                "Choice",
                "In a dark track",
                all_states("choice", |id, is| {
                    choices("View", [choice(id, "Painted", is, cx)]).into_any_element()
                }),
            ))
            .child(states(
                "On or off",
                "Ticked or empty, never filled",
                all_states("toggle", |id, is| {
                    toggle(id, "Optional", is, cx).into_any_element()
                }),
            ))
            .child(states(
                "Row",
                "For lists such as the areas",
                all_states("row", |id, is| {
                    row(&self.words, id, red, "Cloak", is, cx)
                        .flex_1()
                        .into_any_element()
                }),
            ));
        let find = |id, state| field(id, "Find", IconName::Search, state, window, cx);
        let fields = across()
            .gap(AROUND)
            .child(value("Text field", "Empty", find("empty", &self.empty)).w(CARD))
            .child(value("Text field", "Filled", find("typed", &self.typed)).w(CARD))
            .child(
                posed(State::Focused, || {
                    value("Text field", "Focus", find("focused", &self.typed))
                })
                .w(CARD),
            )
            .child(
                value(
                    "Field for several lines",
                    "For notes",
                    tall_field("tall", "Note", &self.tall, window, cx),
                )
                .w(CARD),
            );
        let view = |id: &'static str, label: &'static str, is| choice(id, label, is, cx);
        let settings = across()
            .gap(APART)
            .child(named_choices(
                "Colours",
                [
                    view("auto", "Automatic", true),
                    view("one", "One", false),
                    view("three", "Shadow, base, highlight", false),
                ],
            ))
            .child(choices(
                "Language",
                [
                    choice_shown_as("en", "English", "EN", true, cx),
                    choice_shown_as("ru", "Русский", "RU", false, cx),
                ],
            ));
        let views = choices(
            "View",
            [
                view("painted", "Painted", true),
                view("original", "Original", false),
                view("grey", "Black and white", false),
                view("plan", "Plan in black and white", false),
            ],
        );
        let tools = choices(
            "Tool",
            [
                view("add", "Add", true),
                view("away", "Take away", false),
                view("draw", "Draw", false),
            ],
        );
        let beside = vec![
            quiet_button("undo", IconName::Undo2, "Undo", cx),
            quiet_button("larger", IconName::ZoomIn, "Larger", cx),
            quiet_button("smaller", IconName::ZoomOut, "Smaller", cx),
        ];
        let bars = across()
            .items_center()
            .gap(APART)
            .child(bar(Some(views), vec![]))
            .child(bar(Some(tools), beside));
        let messages = across()
            .gap(AROUND)
            .child(
                message(
                    IconName::Undo2,
                    "The area was removed.",
                    None,
                    vec![
                        quiet_button("take-back", IconName::Undo2, "Undo", cx),
                        bare_button("close-message", IconName::X, "Close", cx),
                    ],
                )
                .w(COLUMN),
            )
            .child(
                message(
                    IconName::ImageOff,
                    "The picture cannot be read.",
                    Some("front.png is damaged.".into()),
                    vec![],
                )
                .w(COLUMN),
            );
        let heading = panel_heading(
            "Panel with its heading",
            vec![quiet_button("edit", IconName::Pencil, "Edit", cx)],
        );
        let handle = &self.scroll;
        let scrolled = scrolled_panel(
            "scrolled",
            handle,
            down().child(note("A panel whose content scrolls.")),
        );
        let short = button_shown_as("add-red", IconName::Plus, "Add Bloody Red", "Add", cx);
        let picture = picture_panel().h(CARD_PICTURE).child(
            posed(State::Focused, || {
                work_picture("work", "A picture to work in", cx)
            })
            .child(normal("A picture to work in")),
        );
        let covered = cover(IconName::Image, "Add 2 pictures");
        let covered = div().relative().h(CARD_PICTURE).child(covered);
        let places = div()
            .flex()
            .gap(GROUP)
            .child(picture.flex_1())
            .child(covered.flex_1());
        let own = panel()
            .child(heading)
            .child(normal("Normal text, such as a sentence that is read once."))
            .child(note("Quiet text explains or repeats."))
            .child(line())
            .child(
                across()
                    .gap(GROUP)
                    .child(mark("Not owned"))
                    .child(mark("Rough colour"))
                    .child(icon(IconName::Droplets, TEXT)),
            );
        down()
            .gap(GROUP)
            .child(group("What can be pressed, and what is chosen", buttons))
            .child(group("Fields", fields))
            .child(group("Choices with and without a name", settings))
            .child(group("Bar on a picture", bars))
            .child(group("Messages", messages))
            .child(group(
                "Name under the pointer",
                across().child(under_pointer),
            ))
            .child(own)
            .child(scrolled)
            .child(across().gap(GROUP).child(short))
            .child(places)
    }

    fn colours(&self, cx: &App) -> Div {
        let words = &self.words;
        let samples = [
            ("Red", Some("#8c1e24")),
            ("White", Some("#ffffff")),
            ("Middle grey", Some("#777777")),
            ("Like selected", Some("#454545")),
            ("Like the panel", Some("#1c1c1c")),
            ("Black", Some("#000000")),
            ("None", None),
        ];
        let on = Surface::Panel;
        let all = samples.map(|(name, hex)| {
            let given = hex.map(lab);
            let shown = across()
                .items_end()
                .gap(GROUP)
                .child(colour(words, given, COLOUR_MEDIUM, on))
                .child(colour(words, given, COLOUR_SMALL, on))
                .child(dot(given, on));
            value(name, hex.unwrap_or("Crossed out"), shown).w(px(170.0))
        });
        let surfaces = Surface::ALL.map(|surface| {
            let shown = ["#000000", "#333333", "#454545", "#ffffff"]
                .map(|hex| colour(words, Some(lab(hex)), COLOUR_SMALL, surface));
            let shown = div()
                .flex()
                .gap(TIGHT)
                .p(INSIDE)
                .rounded(CORNER)
                .bg(surface.colour())
                .children(shown);
            value(&format!("{surface:?}"), "The same four colours", shown)
        });
        let two = |a: &str, b: &str| {
            let halves = [("Your mix".into(), lab(a)), ("Wanted".into(), lab(b))];
            pair(words, halves, COLOUR_LARGE, on).w(px(240.0))
        };
        let pairs = across()
            .gap(AROUND)
            .child(value("A little different", "", two("#8c1e24", "#96262a")))
            .child(value("Different", "", two("#8c1e24", "#a8483a")))
            .child(value("The same", "", two("#8c1e24", "#8c1e24")))
            .child(value("Dark", "", two("#141414", "#20222a")));
        let three = Tones {
            shadow: Some(lab("#4e1016")),
            highlight: Some(lab("#c04a44")),
            ..Tones::plain(lab("#8c1e24"))
        };
        let five = Tones {
            dry_brush: Some(lab("#d06a60")),
            edges: Some(lab("#e89a8c")),
            ..three
        };
        let one = Tones::plain(lab("#2c3c60"));
        let areas = across()
            .gap(AROUND)
            .child(
                value(
                    "Three tones",
                    "Shadow, base, highlight",
                    tones(Some(&three), COLOUR_LARGE, on),
                )
                .w(CARD),
            )
            .child(
                value(
                    "Five tones",
                    "With dry brush and edges",
                    tones(Some(&five), COLOUR_LARGE, on),
                )
                .w(CARD),
            )
            .child(
                value(
                    "One tone",
                    "For small areas",
                    tones(Some(&one), COLOUR_LARGE, on),
                )
                .w(CARD),
            )
            .child(value("No colour yet", "", tones(None, COLOUR_LARGE, on)).w(CARD))
            .child(
                value(
                    "Over the full width",
                    "",
                    wide_colour(words, Some(lab("#c8a040")), COLOUR_LARGE, on),
                )
                .w(CARD),
            );
        let mut missing = self.paint("72.008").clone();
        missing.owned = false;
        missing.rough = true;
        let recipe = across()
            .gap(APART)
            .child(paint(words, self.paint("72.021"), Some(5)).w(CARD))
            .child(paint(words, &missing, Some(12)).w(CARD))
            .child(paint_to_buy(words, &missing).w(CARD))
            .child(paint_to_refine(words, self.paint("72.021")).w(CARD));
        let previews = |name: &str, picture: &dyn Fn() -> Picture| {
            let shown = all_states(name, |id, is| {
                preview(id, name.to_owned(), picture(), is, cx).into_any_element()
            });
            states(name, "", shown)
        };
        let row_of = [
            preview(
                "overview",
                "Overview",
                Picture::Icon(IconName::Layers),
                false,
                cx,
            ),
            preview("front", "Front", self.picture(0), true, cx),
            preview("left", "Left", self.picture(1), false, cx),
            preview("right", "Right", self.picture(2), false, cx),
            preview("loading", "Loading", Picture::Waiting, false, cx),
            preview("damaged", "Damaged", Picture::Damaged, false, cx),
            preview(
                "more",
                "Add picture",
                Picture::Icon(IconName::Plus),
                false,
                cx,
            ),
        ];
        let row_of = states(
            "As a row",
            "One is chosen",
            vec![preview_row(&self.scroll, "Picture", row_of.into()).into_any_element()],
        );
        let cards = |state: State, id: &str, is| {
            let shown = self.paint(id);
            let label = shown.name.clone();
            posed(state, || {
                paint_card(words, format!("{id}-{state:?}-{is}"), label, shown, is, cx).w(CARD)
            })
        };
        let shelf = across()
            .gap(AROUND)
            .child(cards(State::Rest, "72.021", false))
            .child(cards(State::Hovered, "72.001", false))
            .child(cards(State::Rest, "72.023", true))
            .child(cards(State::Focused, "72.051", false))
            .child({
                let unused = ResolvedPaint {
                    owned: true,
                    in_use: false,
                    ..self.paint("72.085").clone()
                };
                let label = format!("{}, {DIMMED}", unused.name);
                paint_card(words, "unused", label, &unused, false, cx).w(CARD)
            })
            .children([false, true].map(|is| {
                let shown = self.paint("72.021");
                let id = format!("tick-paint-{is}");
                let about = is.then(|| "For the mix".into());
                paint_tick_card(words, id, shown.name.clone(), shown, is, about, cx).w(CARD)
            }))
            .children([None, Some(false), Some(true)].map(|is| {
                let shown = MixCard {
                    colour: self.paint("72.021").lab().unwrap(),
                    parts: vec!["2 drops Magic Blue".into(), "1 drop Dead White".into()],
                    about: is.map(|_| "Measured already".into()),
                    lines: 3,
                };
                mix_card(words, format!("mix-{is:?}"), shown, is, cx).w(CARD)
            }));
        let project =
            |id: &'static str, title: &'static str, about: Option<&'static str>, picture| {
                project_card(id, title, title, about.map(Into::into), picture, cx).w(CARD)
            };
        let projects = across()
            .gap(AROUND)
            .child(project("knight", "Knight", None, self.picture(0)))
            .child(posed(State::Hovered, || {
                project("elf", "Elf", Some("Finished"), self.picture(1))
            }))
            .child(project(
                "orc",
                "Orc",
                Some("No areas yet"),
                Picture::Damaged,
            ))
            .child(posed(State::Focused, || {
                project("mage", "Mage", None, self.picture(2))
            }));
        let used = across()
            .gap(AROUND)
            .children(["#8c1e24", "#2c3c60", "#c8a040"].map(|hex| {
                let shown = colour(words, Some(lab(hex)), COLOUR_SMALL, on);
                colour_button(format!("colour-of-{hex}"), hex, hex == "#2c3c60", shown, cx)
            }));
        let in_recipe = || {
            let colour = colour(words, Some(lab("#8c1e24")), COLOUR_MEDIUM, Surface::Control);
            let paint = paint(words, self.paint("72.021"), Some(5)).flex_1();
            across().gap(INSIDE).child(colour).child(paint)
        };
        let recipes = across().gap(AROUND).children([true, false].map(|is_used| {
            let id = format!("recipe-{is_used}");
            card(id, "Recipe", is_used, in_recipe(), cx).w(SIDE_WIDE)
        }));
        let recipes = recipes.child(tile(in_recipe()).w(SIDE_WIDE));
        let hidden = "Will not show on this colour";
        let tick_room = Room {
            texts: vec![("Edges".into(), Some(hidden.into()))],
            has_button: false,
        };
        let button_room = Room {
            texts: vec![("Edges".into(), Some("In places".into()))],
            has_button: true,
        };
        let tick = |state: State, title: &'static str, about: Option<&'static str>, picture, is| {
            let id = format!("tick-{title}-{state:?}-{is}");
            posed(state, || {
                let about = about.map(Into::into);
                tick_card(id, title, about, picture, is, &tick_room, cx)
            })
        };
        let below = [State::Rest, State::Hovered, State::Pressed, State::Focused].map(|state| {
            posed(state, || {
                let id = format!("places-{state:?}");
                card_button(id, IconName::Brush, "Only in places", cx)
            })
        });
        let below = below.into_iter().enumerate().map(|(number, button)| {
            let about = (number % 2 == 0).then(|| "In places".into());
            let id = format!("with-button-{number}");
            let card = tick_card(id, "Edges", about, self.picture(0), true, &button_room, cx);
            with_button(card, Some(button))
        });
        let ticks = across()
            .items_start()
            .gap(AROUND)
            .child(tick(State::Rest, "Layers", None, self.picture(0), false))
            .child(tick(State::Hovered, "Layers", None, self.picture(0), false))
            .child(tick(State::Pressed, "Layers", None, self.picture(0), false))
            .child(tick(State::Focused, "Layers", None, self.picture(0), false))
            .child(tick(
                State::Rest,
                "Dry brush",
                Some("Suggested"),
                self.picture(1),
                true,
            ))
            .child(tick(
                State::Focused,
                "Dry brush",
                Some("Suggested"),
                self.picture(1),
                true,
            ))
            .child(tick(
                State::Rest,
                "Edges",
                Some(hidden),
                self.picture(2),
                false,
            ))
            .child(tick(State::Rest, "Edges", None, Picture::Waiting, false));
        let amount = |state: State, title: &'static str, number, is| {
            let id = format!("amount-{title}-{state:?}-{is}");
            posed(state, || {
                picture_card(
                    id,
                    title,
                    None,
                    self.picture(number),
                    is,
                    &Room::default(),
                    cx,
                )
            })
        };
        let amounts = across()
            .items_start()
            .gap(AROUND)
            .child(amount(State::Rest, "A little", 0, false))
            .child(amount(State::Hovered, "A little", 0, false))
            .child(amount(State::Focused, "A little", 0, false))
            .child(amount(State::Rest, "Some", 1, true))
            .child(amount(State::Focused, "Some", 1, true))
            .child(amount(State::Rest, "A lot", 2, false));
        let inside = across()
            .gap(APART)
            .child(value("Colours to press", "One is chosen", used))
            .child(value("Cards inside a panel", "One is chosen", recipes))
            .child(value("Beside a text", "", thumbnail(self.picture(1))));
        down()
            .gap(GROUP)
            .child(group("What can be chosen inside a panel", inside))
            .child(group("Colour", across().gap(AROUND).children(all)))
            .child(group(
                "An edge only where a colour would disappear",
                across().gap(AROUND).children(surfaces),
            ))
            .child(
                div()
                    .flex()
                    .gap(GROUP)
                    .child(group("Two colours that touch", pairs).flex_1()),
            )
            .child(group("Colours of an area", areas))
            .child(group("Paints in a recipe and in a shopping list", recipe))
            .child(group(
                "Previews",
                down()
                    .gap(APART)
                    .child(row_of)
                    .child(previews("Picture", &|| self.picture(0))),
            ))
            .child(group("Highlights to switch on or off", ticks))
            .child(group(
                "A button inside such a card",
                across().items_start().gap(AROUND).children(below),
            ))
            .child(group("How much of an effect", amounts))
            .child(group("Paints on the shelf", shelf).bg(GROUND))
            .child(group("Projects", projects).bg(GROUND))
    }
}

impl Render for Sheet {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        start();
        let content = match self.part {
            Part::Foundation => foundation(),
            Part::Elements => self.elements(window, cx),
            Part::Colours => self.colours(cx),
        };
        Style::Normal
            .on(div())
            .size_full()
            .p(AROUND)
            .bg(GROUND)
            .text_color(TEXT)
            .child(content)
    }
}
