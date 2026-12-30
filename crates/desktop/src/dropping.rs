//! Files that are dragged onto the window from the system.

use std::path::{Path, PathBuf};

use gpui_kit::{
    App, ClipboardEntry, ClipboardItem, Context, DispatchPhase, Div, ExternalPaths, Image,
    ImageFormat, MouseUpEvent, Window, canvas, component::input, div, prelude::*, px,
};
use paint_core::project::LONGEST_NAME;

use crate::{
    Desk,
    icons::IconName,
    look::{self, grey},
    outlining::Files,
    state::{NameProblem, Place},
    turning::MODEL,
    words::PASTED,
    work::Ask,
};

/// What the files are used for if they are dropped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Landing {
    /// Colours are measured in the photo.
    Photo,
    /// A colour is chosen in the picture.
    Colour,
    /// This many are added to the project that is open or being started.
    Pictures(usize),
    /// A project is started with them.
    NewProject,
    Model,
    /// They cannot be used at this place.
    Nothing,
}

fn is_stl(path: &Path) -> bool {
    let kind = path.extension();
    kind.is_some_and(|kind| kind.eq_ignore_ascii_case("stl"))
}

fn text_of(name: Option<&std::ffi::OsStr>) -> String {
    name.unwrap_or_default().to_string_lossy().trim().to_owned()
}

/// The folder and the files of a model, if there is one among these.
fn model_in(paths: &[PathBuf]) -> Option<(PathBuf, Option<Vec<String>>)> {
    if let Some(folder) = paths.iter().find(|p| p.is_dir()) {
        return Some((folder.clone(), None));
    }
    let first = paths.iter().find(|p| is_stl(p))?;
    let folder = first.parent()?;
    let own = paths.iter().filter(|p| is_stl(p));
    let own = own.filter(|p| p.parent() == Some(folder));
    let names = own.map(|p| text_of(p.file_name())).collect();
    Some((folder.to_owned(), Some(names)))
}

/// What a model is called. Its folder is often only called "STL".
fn model_name(folder: &Path, files: Option<&[String]>) -> String {
    if let Some([only]) = files {
        return text_of(Path::new(only).file_stem());
    }
    let own = text_of(folder.file_name());
    let is_kind = ["stl", "stls", "stl files"].contains(&own.to_lowercase().as_str());
    let above = folder.parent().map(|p| text_of(p.file_name()));
    above
        .filter(|name| is_kind && !name.is_empty())
        .unwrap_or(own)
}

/// Whether the cursor is in a text field.
pub(crate) fn is_writing(window: &Window) -> bool {
    window.context_stack().iter().any(|c| c.contains("Input"))
}

impl Desk {
    pub fn landing(&self, paths: &[PathBuf]) -> Landing {
        let is_model = model_in(paths).is_some();
        let state = &self.state;
        let is_creating = state.create.as_ref().is_some_and(|c| c.saving.is_some());
        match state.place {
            _ if paths.is_empty() => Landing::Nothing,
            Place::Refine if !is_model => {
                let refine = state.refine.as_ref();
                let is_free = refine.is_some_and(|r| !r.is_unsaved() && !r.is_waiting());
                if is_free {
                    Landing::Photo
                } else {
                    Landing::Nothing
                }
            }
            Place::Shelf if !is_model => Landing::Photo,
            Place::Colour if !is_model => Landing::Colour,
            Place::Refine | Place::Shelf | Place::Colour => Landing::Nothing,
            Place::Shopping | Place::Mixing => Landing::Nothing,
            Place::Create if is_creating => Landing::Nothing,
            Place::Model if self.is_taking_view() => Landing::Nothing,
            _ if is_model => Landing::Model,
            Place::Projects => Landing::NewProject,
            Place::Create => Landing::Pictures(paths.len()),
            Place::Model if state.model.as_ref().is_some_and(|m| m.is_new()) => {
                Landing::Pictures(paths.len())
            }
            _ if self.stored().is_some() => Landing::Pictures(paths.len()),
            _ => Landing::Nothing,
        }
    }

    pub(crate) fn dragged(&mut self, paths: &ExternalPaths, cx: &mut Context<Self>) {
        if self.dropping.is_none() {
            let paths = paths.paths().to_vec();
            self.dropping = Some((self.landing(&paths), paths));
            cx.notify();
        }
    }

    /// The files that are dragged are let go.
    fn let_go(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((landing, paths)) = self.dropping.take() else {
            return;
        };
        cx.notify();
        // Something may have ended meanwhile, and the user was told otherwise.
        if self.landing(&paths) == landing {
            self.dropped(&paths, window, cx);
        }
    }

    pub fn dropped(&mut self, paths: &[PathBuf], window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        match self.landing(paths) {
            Landing::Nothing => {}
            Landing::Photo => {
                if self.state.place == Place::Shelf {
                    self.start_refining(None, window, cx);
                }
                self.open_photo(paths[0].clone(), cx);
            }
            Landing::Colour => self.take_file(Files::Colour, paths[0].clone(), cx),
            Landing::NewProject => {
                self.start_project(window, cx);
                self.take_pictures(paths, cx);
            }
            Landing::Pictures(_) => {
                if self.state.place == Place::Model
                    && let Some(from) = self.state.back()
                {
                    self.go(from, window, cx);
                }
                self.take_pictures(paths, cx);
            }
            Landing::Model => self.model_dropped(paths, window, cx),
        }
    }

    /// Uses a copied picture or copied files like dropped ones.
    pub(crate) fn paste(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let entries = cx.read_from_clipboard().map(ClipboardItem::into_entries);
        for entry in entries.into_iter().flatten() {
            match entry {
                ClipboardEntry::ExternalPaths(paths) => {
                    return self.dropped(paths.paths(), window, cx);
                }
                ClipboardEntry::Image(picture) => return self.paste_picture(picture, window, cx),
                ClipboardEntry::String(_) => {}
            }
        }
    }

    fn paste_picture(&mut self, picture: Image, window: &mut Window, cx: &mut Context<Self>) {
        let kind = match picture.format {
            ImageFormat::Jpeg => "jpg",
            ImageFormat::Webp => "webp",
            _ => "png",
        };
        let name = format!("{}.{kind}", self.words.get("pasted-picture"));
        let number = self.state.next_number().to_string();
        let folder = match &self.pasted {
            Some(folder) => folder.path().join(number),
            None => match tempfile::Builder::new().prefix(PASTED).tempdir() {
                Ok(folder) => self.pasted.insert(folder).path().join(number),
                // Using the file says that it cannot be opened.
                Err(_) => PathBuf::from(number),
            },
        };
        let file = folder.join(name);
        if self.landing(std::slice::from_ref(&file)) != Landing::Nothing {
            self.work.ask(Ask::Paste(file.clone(), picture.bytes));
            self.dropped(&[file], window, cx);
        }
    }

    /// From the key or the menu bar. In a text field, text goes first.
    pub(crate) fn paste_anywhere(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if is_writing(window) {
            window.dispatch_action(Box::new(input::Paste), cx);
        } else {
            self.paste(window, cx);
        }
    }

    /// Before a text field pastes, which only knows text.
    pub(crate) fn before_paste(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = cx.read_from_clipboard().and_then(|item| item.text());
        if text.is_none_or(|text| text.is_empty()) {
            cx.stop_propagation();
            self.paste(window, cx);
        }
    }

    fn take_pictures(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) {
        for path in paths {
            self.take_picture(path.clone(), cx);
        }
    }

    fn model_dropped(&mut self, paths: &[PathBuf], window: &mut Window, cx: &mut Context<Self>) {
        let Some((folder, files)) = model_in(paths) else {
            return;
        };
        if self.state.place == Place::Model {
            if let Some(model) = &mut self.state.model {
                model.choose_other();
            }
            return self.read_model(folder, files, cx);
        }
        if self.state.place == Place::Projects {
            self.start_project(window, cx);
        }
        if self.state.place == Place::Create {
            if self.project_name.read(cx).value().trim().is_empty() {
                let name = model_name(&folder, files.as_deref());
                let name = self.free_name(&name);
                self.name_project(&name, window, cx);
            }
            if !self.has_project_name(window, cx) {
                return;
            }
        }
        // The one that the project has already is not read.
        self.state.open_model();
        self.read_model(folder, files, cx);
        self.shown_changed(window, cx);
        look::focus_of(&MODEL.into(), cx).focus(window, cx);
    }

    /// This name, with a number if it is used.
    fn free_name(&self, name: &str) -> String {
        const ROOM: usize = 4;
        let short: String = name.chars().take(LONGEST_NAME - ROOM).collect();
        let short = short.trim();
        let numbered = (2..).map(|n| format!("{short} {n}"));
        let is_used = |name: &String| {
            NameProblem::of(name, self.state.project_names()) == Some(NameProblem::Used)
        };
        let mut free = std::iter::once(short.to_owned())
            .chain(numbered)
            .filter(|n| !is_used(n));
        free.next().expect("there are more numbers than projects")
    }

    /// Covers the window and says what the files are used for.
    pub(crate) fn drop_cover(&mut self, cx: &Context<Self>) -> Option<Div> {
        // The files may have left the window.
        if !cx.has_active_drag() {
            self.dropping = None;
        }
        let words = &self.words;
        let landing = self.dropping.as_ref()?.0;
        let (icon, text) = match landing {
            Landing::Photo => (IconName::Pipette, words.get("drop-photo")),
            Landing::Colour => (IconName::Pipette, words.get("drop-colour")),
            Landing::Pictures(count) => {
                let args = [("count", count.into())];
                (IconName::Plus, words.with("drop-pictures", args))
            }
            Landing::NewProject => (IconName::Plus, words.get("drop-new")),
            Landing::Model => (IconName::Box, words.get("drop-model")),
            Landing::Nothing => (IconName::X, words.get("drop-nothing")),
        };
        let is_useful = landing != Landing::Nothing;
        let frame = if is_useful { look::ACCENT } else { look::FRAME };
        let card = div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .gap_3()
            .p_4()
            .rounded(px(12.0))
            .border_2()
            .border_dashed()
            .border_color(grey(frame))
            .child(look::icon(icon))
            .child(look::big(text).min_w_0());
        let ground = grey(look::GROUND).alpha(0.92);
        let cover = div().absolute().inset_0().p_4().bg(ground).child(card);
        // `on_drop` ignores files after a key was pressed, until the mouse has moved.
        let desk = cx.weak_entity();
        let listen = move |_, (), window: &mut Window, _: &mut App| {
            window.on_mouse_event(move |_: &MouseUpEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture && cx.has_active_drag() {
                    cx.stop_active_drag(window);
                    cx.stop_propagation();
                    // Fails only if the desk is gone.
                    let _ = desk.update(cx, |desk, cx| desk.let_go(window, cx));
                }
            });
        };
        Some(cover.child(canvas(|_, _, _| (), listen).absolute().size_0()))
    }
}
