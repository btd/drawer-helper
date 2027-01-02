//! The places of the app, and the parts around them. Texts come from [`Words`](crate::words::Words).

use gpui_kit::{Context, Div, ScrollHandle, Window, WindowControlArea, div, prelude::*};
use paint_core::{catalogue::ResolvedPaint, plan::PlanStep};

use crate::{
    Desk, Shown,
    chrome::{BAR, Chrome},
    icons::IconName,
    look::{
        colours::Picture,
        elements::{
            Pressable, bare_button, choice_shown_as, choices, large, message, normal, note,
            quiet_button, scrolled_panel, small,
        },
        foundation::*,
        paints::Sample,
    },
    state::{Notice, Place},
    words::{LANGUAGES, Told},
    work::PictureSize,
};

mod choose;
mod colour;
mod create;
mod effect;
mod mixing;
mod model;
mod offers;
mod outline;
mod paint;
mod project;
mod projects;
mod refine;
mod replace;
mod settings;
mod shelf;
mod shopping;
mod step;
mod swatch_sheet;
mod ways;

/// What was not possible, and below it what the system or the file reports.
fn told(told: Told) -> Div {
    let detail = told.detail.map(small);
    column().child(normal(told.text)).children(detail)
}

/// Something to pay attention to, with quiet buttons for what can be done.
fn warning(about: impl Into<Told>, actions: Vec<Pressable>) -> Div {
    let Told { text, detail } = about.into();
    let detail = detail.map(Into::into);
    message(IconName::TriangleAlert, text, detail, actions).flex_none()
}

/// What was done, with a way back.
fn done(text: String, actions: Vec<Pressable>) -> Div {
    message(IconName::Info, text, None, actions).flex_none()
}

/// The colour of a step that is painted with one paint as it is.
fn planned(step: &PlanStep, paint: &ResolvedPaint) -> Sample {
    Sample {
        colour: step.planned_colour,
        look: paint.look,
    }
}

fn column() -> Div {
    div().flex().flex_col().min_w_0()
}

fn row() -> Div {
    div().flex().items_center().min_w_0()
}

/// Buttons side by side, in several lines if they do not fit.
fn buttons() -> Div {
    row().flex_wrap().gap(GROUP)
}

/// Things that belong to the title above them.
fn group() -> Div {
    column().gap(GROUP)
}

/// A field below its name.
fn named(label: String, field: Div) -> Div {
    column().gap(TIGHT).child(note(label)).child(field)
}

/// What is between the top bar and the line at the bottom: panels with the ground between them.
fn page() -> Div {
    div().flex_1().min_h_0().flex().gap(GROUP).px(GROUP)
}

/// One panel over the whole page, whose content is not wider than what can be read well.
fn one_panel(id: &'static str, handle: &ScrollHandle, content: Div) -> Div {
    page().child(scrolled_panel(id, handle, content.max_w(COLUMN)).flex_1())
}

/// Cards in columns of one width, also in the last row.
fn cards(cards: Vec<Div>) -> Div {
    const MOST: usize = 6;
    let card = |card: Div| card.flex_1().min_w(CARD);
    // Rows that only have these take no space, so the space between rows belongs to the cards.
    let fill = (0..MOST).map(|_| card(div()).h_0());
    let cards = cards.into_iter().map(|own| card(own).mb(AROUND));
    let all = div().flex().flex_wrap().gap_x(AROUND).mb(-AROUND);
    div().child(all.children(cards).children(fill))
}

fn in_the_middle(content: impl IntoElement) -> Div {
    let space = div().flex_1().min_h_0().w_full().flex();
    space.items_center().justify_center().child(content)
}

/// A picture to work in, and beside or below it what is asked.
fn beside(picture: Div, panel: Div, window: &Window) -> Div {
    split(picture, panel, 0.42, window)
}

/// `share` is that of the height for the picture when it is above the panel.
fn split(picture: Div, panel: Div, share: f32, window: &Window) -> Div {
    let space = window.viewport_size();
    if space.width >= WIDE {
        let panel = panel.flex_none().w(SIDE_WIDE).h_full();
        return page().child(picture.flex_1().h_full()).child(panel);
    }
    let picture = picture.flex_none().h(space.height * share);
    page().flex_col().child(picture).child(panel.flex_1())
}

/// A name that is longer than this loses its middle, because names of files differ at both ends.
fn shortened(name: &str) -> String {
    const MOST: usize = 40;
    let chars: Vec<char> = name.chars().collect();
    if chars.len() <= MOST {
        return name.to_owned();
    }
    let half = MOST / 2;
    let mut start: String = chars[..half].iter().collect();
    let end: String = chars[chars.len() - half + 1..].iter().collect();
    start.push('…');
    start + &end
}

impl Desk {
    pub(crate) fn top_bar(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let is_step = self.state.place == Place::Step;
        let back = self.state.back().map(|place| {
            let name = match place {
                Place::Project if is_step && !self.is_only_step() => self.area_of_step(),
                Place::Step | Place::Mixing => self.step_name(),
                Place::Projects => self.words.get("projects"),
                Place::Project | Place::Outline => self.open_name(),
                Place::Effect => self.effect_name(),
                Place::Shelf => self.words.get("shelf"),
                Place::Colour => self.words.get("mix-colour"),
                Place::Refine => self.words.get("refine-colours"),
                Place::Sheet => self.words.get("swatch-sheet"),
                Place::Create => self.words.get("new-project"),
                Place::Model => self.words.get("model"),
                Place::Settings => self.words.get("edit-project"),
                Place::Shopping => self.words.get("shopping-list"),
            };
            let label = self.words.with("back-to", [("place", name.into())]);
            quiet_button("back", IconName::ChevronLeft, label, cx)
                .on_click(cx.listener(move |desk, _, window, cx| desk.go(place, window, cx)))
        });
        let name = match self.state.place {
            Place::Projects => self.words.get("projects"),
            Place::Project | Place::Outline | Place::Effect => self.open_name(),
            Place::Create => self.words.get("new-project"),
            Place::Model => self.words.get("model"),
            Place::Settings => self.words.get("edit-project"),
            Place::Shelf => self.words.get("shelf"),
            Place::Colour => self.words.get("mix-colour"),
            Place::Refine => self.refine_title(),
            Place::Sheet => self.words.get("swatch-sheet"),
            Place::Step => self.step_name(),
            Place::Shopping => self.words.get("shopping-list"),
            Place::Mixing if self.state.is_free_mix() => self.words.get("mix-any"),
            Place::Mixing => {
                let args = [("step", self.step_name().into())];
                self.words.with("mix-yourself", args)
            }
        };
        let has_shelf = matches!(
            self.state.place,
            Place::Projects
                | Place::Project
                | Place::Outline
                | Place::Effect
                | Place::Step
                | Place::Mixing
                | Place::Shopping
        ) && !self.state.is_free_mix();
        let has_list = matches!(self.state.place, Place::Projects | Place::Project);
        let list = has_list.then(|| {
            quiet_button(
                "shopping-list",
                IconName::ShoppingCart,
                self.words.get("shopping-list"),
                cx,
            )
            .on_click(cx.listener(|desk, _, window, cx| desk.open_shopping(window, cx)))
        });
        let can_edit = self.state.place == Place::Project && self.stored().is_some();
        let edit = can_edit.then(|| {
            quiet_button("edit-project", IconName::Pencil, self.words.get("edit"), cx)
                .on_click(cx.listener(|desk, _, window, cx| desk.open_settings(window, cx)))
        });
        let shelf = has_shelf.then(|| {
            quiet_button("shelf", IconName::Palette, self.words.get("shelf"), cx)
                .on_click(cx.listener(|desk, _, window, cx| desk.open_shelf(window, cx)))
        });
        let picture = self.name_of_picture().map(|name| note(shortened(&name)));
        let title = row()
            .flex_1()
            .flex_wrap()
            .gap_x(INSIDE)
            .min_w(NAME)
            .min_h(PRESS)
            .when(self.chrome == Chrome::Windows, |title| {
                title.window_control_area(WindowControlArea::Drag)
            })
            .child(large(name))
            .children(picture);
        let content = row()
            .flex_1()
            .flex_wrap()
            .gap(GROUP)
            .pl(self.bar_start(window))
            .pr(AROUND)
            .py(GROUP)
            .min_h(BAR)
            .children(back)
            .child(title)
            .children(list)
            .children(edit)
            .children(shelf);
        let bar = div()
            .flex_none()
            .flex()
            .items_start()
            .child(content)
            .children(self.window_buttons(window));
        self.moves_window(bar, cx)
    }

    fn effect_name(&self) -> String {
        let own = self.state.brushing();
        own.map(|o| self.words.effect(o.effect)).unwrap_or_default()
    }

    /// Of the shown picture of a project, because there is no text at its preview.
    fn name_of_picture(&self) -> Option<String> {
        let open = self.state.open.as_ref()?;
        match self.state.place {
            Place::Project if open.is_overview() => Some(self.words.get("overview")),
            Place::Project => open.picture().map(|p| p.label.clone()),
            Place::Outline | Place::Effect => self.outline_picture().map(|p| p.label.clone()),
            _ => None,
        }
    }

    /// A picture in its small form.
    fn small_picture(&self, id: &str) -> Picture {
        match self.pictures.get(&(id.to_owned(), PictureSize::Small)) {
            Some(Shown::Ready(image)) => Picture::Shown(image.clone()),
            Some(Shown::Failed(_)) => Picture::Damaged,
            Some(Shown::Asked) | None => Picture::Waiting,
        }
    }

    /// Messages push the place down instead of covering it.
    pub(crate) fn notices(&self, cx: &mut Context<Self>) -> Vec<Div> {
        let notices = self.state.notices.iter().enumerate();
        notices
            .map(|(index, notice)| {
                let label = self.words.get("close");
                let close = bare_button(format!("close-{index}"), IconName::X, label, cx).on_click(
                    cx.listener(move |desk, _, _, cx| {
                        desk.state.close_notice(index);
                        cx.notify();
                    }),
                );
                let Told { text, detail } = self.notice(notice);
                let detail = detail.map(Into::into);
                let shown = message(IconName::Info, text, detail, vec![close]);
                div().flex_none().px(GROUP).pb(GROUP).child(shown)
            })
            .collect()
    }

    fn notice(&self, notice: &Notice) -> Told {
        let words = &self.words;
        match notice {
            Notice::RecipeChanged { area, steps } => {
                let steps: Vec<_> = steps.iter().map(|s| words.step(*s)).collect();
                let steps = words.list(&steps);
                let args = [("area", area.as_str().into()), ("steps", steps.into())];
                words.with("recipe-changed", args).into()
            }
            Notice::AreaGone(area) => words
                .with("area-gone", [("area", area.as_str().into())])
                .into(),
            Notice::ProjectGone(name) => words
                .with("project-gone", [("project", name.as_str().into())])
                .into(),
            Notice::LastProjectGone => words.get("last-project-gone").into(),
            Notice::ProjectDeleted(deleted) => {
                let args = [("project", deleted.name.as_str().into())];
                let left = &deleted.left;
                Told {
                    text: words.with("project-deleted", args),
                    detail: (!left.is_empty()).then(|| {
                        let left = [("files", words.list(left).into())];
                        words.with("files-left", left)
                    }),
                }
            }
            Notice::MemoryDamaged(problem) => Told {
                text: words.get("memory-damaged"),
                detail: Some(format!("{}: {}", problem.file, problem.detail)),
            },
            Notice::ShelfNotSaved(failure) | Notice::ProjectNotSaved(failure) => {
                words.data_error(&failure.0)
            }
            Notice::MemoryNotSaved(problem) => Told {
                text: words.get("memory-failed"),
                detail: Some(format!("{}: {}", problem.file, problem.detail)),
            },
        }
    }

    /// The codes of the languages. Screen readers hear their own names.
    fn languages(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let buttons = LANGUAGES.iter().map(|language| {
            let is_current = *language == *self.words.language;
            let id = format!("language-{}", language.code);
            let code = language.code.to_uppercase();
            choice_shown_as(id, language.name, code, is_current, cx).on_click(
                cx.listener(move |desk, _, window, cx| desk.choose_language(language, window, cx)),
            )
        });
        let buttons: Vec<_> = buttons.collect();
        choices(self.words.get("language"), buttons).flex_none()
    }

    /// The line at the bottom of every page.
    pub(crate) fn bottom_bar(&self, cx: &mut Context<Self>) -> Div {
        row()
            .flex_none()
            .gap(INSIDE)
            .pl(AROUND)
            .pr(GROUP)
            .py(TIGHT)
            .child(small(self.words.get("screen-colours")).flex_1())
            .child(self.languages(cx))
    }
}
