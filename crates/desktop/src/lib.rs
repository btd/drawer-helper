//! The painting desk: a window that shows what the core knows.

use std::{
    collections::{HashMap, VecDeque},
    path::Path,
    path::PathBuf,
    sync::Arc,
    time::Duration,
};

use futures::{StreamExt as _, channel::mpsc};
use gpui_kit::component;
use gpui_kit::{
    Action, AnyElement, AnyWindowHandle, App, Bounds, Context, DragMoveEvent, Entity,
    ExternalPaths, Focusable as _, KeyBinding, Pixels, RenderImage, ScrollHandle, Task, Window,
    WindowBounds, WindowOptions, actions,
    component::{
        Theme, ThemeMode,
        input::{InputEvent, InputState, TextareaState},
    },
    div, point,
    prelude::*,
    px, size,
};
use image::{Frame as Page, RgbImage, RgbaImage};
use paint_core::{
    catalogue::{PaintRef, ProductType},
    message::PictureProblem,
    shelf::{Details, NewPaint, Updated},
};

mod brushing;
mod buying;
mod choosing;
pub mod chrome;
mod colouring;
mod correcting;
pub mod drawing;
mod dropping;
mod highlighting;
pub mod icons;
mod keeping;
pub mod look;
pub mod memory;
pub mod menus;
mod outlining;
mod printing;
mod refining;
mod replacing;
pub mod state;
pub mod system;
mod turning;
mod views;
pub mod words;
pub mod work;

use brushing::EffectPictures;
use choosing::{MIX_OWN, POINT};
use chrome::{Chrome, FIRST_SIZE};
use correcting::NOTE_BUTTON;
use drawing::View;
pub use dropping::Landing;
use highlighting::Highlights;
use look::foundation::{GROUND, SMALLEST, Style, TEXT};
use memory::{Frame, Memory, MemoryFile, MemoryProblem, Remember};
use menus::{
    CloseWindow, EditArea, Enlarge, FullScreen, HideApp, HideOthers, Minimise, NewProject,
    OpenProject, Paste, Recent, ShowFolder, ShowProjects, ShowShelf, ShowShopping,
};
pub use outlining::CANVAS;
use outlining::Files;
pub(crate) use outlining::{ADD_PICTURE, FROM_MODEL};
use state::{FormProblem, Goal, Notice, PaintForm, Place, Side, State, Text, read_code};
use system::System;
pub use turning::MODEL;
use turning::Turning;
use words::{Language, Words, choose};
use work::{
    Ask, DrawnKey, ListFor, PaintId, PictureKey, PictureSize, ProjectChange, Sketch, Told, Wake,
    Work,
};

/// Not translated, because it is a name.
pub const NAME: &str = "Paint Helper";
/// The button that opens the correction of a paint.
const CORRECT: &str = "correct";
/// How long the window must rest before its place is remembered.
const REST: Duration = Duration::from_millis(500);

/// Quit, find and undo.
const KEYS: [&str; 3] = if cfg!(target_os = "macos") {
    ["cmd-q", "cmd-f", "cmd-z"]
} else {
    ["ctrl-q", "ctrl-f", "ctrl-z"]
};

actions!(desk, [Next, Previous, Quit, Find, Leave, Undo]);

enum Shown {
    Asked,
    Ready(Arc<RenderImage>),
    Failed(PictureProblem),
}

pub struct Desk {
    pub state: State,
    pub words: Words,
    work: Work,
    /// The paint to do without that was asked for last, and whether the answer is still to come.
    ways_asked: Option<(PaintId, ListFor)>,
    awaits_ways: bool,
    pictures: HashMap<PictureKey, Shown>,
    /// The picture that was shown last in black and white, and the one that was asked for last.
    drawn: Vec<(DrawnKey, Shown)>,
    drawn_asked: Vec<DrawnKey>,
    highlights: Highlights,
    effects: EffectPictures,
    recipes: ScrollHandle,
    area_list: ScrollHandle,
    overview: ScrollHandle,
    previews: ScrollHandle,
    project_list: ScrollHandle,
    paint_list: ScrollHandle,
    side: ScrollHandle,
    search: Entity<InputState>,
    form: Form,
    /// Names the paint at a place of a photo.
    naming: Entity<InputState>,
    /// Names a new project.
    project_name: Entity<InputState>,
    /// Names the area that is outlined.
    area_name: Entity<InputState>,
    /// What the pictures are for that are being opened, in the order of the answers.
    previewing: VecDeque<Files>,
    /// Number of the change that adds a picture while outlining.
    adding: Option<u64>,
    outline_panel: ScrollHandle,
    effect_panel: ScrollHandle,
    create_page: ScrollHandle,
    /// Texts of the open project.
    new_name: Entity<InputState>,
    project_note: Entity<TextareaState>,
    area_note: Entity<TextareaState>,
    /// Names a picture of the open project.
    picture_name: Entity<InputState>,
    settings: ScrollHandle,
    pub step_page: ScrollHandle,
    mix_page: ScrollHandle,
    mix_panel: ScrollHandle,
    shopping_list: ScrollHandle,
    /// The photo in which colours are measured.
    photo: Option<Arc<RenderImage>>,
    refining: ScrollHandle,
    /// The pages of the swatch sheet.
    sheet_pages: Vec<Arc<RenderImage>>,
    sheet_list: ScrollHandle,
    sheet_previews: ScrollHandle,
    /// The picture in which any colour is pointed at.
    colour_picture: Option<Arc<RenderImage>>,
    /// Name of the file of the next one.
    opening: Option<String>,
    pub colour_code: Entity<InputState>,
    colour_page: ScrollHandle,
    pub view: View,
    turning: Turning,
    model_panel: ScrollHandle,
    /// Folder and files of the model that is being read.
    model_files: Option<(PathBuf, Option<Vec<String>>)>,
    frame: Option<Frame>,
    remember_frame: Option<Task<()>>,
    pub chrome: Chrome,
    /// The bar was pressed, and the window follows the mouse as soon as it moves.
    is_moving: bool,
    /// Nothing until the projects are read.
    recent: Option<Vec<Recent>>,
    /// Their folders, as they are in `desktop.json`.
    remembered: Vec<String>,
    /// Whether the projects at the icon follow those of this data folder.
    offers_recent: bool,
    pub system: System,
    /// What is dragged over the window, and is not dropped yet.
    dropping: Option<(Landing, Vec<PathBuf>)>,
    /// Copied pictures, until the app is closed.
    pasted: Option<tempfile::TempDir>,
}

/// A paint that is not in the catalogue, or one that is corrected.
struct Form {
    vendor: Entity<InputState>,
    range: Entity<InputState>,
    code: Entity<InputState>,
    name: Entity<InputState>,
    colour: Entity<InputState>,
    kind: Option<ProductType>,
}

impl Form {
    fn inputs(&self) -> [&Entity<InputState>; 5] {
        [
            &self.vendor,
            &self.range,
            &self.code,
            &self.name,
            &self.colour,
        ]
    }

    /// Fails if the colour code is not one.
    fn read(&self, cx: &App) -> Result<NewPaint, FormProblem> {
        let [vendor, range, code, name, colour] = self.inputs().map(|input| {
            let text = input.read(cx).value().trim().to_owned();
            (!text.is_empty()).then_some(text)
        });
        let chart_colour = colour
            .map(|c| read_code(&c).ok_or(FormProblem::InvalidColour))
            .transpose()?;
        Ok(NewPaint {
            paint: PaintRef { vendor, code, name },
            details: Details {
                range,
                product_type: self.kind,
                chart_colour,
                ..Default::default()
            },
        })
    }
}

/// What the desk starts with.
pub struct Start {
    pub memory: Memory,
    pub problem: Option<MemoryProblem>,
    pub system_language: Option<String>,
    /// Whether the projects at the icon follow those of the data folder.
    pub offers_recent: bool,
}

impl Start {
    pub fn read(data_dir: &Path) -> Self {
        let (memory, problem) = MemoryFile::new(data_dir).load();
        Self {
            memory,
            problem,
            system_language: sys_locale::get_locale(),
            offers_recent: true,
        }
    }

    /// With the project at this place among those that the system offered.
    pub fn with_recent(mut self, index: usize) -> Self {
        if let Some(folder) = self.memory.recent.get(index) {
            self.memory.project = Some(folder.clone());
        }
        self
    }
}

impl Desk {
    pub fn new(
        data_dir: &Path,
        start: Start,
        wake: Wake,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let Start {
            memory,
            problem,
            system_language,
            offers_recent,
        } = start;
        let language = choose(memory.language.as_deref(), system_language.as_deref());
        let work = Work::start(data_dir, wake);
        let mut state = State::new(memory.project.clone());
        if let Some(problem) = problem {
            state.notify(Notice::MemoryDamaged(problem));
        }
        if let Some(folder) = memory.project {
            work.ask(Ask::Project(folder));
        }
        work.ask(Ask::Projects);
        work.ask(Ask::Shelf);
        cx.on_app_quit(|desk, _| {
            desk.finish();
            async {}
        })
        .detach();
        let words = Words::new(language);
        component::set_locale(language.code);
        let mut input = || cx.new(|cx| InputState::new(window, cx));
        let search = input();
        let form = Form {
            vendor: input(),
            range: input(),
            code: input(),
            name: input(),
            colour: input(),
            kind: None,
        };
        let naming = input();
        let (project_name, area_name, new_name) = (input(), input(), input());
        let picture_name = input();
        let colour_code = input();
        let mut note = || cx.new(|cx| TextareaState::new(window, cx));
        let (project_note, area_note) = (note(), note());
        for note in [&project_note, &area_note] {
            cx.subscribe(note, |_, _, _: &InputEvent, cx| cx.notify())
                .detach();
        }
        cx.subscribe_in(&new_name, window, |desk, _, event, window, cx| {
            if let Some(draft) = desk.state.draft_mut(&Text::Name) {
                draft.name_problem = None;
            }
            if matches!(event, InputEvent::PressEnter { .. }) {
                desk.save_text(&Text::Name, window, cx);
            }
            cx.notify();
        })
        .detach();
        cx.subscribe_in(&picture_name, window, |desk, _, event, window, cx| {
            desk.picture_name_changed(event, window, cx);
        })
        .detach();
        search.update(cx, |search, cx| {
            search.set_placeholder(words.get("find"), window, cx);
        });
        cx.subscribe_in(&search, window, |desk, _, event, window, cx| match event {
            InputEvent::Change => desk.search_changed(cx),
            InputEvent::PressEnter { .. } => desk.add_only_match(window, cx),
            _ => {}
        })
        .detach();
        for input in form.inputs() {
            cx.subscribe_in(input, window, |desk, _, event, window, cx| match event {
                InputEvent::Change => cx.notify(),
                InputEvent::PressEnter { .. } => desk.save_form(window, cx),
                _ => {}
            })
            .detach();
        }
        cx.subscribe_in(
            &colour_code,
            window,
            |desk, _, event, window, cx| match event {
                InputEvent::Change => desk.colour_code_changed(cx),
                InputEvent::PressEnter { .. } => desk.want_code(window, cx),
                _ => {}
            },
        )
        .detach();
        cx.subscribe_in(&naming, window, |desk, _, event, window, cx| match event {
            InputEvent::Change => {
                desk.state.all_kinds = false;
                cx.notify();
            }
            InputEvent::PressEnter { .. } => desk.take_named(window, cx),
            _ => {}
        })
        .detach();
        cx.subscribe_in(
            &project_name,
            window,
            |desk, _, event, window, cx| match event {
                InputEvent::Change => desk.project_name_changed(cx),
                InputEvent::PressEnter { .. } => desk.create_project(window, cx),
                _ => {}
            },
        )
        .detach();
        cx.subscribe_in(
            &area_name,
            window,
            |desk, _, event, window, cx| match event {
                InputEvent::Change => desk.area_name_changed(cx),
                InputEvent::PressEnter { .. } => desk.save_area(window, cx),
                _ => {}
            },
        )
        .detach();
        listen(window, cx);
        let desk = Self {
            state,
            words,
            work,
            pictures: HashMap::new(),
            drawn: Vec::new(),
            drawn_asked: Vec::new(),
            highlights: Highlights::default(),
            effects: EffectPictures::default(),
            recipes: ScrollHandle::new(),
            area_list: ScrollHandle::new(),
            overview: ScrollHandle::new(),
            previews: ScrollHandle::new(),
            project_list: ScrollHandle::new(),
            paint_list: ScrollHandle::new(),
            side: ScrollHandle::new(),
            search,
            form,
            naming,
            project_name,
            area_name,
            previewing: VecDeque::new(),
            adding: None,
            outline_panel: ScrollHandle::new(),
            effect_panel: ScrollHandle::new(),
            create_page: ScrollHandle::new(),
            new_name,
            project_note,
            area_note,
            picture_name,
            settings: ScrollHandle::new(),
            step_page: ScrollHandle::new(),
            mix_page: ScrollHandle::new(),
            mix_panel: ScrollHandle::new(),
            shopping_list: ScrollHandle::new(),
            photo: None,
            refining: ScrollHandle::new(),
            sheet_pages: Vec::new(),
            sheet_list: ScrollHandle::new(),
            sheet_previews: ScrollHandle::new(),
            colour_picture: None,
            opening: None,
            colour_code,
            colour_page: ScrollHandle::new(),
            view: View::default(),
            turning: Turning::default(),
            model_panel: ScrollHandle::new(),
            model_files: None,
            frame: memory.window,
            remember_frame: None,
            ways_asked: None,
            awaits_ways: false,
            chrome: Chrome::own(),
            is_moving: false,
            recent: None,
            remembered: memory.recent,
            offers_recent,
            system: System::default(),
            dropping: None,
            pasted: None,
        };
        desk.show_menus(cx);
        desk
    }

    /// Saves what is still waiting to be saved.
    fn finish(&mut self) {
        if self.remember_frame.take().is_some()
            && let Some(frame) = self.frame
        {
            self.work.ask(Ask::Remember(Remember::Window(frame)));
        }
        self.work.finish();
        // Now, because a Mac ends the program without dropping its values.
        self.pasted = None;
    }

    /// Takes over everything that the background threads have finished.
    pub fn receive_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut changed = false;
        while let Some(told) = self.work.next() {
            changed = true;
            match told {
                Told::Projects(list) => {
                    self.forget_failed();
                    self.state.listed(list);
                    self.follow_recent(cx);
                }
                Told::Project(folder, project) => {
                    self.forget_failed();
                    self.state.loaded(&folder, project);
                    if self.state.open.is_none() {
                        self.work.ask(Ask::CloseProject);
                        self.remember_project();
                        self.ask_list();
                    }
                }
                Told::Compared(view, changes) => {
                    if let Some(open) = &mut self.state.open {
                        open.compared(view, changes);
                    }
                }
                Told::Shopping(of, list) => self.state.shopping_read(&of, list),
                Told::Changed(number, outcome) => {
                    let is_of_step =
                        self.state.step.as_ref().and_then(|s| s.saving) == Some(number);
                    if is_of_step && self.state.place == Place::Step {
                        // The line about the change moves the page down.
                        look::follow_focus();
                    }
                    let did = outcome.as_ref().map(|c| c.did.clone()).unwrap_or_default();
                    let had_note = self.state.note_draft().is_some();
                    let renamed = self.state.picture_draft().map(|d| d.text.clone());
                    let left = self.state.step.as_ref().and_then(|s| {
                        let choosing = s.choosing.is_some().then_some(POINT);
                        s.mixing.is_some().then_some(MIX_OWN).or(choosing)
                    });
                    if let Some(finished) = self.state.changed(number, outcome) {
                        self.work.sketch(Sketch::Close(finished));
                    }
                    if had_note && self.state.note_draft().is_none() {
                        look::focus_of(&NOTE_BUTTON.into(), cx).focus(window, cx);
                    }
                    let is_step = self.state.place == Place::Step;
                    let step = self.state.step.as_ref().filter(|_| is_step);
                    if step.is_some_and(|s| s.choosing.is_none())
                        && let Some(left) = left
                    {
                        look::focus_of(&left.into(), cx).focus(window, cx);
                    }
                    self.offers_answered(window, cx);
                    self.pictures_changed(renamed.as_ref(), &did, window, cx);
                    self.picture_added(number, &did, cx);
                }
                Told::Deleted(number, outcome) => {
                    let model = self.state.model.as_ref();
                    let is_done = if model.is_some_and(|m| m.taking_back == Some(number)) {
                        self.state.creation_taken_back(number, outcome)
                    } else {
                        self.state.deleted(number, outcome)
                    };
                    if is_done {
                        self.remember_project();
                    }
                }
                Told::PhotoLoaded(outcome) => self.photo_loaded(outcome, window, cx),
                Told::Restored(outcome) => self.state.restored(outcome),
                Told::SavingUndone(outcome) => self.state.saving_undone(outcome),
                Told::Owned(outcome) => self.state.owned(outcome),
                Told::Drawn(key, picture) => self.picture_drawn(key, picture, window, cx),
                Told::Created(number, outcome) => {
                    self.project_created(number, outcome, window, cx);
                }
                Told::Previewed(preview) => self.previewed(preview, cx),
                Told::SheetOpened((id, picture), opened) => {
                    if let Some(own) = self.state.outlining_with(id) {
                        own.sheet_opened(&picture, opened);
                    }
                }
                Told::Outlined((id, picture), number, outlines) => {
                    if let Some(own) = self.state.outlining_with(id) {
                        own.outlined(&picture, number, outlines);
                    }
                }
                Told::PointRead(number, colour) => {
                    if let Some(own) = self.state.outlining_with(number >> 32) {
                        own.point_read(number, colour);
                    }
                }
                Told::Suggested(number, suggestion, tones) => {
                    self.suggested(number, suggestion, tones);
                }
                Told::HighlightsDrawn(number, drawn) => self.highlights_drawn(number, drawn),
                Told::EffectsDrawn(number, drawn) => self.effects_drawn(number, drawn),
                Told::EffectPlanned(number, planned) => self.state.effect_planned(number, planned),
                Told::Picture(key, picture) => {
                    let has = |key| self.pictures.get(&(key, PictureSize::Small));
                    let is_small = key.1 == PictureSize::Small;
                    if is_small && matches!(has(key.0.clone()), Some(Shown::Ready(_))) {
                        continue;
                    }
                    let shown = match picture {
                        Ok(picture) => Shown::Ready(Arc::new(on_screen(&picture))),
                        Err(problem) => Shown::Failed(problem),
                    };
                    // Not kept if the project was left in the meantime.
                    let large = (key.0.clone(), PictureSize::Large);
                    if self.pictures.contains_key(&key) || self.pictures.contains_key(&large) {
                        self.pictures.insert(key, shown);
                    }
                }
                Told::Shelf(paints) => self.state.shelf_read(paints),
                Told::ForSheet(can) => self.state.shelf.for_sheet = can,
                Told::SheetDrawn(number, pages) => self.sheet_drawn(number, pages, window, cx),
                Told::SheetSaved(outcome) => self.state.sheet.saved(outcome),
                Told::Added(outcome) => {
                    if self.state.added(outcome) && self.state.place == Place::Shelf {
                        self.focus_search(window, cx);
                    }
                }
                Told::ShelfSaved(outcome) => self.state.shelf_saved(outcome),
                Told::Ways(paint, of, ways) => {
                    self.awaits_ways = false;
                    self.state.ways_found(&paint, &of, ways);
                }
                Told::Replaced(number, outcome) => self.way_taken(number, outcome, window, cx),
                Told::PaintCorrected(outcome) => self.paint_corrected(outcome, window, cx),
                Told::ColourOpened(opened) => self.colour_opened(opened, window, cx),
                Told::Recipes(number, result) => {
                    if let Some(any) = &mut self.state.any {
                        any.answered(number, result);
                    }
                }
                Told::Readings(paint, readings) => self.state.read(paint, readings),
                Told::PhotoOpened(opened) => self.photo_opened(*opened, window, cx),
                Told::Corrected(picture) => self.corrected(&picture, window, cx),
                Told::Measured(number, outcome) => {
                    self.photo_measured(number, outcome, window, cx);
                }
                Told::PhotoSaved(outcome) => {
                    self.photo_done(window, cx, |state| state.photo_saved(outcome));
                }
                Told::ReadingsRemoved(outcome) => {
                    self.photo_done(window, cx, |state| state.readings_removed(outcome));
                }
                Told::ModelRead(number, read, of) => self.model_progress(number, read, of),
                Told::ModelOpened(number, opened) => self.model_opened(number, opened, cx),
                Told::ModelDrawn(number, view, picture, is_sharp) => {
                    self.model_drawn(number, view, &picture, is_sharp, window, cx);
                }
                Told::ViewTaken(number, drawn, small) => {
                    self.view_taken(number, *drawn, &small, cx);
                }
                Told::NotRemembered(problem) => {
                    self.state.notify(Notice::MemoryNotSaved(problem));
                }
            }
        }
        if changed {
            self.go_on_saving(window, cx);
            self.shown_changed(window, cx);
        }
    }

    /// Whether something that is shown is still being read.
    /// How many pictures can be shown now.
    pub fn ready_pictures(&self) -> usize {
        let is_ready = |shown: &&Shown| matches!(shown, Shown::Ready(_));
        self.pictures.values().filter(is_ready).count()
    }

    pub fn is_waiting(&self) -> bool {
        let is_open = |o: &state::Open| o.is_compared() || o.error.is_some();
        let is_loading = match self.state.place {
            Place::Projects => self.state.list.is_none(),
            Place::Project => !self.state.open.as_ref().is_some_and(is_open),
            Place::Shopping => self
                .state
                .shopping
                .as_ref()
                .is_some_and(|s| s.list.is_none()),
            Place::Settings | Place::Step | Place::Mixing | Place::Effect => false,
            Place::Model => self
                .state
                .model
                .as_ref()
                .is_some_and(state::ModelPlace::is_waiting),
            Place::Create => self
                .state
                .create
                .as_ref()
                .is_some_and(|c| c.saving.is_some()),
            Place::Outline => self
                .state
                .outlining()
                .is_some_and(state::Outlining::is_waiting),
            Place::Shelf => self.state.shelf.paints.is_none(),
            Place::Sheet => self.state.shelf.paints.is_none() || self.state.sheet.is_waiting(),
            Place::Refine => self.state.refine.as_ref().is_some_and(|r| r.is_waiting()),
            Place::Colour => {
                let any = self.state.any.as_ref();
                self.opening.is_some() || any.is_some_and(state::AnyColour::is_waiting)
            }
        };
        let replacing = self.state.replacing.as_ref();
        is_loading
            || replacing.is_some_and(state::Replacing::is_waiting)
            || self.state.shelf.is_saving
            || self.state.is_saving()
            || self.is_taking_view()
            || !self.previewing.is_empty()
            || self.is_drawing()
            || self.is_looking_at_highlights()
            || self.is_working_on_effects()
            || self.pictures.values().any(|p| matches!(p, Shown::Asked))
    }

    /// Pictures that failed are tried again after a change.
    fn forget_failed(&mut self) {
        self.pictures.retain(|_, p| !matches!(p, Shown::Failed(_)));
        let before = self.drawn.len();
        self.drawn.retain(|(_, p)| !matches!(p, Shown::Failed(_)));
        if self.drawn.len() < before {
            self.drawn_asked.clear();
        }
    }

    fn shown_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.state.lead() {
            if self.state.place == Place::Outline {
                self.outline_opened(window, cx);
            } else {
                self.close_outlining();
            }
        }
        if self.state.place != Place::Model {
            self.close_model(window, cx);
        }
        self.follow_drafts(window, cx);
        self.follow_ways();
        self.follow_sheet();
        self.ask_pictures();
        self.release_highlights(window, cx);
        self.release_effects(window, cx);
        window.set_window_title(&self.title());
        cx.notify();
    }

    fn title(&self) -> String {
        match self.state.place {
            Place::Projects => NAME.to_owned(),
            Place::Mixing if self.state.is_free_mix() => {
                format!("{} – {NAME}", self.words.get("mix-colour"))
            }
            Place::Colour => format!("{} – {NAME}", self.words.get("mix-colour")),
            Place::Project
            | Place::Outline
            | Place::Effect
            | Place::Settings
            | Place::Step
            | Place::Mixing => {
                format!("{} – {NAME}", self.open_name())
            }
            Place::Create => format!("{} – {NAME}", self.words.get("new-project")),
            Place::Model => format!("{} – {NAME}", self.words.get("model")),
            Place::Shelf => format!("{} – {NAME}", self.words.get("shelf")),
            Place::Shopping => format!("{} – {NAME}", self.words.get("shopping-list")),
            Place::Refine => format!("{} – {NAME}", self.words.get("refine-colours")),
            Place::Sheet => format!("{} – {NAME}", self.words.get("swatch-sheet")),
        }
    }

    /// The pictures of the shown place that are not there yet. Of a project, one at a time and the
    /// shown one first.
    fn ask_pictures(&mut self) {
        self.ask_highlights();
        self.ask_effects();
        self.ask_drawn();
        let asked =
            |p: &HashMap<PictureKey, Shown>, id: &str, size| p.contains_key(&(id.to_owned(), size));
        let mut needed = Vec::new();
        if let Some(open) = &self.state.open
            && let Some(loaded) = &open.loaded
        {
            let waiting = |(key, shown): (&PictureKey, &Shown)| {
                key.1 == PictureSize::Large && matches!(shown, Shown::Asked)
            };
            let is_busy = self.pictures.iter().any(waiting);
            let shown = self.outline_picture().or_else(|| open.picture());
            let shown = if open.is_overview() && self.state.place == Place::Project {
                open.overview_pictures()
            } else {
                shown.into_iter().collect()
            };
            let mut shown = shown.into_iter();
            let next = shown.find(|p| !asked(&self.pictures, &p.id, PictureSize::Large));
            let mut others = open.pictures().iter();
            let mut other = || others.find(|p| !asked(&self.pictures, &p.id, PictureSize::Large));
            let next = next.or_else(|| if is_busy { None } else { other() });
            needed.extend(next.map(|p| (loaded.stored.clone(), p.clone(), PictureSize::Large)));
        }
        if self.state.place == Place::Projects
            && let Some(Ok(list)) = &self.state.list
        {
            for stored in &list.projects {
                let first = stored.project.pictures.first();
                let first = first.filter(|p| !asked(&self.pictures, &p.id, PictureSize::Small));
                let stored = || Arc::new(stored.clone());
                needed.extend(first.map(|p| (stored(), p.clone(), PictureSize::Small)));
            }
        }
        for (stored, picture, size) in needed {
            self.pictures
                .insert((picture.id.clone(), size), Shown::Asked);
            self.work.ask_picture(&stored, &picture, size);
        }
    }

    fn remember_project(&self) {
        let folder = self.state.open.as_ref().map(|o| o.folder.clone());
        self.work.ask(Ask::Remember(Remember::Project(folder)));
    }

    // What the user does

    pub fn open_project(&mut self, folder: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.open_folder(folder, window, cx);
        self.shown_changed(window, cx);
    }

    fn open_folder(&mut self, folder: &str, window: &mut Window, cx: &mut Context<Self>) {
        let is_other = self.state.open.as_ref().is_none_or(|o| o.folder != folder);
        if is_other {
            self.finish_texts(window, cx);
        }
        self.state.open_project(folder);
        if is_other {
            let large = self
                .pictures
                .extract_if(|key, _| key.1 == PictureSize::Large);
            for (_, shown) in large {
                if let Shown::Ready(image) = shown {
                    cx.drop_image(image, Some(window));
                }
            }
            self.work.ask(Ask::Project(folder.to_owned()));
            self.remember_project();
            self.recipes.set_offset(point(px(0.0), px(0.0)));
        }
    }

    /// Ends what the shown place is busy with. False if the user is asked first.
    fn leave_for(&mut self, place: Place, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.may_leave(Goal::Place(place), window, cx) {
            return false;
        }
        if self.state.place == Place::Outline && !matches!(place, Place::Shelf | Place::Model) {
            self.close_outlining();
        }
        if self.state.place == Place::Effect && !matches!(place, Place::Shelf | Place::Model) {
            self.state.leave_brushing();
        }
        if self.state.place == Place::Colour && !matches!(place, Place::Colour | Place::Mixing) {
            self.work.ask(Ask::Recipes(None));
        }
        true
    }

    fn go(&mut self, place: Place, window: &mut Window, cx: &mut Context<Self>) {
        if !self.leave_for(place, window, cx) {
            return;
        }
        let had_list = self.state.shopping.is_some();
        self.state.go(place);
        if had_list {
            self.ask_list();
        }
        self.shown_changed(window, cx);
    }

    fn change(
        &mut self,
        cx: &mut Context<Self>,
        window: &mut Window,
        change: impl FnOnce(&mut state::Open),
    ) {
        if let Some(open) = &mut self.state.open {
            let before = open.chosen();
            change(open);
            if open.chosen() != before {
                self.recipes.set_offset(point(px(0.0), px(0.0)));
            }
        }
        self.shown_changed(window, cx);
    }

    pub fn choose_area(&mut self, area: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.change(cx, window, |open| open.choose(area));
    }

    pub fn pick_picture(&mut self, label: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.change(cx, window, |open| open.pick_picture(label));
    }

    /// Shows the colours of all areas together.
    pub fn pick_overview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.change(cx, window, state::Open::pick_overview);
    }

    /// Returns the number of the change, unless the same thing is being changed already.
    pub fn change_project(&mut self, change: ProjectChange, cx: &mut Context<Self>) -> Option<u64> {
        let number = self.state.save(&change.touches)?;
        self.work.ask(Ask::Change(number, change));
        cx.notify();
        Some(number)
    }

    /// Takes back the app's last change of the open project.
    pub fn undo_change(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let own = self.state.replacing.as_ref();
        if own.is_some_and(|r| r.taken.is_some()) {
            return self.take_way_back(cx);
        }
        let is_there = matches!(
            self.state.place,
            Place::Project | Place::Outline | Place::Settings | Place::Step
        );
        if is_there
            && !self.state.is_saving()
            && let Some(open) = &self.state.open
            && let Some(stored) = open.to_undo().cloned()
            && let Some(number) = self.state.save(&[])
        {
            self.work.ask(Ask::Undo(number, stored));
            cx.notify();
        }
    }

    /// Ctrl+Z or Cmd+Z: while outlining, first the marks.
    fn undo_last(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // From the menu bar. The key goes to the text itself.
        if dropping::is_writing(window) {
            return window.dispatch_action(Box::new(component::input::Undo), cx);
        }
        if self.state.place == Place::Model {
            return self.take_back(window, cx);
        }
        if self.state.place == Place::Outline {
            let sheet = self.state.outlining().and_then(state::Outlining::sheet);
            if sheet.is_some_and(state::Sheet::can_undo) {
                self.undo_mark(cx);
            }
            return;
        }
        if self.state.place == Place::Effect {
            return self.undo_stroke(cx);
        }
        self.undo_change(window, cx);
    }

    pub fn open_shelf(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.go(Place::Shelf, window, cx);
    }

    /// To the search, from any place.
    fn find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.may_leave(Goal::Search, window, cx) {
            return;
        }
        self.open_shelf(window, cx);
        self.focus_search(window, cx);
    }

    /// Ready for the next paint: what is typed replaces the text.
    fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search.update(cx, |search, cx| {
            search.focus(window, cx);
            search.select_all_from_edit_menu(window, cx);
        });
    }

    fn search_changed(&mut self, cx: &mut Context<Self>) {
        self.state.shelf.query = self.search.read(cx).value().to_string();
        self.state.all_kinds = false;
        self.paint_list.set_offset(point(px(0.0), px(0.0)));
        cx.notify();
    }

    pub fn search_for(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let text = text.to_owned();
        self.search
            .update(cx, |search, cx| search.set_value(text, window, cx));
        self.search_changed(cx);
    }

    fn clear_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search_for("", window, cx);
        self.focus_search(window, cx);
    }

    fn add_only_match(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let found = self.state.found(|kind| self.words.product_type(kind));
        let Some(found) = found else { return };
        if self.state.shelf.query.trim().is_empty() {
            return;
        }
        let owned: Vec<_> = found.groups.iter().flat_map(|(_, paints)| paints).collect();
        let only = match (owned.as_slice(), found.not_owned.as_slice()) {
            (_, [paint]) => PaintId::of(paint),
            // It is only said to be owned already, and the search is ready for the next.
            ([paint], []) => PaintId::of(paint),
            _ => return,
        };
        self.add(&only, window, cx);
    }

    pub fn add(&mut self, paint: &PaintId, _: &mut Window, cx: &mut Context<Self>) {
        let new = NewPaint {
            paint: paint.to_ref(),
            ..Default::default()
        };
        self.save_paint(new, cx);
    }

    fn save_paint(&mut self, new: NewPaint, cx: &mut Context<Self>) {
        if !self.state.shelf.is_saving {
            self.state.shelf.is_saving = true;
            self.work.ask(Ask::Add(Box::new(new)));
            cx.notify();
        }
    }

    /// Adds or removes a paint without losing what is known about it.
    pub fn own(&mut self, paint: PaintId, owned: bool, cx: &mut Context<Self>) {
        if !self.state.shelf.is_saving {
            self.state.shelf.is_saving = true;
            self.work.ask(Ask::Own(paint, owned));
            cx.notify();
        }
    }

    pub fn use_kind(&mut self, kind: ProductType, is_used: bool, cx: &mut Context<Self>) {
        if !self.state.shelf.is_saving {
            self.state.shelf.is_saving = true;
            self.work.ask(Ask::UseKind(kind, is_used));
            cx.notify();
        }
    }

    pub fn open_paint(&mut self, paint: PaintId, cx: &mut Context<Self>) {
        self.open_side(Some(Side::Paint(paint)), cx);
    }

    fn open_side(&mut self, side: Option<Side>, cx: &mut Context<Self>) {
        let paint = match &side {
            Some(Side::Paint(paint)) => Some(paint.clone()),
            _ => None,
        };
        self.work.ask(Ask::Paint(paint));
        self.state.shelf.side = side;
        self.follow_ways();
        self.side.set_offset(point(px(0.0), px(0.0)));
        cx.notify();
    }

    /// The form for a paint that is not in the catalogue, with what was searched for.
    pub fn describe_new(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let searched = self.state.shelf.query.trim().to_owned();
        let is_code = searched.chars().any(|c| c.is_ascii_digit());
        let empty = String::new();
        let (code, name) = if is_code {
            (&searched, &empty)
        } else {
            (&empty, &searched)
        };
        let texts = [&empty, &empty, code, name, &empty].map(String::clone);
        self.fill_form(texts, window, cx);
        self.form.kind = None;
        self.form
            .vendor
            .update(cx, |vendor, cx| vendor.focus(window, cx));
        self.open_side(Some(Side::New(None)), cx);
    }

    fn fill_form(&mut self, texts: [String; 5], window: &mut Window, cx: &mut Context<Self>) {
        for (input, text) in self.form.inputs().into_iter().zip(texts) {
            input.update(cx, |input, cx| input.set_value(text, window, cx));
        }
    }

    /// Enter in one of its fields.
    fn save_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.state.shelf.side, Some(Side::Correct(..))) {
            self.save_correction(window, cx);
        } else {
            self.add_new(cx);
        }
    }

    pub fn correct_paint(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(form) = self.state.start_correcting() else {
            return;
        };
        self.form.kind = Some(form.kind);
        let none = String::new();
        let texts = [none.clone(), form.range, none, form.name, form.colour];
        self.fill_form(texts, window, cx);
        self.form.name.focus_handle(cx).focus(window, cx);
        self.side.set_offset(point(px(0.0), px(0.0)));
        cx.notify();
    }

    pub(crate) fn save_correction(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(kind) = self.form.kind else { return };
        let text = |input: &Entity<InputState>| input.read(cx).value().to_string();
        let form = PaintForm {
            name: text(&self.form.name),
            range: text(&self.form.range),
            kind,
            colour: text(&self.form.colour),
        };
        if let Some(correction) = self.state.correct(&form) {
            self.work.ask(Ask::Correct(Box::new(correction)));
        }
        self.correcting_done(window, cx);
        cx.notify();
    }

    pub(crate) fn cancel_correction(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.state.stop_correcting();
        self.correcting_done(window, cx);
        cx.notify();
    }

    fn paint_corrected(
        &mut self,
        outcome: work::Outcome<Option<Box<Updated>>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let was_open = matches!(self.state.shelf.side, Some(Side::Correct(..)));
        self.state.paint_corrected(outcome);
        if was_open {
            self.correcting_done(window, cx);
        }
    }

    /// Where the form was opened, if it is closed now.
    fn correcting_done(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.state.shelf.side, Some(Side::Paint(_))) {
            look::focus_of(&CORRECT.into(), cx).focus(window, cx);
            self.side.set_offset(point(px(0.0), px(0.0)));
        }
    }

    pub fn add_new(&mut self, cx: &mut Context<Self>) {
        match self.form.read(cx) {
            Ok(new) => self.save_paint(new, cx),
            Err(problem) => {
                self.state.shelf.side = Some(Side::New(Some(problem)));
                cx.notify();
            }
        }
    }

    /// Escape: clears the search, or closes what is opened.
    fn leave(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.state.place {
            Place::Refine => return self.leave_place(window, cx),
            Place::Outline => return self.leave_outline(window, cx),
            Place::Effect => return self.leave_effect(window, cx),
            Place::Step | Place::Mixing => return self.leave_step(window, cx),
            Place::Create => return self.go(Place::Projects, window, cx),
            Place::Sheet => return self.go(Place::Shelf, window, cx),
            Place::Model => return self.go_back(window, cx),
            Place::Shopping => return self.go_back(window, cx),
            Place::Settings if self.state.picture_draft().is_some() => {
                return self.cancel_picture_name(window, cx);
            }
            Place::Settings if self.state.keeping.asks_delete => {
                return self.keep_project(window, cx);
            }
            Place::Settings => return self.go(Place::Project, window, cx),
            Place::Project if self.state.note_draft().is_some() => {
                return self.cancel_note(window, cx);
            }
            Place::Project if self.state.adds_effect => {
                return self.choose_effect(false, window, cx);
            }
            Place::Projects | Place::Project => return,
            Place::Colour => return self.leave_colour(window, cx),
            Place::Shelf => {}
        }
        let is_searching = self.search.focus_handle(cx).is_focused(window);
        let has_text = !self.state.shelf.query.is_empty();
        if has_text && (is_searching || self.state.shelf.side.is_none()) {
            self.clear_search(window, cx);
        } else if matches!(self.state.shelf.side, Some(Side::Correct(..))) {
            self.cancel_correction(window, cx);
        } else {
            self.open_side(None, cx);
        }
    }

    pub fn choose_language(
        &mut self,
        language: &'static Language,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.words = Words::new(language);
        component::set_locale(language.code);
        let find = self.words.get("find");
        self.search
            .update(cx, |search, cx| search.set_placeholder(find, window, cx));
        window.set_window_title(&self.title());
        self.follow_sheet();
        self.show_menus(cx);
        let code = language.code.to_owned();
        self.work.ask(Ask::Remember(Remember::Language(code)));
        cx.notify();
    }

    fn window_moved(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.frame = Some(frame_of(window.window_bounds()));
        self.remember_frame = Some(cx.spawn(async move |desk, cx| {
            cx.background_executor().timer(REST).await;
            let _ = desk.update(cx, |desk, _| {
                desk.remember_frame = None;
                if let Some(frame) = desk.frame {
                    desk.work.ask(Ask::Remember(Remember::Window(frame)));
                }
            });
        }));
    }

    fn open_name(&self) -> String {
        let open = self.state.open.as_ref();
        let loaded = open.and_then(|o| o.loaded.as_ref());
        loaded.map(|l| l.view.name.clone()).unwrap_or_default()
    }
}

impl Render for Desk {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        look::start();
        let width = window.viewport_size().width;
        let place: AnyElement = match self.state.place {
            Place::Projects => self.projects_page(cx).into_any_element(),
            Place::Shelf => self.shelf_page(width, window, cx),
            Place::Project => self.project_page(width, window, cx).into_any_element(),
            Place::Settings => self.settings_page(window, cx).into_any_element(),
            Place::Refine => self.refine_page(window, cx),
            Place::Sheet => self.sheet_page(window, cx),
            Place::Colour => self.colour_page(window, cx),
            Place::Create => self.create_page(window, cx).into_any_element(),
            Place::Model => self.model_page(window, cx),
            Place::Outline => self.outline_page(window, cx),
            Place::Effect => self.effect_page(window, cx),
            Place::Step => self.step_page(window, cx),
            Place::Shopping => self.shopping_page(window, cx).into_any_element(),
            Place::Mixing => self.mixing_page(window, cx).into_any_element(),
        };
        let cover = self.drop_cover(cx);
        Style::Normal
            .on(div())
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .capture_action(
                cx.listener(|desk, _: &component::input::Paste, window, cx| {
                    desk.before_paste(window, cx);
                }),
            )
            .on_drag_move(
                cx.listener(|desk, event: &DragMoveEvent<ExternalPaths>, _, cx| {
                    let paths = event.drag(cx).clone();
                    desk.dragged(&paths, cx);
                }),
            )
            .bg(GROUND)
            .text_color(TEXT)
            .child(self.top_bar(window, cx))
            .children(self.notices(cx))
            .child(place)
            .child(self.bottom_bar(cx))
            .children(cover)
    }
}

/// In the order of the channels that the window needs.
fn on_screen(picture: &RgbImage) -> RenderImage {
    let (width, height) = picture.dimensions();
    let pixels = picture.pixels().flat_map(|p| [p[2], p[1], p[0], 255]);
    let buffer = RgbaImage::from_raw(width, height, pixels.collect()).expect("4 bytes per pixel");
    RenderImage::new(vec![Page::new(buffer)])
}

fn frame_of(bounds: WindowBounds) -> Frame {
    let is_large = !matches!(bounds, WindowBounds::Windowed(_));
    let own = bounds.get_bounds();
    Frame {
        x: own.origin.x.into(),
        y: own.origin.y.into(),
        width: own.size.width.into(),
        height: own.size.height.into(),
        maximised: is_large,
    }
}

fn window_bounds(frame: Option<Frame>, cx: &App) -> WindowBounds {
    let screens: Vec<[f32; 4]> = cx
        .displays()
        .iter()
        .map(|display| {
            let Bounds { origin, size } = display.bounds();
            [origin.x, origin.y, size.width, size.height].map(f32::from)
        })
        .collect();
    let Some(frame) = frame.filter(|f| f.is_on(&screens)) else {
        return WindowBounds::Windowed(Bounds::centered(None, FIRST_SIZE, cx));
    };
    let bounds = Bounds::<Pixels> {
        origin: point(px(frame.x), px(frame.y)),
        size: size(
            px(frame.width).max(SMALLEST),
            px(frame.height).max(SMALLEST),
        ),
    };
    if frame.maximised {
        WindowBounds::Maximized(bounds)
    } else {
        WindowBounds::Windowed(bounds)
    }
}

/// Prepares colours and keys. Call it once before the first window.
pub fn prepare(cx: &mut App) {
    gpui_kit::init(cx);
    Theme::change(ThemeMode::Dark, None, cx);
    look::dress_kit(cx);
    cx.bind_keys([
        KeyBinding::new("tab", Next, None),
        KeyBinding::new("shift-tab", Previous, None),
        // Otherwise a note would keep the focus.
        KeyBinding::new("tab", Next, Some("Input")),
        KeyBinding::new("shift-tab", Previous, Some("Input")),
        KeyBinding::new(KEYS[0], Quit, None),
        KeyBinding::new(KEYS[1], Find, None),
        KeyBinding::new("escape", Leave, None),
        KeyBinding::new(KEYS[2], Undo, None),
    ]);
    menus::bind_keys(cx);
    // For the whole app, so they also work when nothing has the focus.
    cx.on_action(|_: &Next, cx| move_focus(cx, Window::focus_next));
    cx.on_action(|_: &Previous, cx| move_focus(cx, Window::focus_prev));
    cx.on_action(|_: &HideApp, cx| cx.hide());
    cx.on_action(|_: &HideOthers, cx| cx.hide_other_apps());
}

/// For the whole app, so they also work when nothing has the focus.
fn listen(window: &Window, cx: &mut Context<Desk>) {
    fn on<A: Action>(
        window: &Window,
        cx: &mut Context<Desk>,
        act: impl Fn(&mut Desk, &A, &mut Window, &mut Context<Desk>) + Clone + 'static,
    ) {
        let (window, desk) = (window.window_handle(), cx.weak_entity());
        App::on_action(cx, move |action: &A, cx| {
            let (desk, act) = (desk.clone(), act.clone());
            let action = action.boxed_clone();
            cx.defer(move |cx| {
                let action = action.as_any().downcast_ref().expect("is a copy");
                // Fails only if the window was closed in the meantime.
                let _ = window.update(cx, |_, window, cx| {
                    desk.update(cx, |desk, cx| act(desk, action, window, cx))
                });
            });
        });
    }
    on(window, cx, |desk, _: &Find, window, cx| {
        desk.find(window, cx)
    });
    on(window, cx, |desk, _: &Leave, window, cx| {
        desk.leave(window, cx)
    });
    on(window, cx, |desk, _: &Undo, window, cx| {
        desk.undo_last(window, cx)
    });
    on(window, cx, |desk, _: &Quit, window, cx| {
        if desk.may_leave(Goal::Close, window, cx) {
            cx.quit();
        }
    });
    on(window, cx, |desk, _: &Paste, window, cx| {
        desk.paste_anywhere(window, cx)
    });
    on(window, cx, |desk, _: &NewProject, window, cx| {
        desk.start_project(window, cx)
    });
    on(window, cx, |desk, open: &OpenProject, window, cx| {
        desk.open_recent(&open.folder, window, cx);
    });
    on(window, cx, |desk, show: &ShowFolder, _, cx| {
        desk.show_folder(&show.folder, cx);
    });
    on(window, cx, |desk, edit: &EditArea, window, cx| {
        desk.outline(Some(&edit.area), window, cx);
    });
    on(window, cx, |desk, _: &ShowProjects, window, cx| {
        desk.go(Place::Projects, window, cx)
    });
    on(window, cx, |desk, _: &ShowShelf, window, cx| {
        desk.open_shelf(window, cx)
    });
    on(window, cx, |desk, _: &ShowShopping, window, cx| {
        desk.open_shopping(window, cx)
    });
    on(window, cx, |desk, _: &CloseWindow, window, cx| {
        desk.close_window(window, cx)
    });
    on(window, cx, |_, _: &Minimise, window, _| {
        window.minimize_window()
    });
    on(window, cx, |_, _: &Enlarge, window, _| window.zoom_window());
    on(window, cx, |_, _: &FullScreen, window, _| {
        window.toggle_fullscreen()
    });
    let desk = cx.weak_entity();
    window.on_window_should_close(cx, move |window, cx| {
        let may_leave =
            |desk: &mut Desk, cx: &mut Context<Desk>| desk.may_leave(Goal::Close, window, cx);
        desk.update(cx, may_leave).unwrap_or(true)
    });
}

fn move_focus(cx: &mut App, to: fn(&mut Window, &mut App)) {
    cx.defer(move |cx| {
        if let Some(window) = cx.active_window() {
            // Fails only if the window was closed in the meantime.
            let _ = window.update(cx, |_, window, cx| to(window, cx));
            look::follow_focus();
        }
    });
}

fn open(
    data_dir: &Path,
    is_usual: bool,
    recent: Option<usize>,
    cx: &mut App,
) -> Task<gpui_kit::Result<(AnyWindowHandle, Entity<Desk>)>> {
    let mut start = Start::read(data_dir);
    // The icon of Windows keeps its list while the app is closed, and always starts with the usual
    // folder.
    start.offers_recent = is_usual || !cfg!(target_os = "windows");
    if let Some(index) = recent {
        start = start.with_recent(index);
    }
    let chrome = Chrome::own();
    let options = WindowOptions {
        window_bounds: Some(window_bounds(start.memory.window, cx)),
        window_min_size: Some(size(SMALLEST, SMALLEST)),
        titlebar: Some(chrome.title_bar()),
        app_owns_titlebar_drag: chrome.is_merged(),
        ..Default::default()
    };
    let (waker, mut woken) = mpsc::unbounded();
    let wake: Wake = Arc::new(move || {
        let _ = waker.unbounded_send(());
    });
    let data_dir = data_dir.to_owned();
    gpui_kit::open_window(options, cx, move |window, cx| {
        cx.new(|cx| {
            cx.observe_window_bounds(window, Desk::window_moved)
                .detach();
            cx.spawn_in(window, async move |desk, cx| {
                while woken.next().await.is_some() {
                    if desk.update_in(cx, Desk::receive_all).is_err() {
                        return;
                    }
                }
            })
            .detach();
            Desk::new(&data_dir, start, wake, window, cx)
        })
    })
}

/// Shows the app until its window is closed, with the project at this place among those that the
/// system offered. `is_usual` says whether the program also uses this folder when nothing else is
/// said. Call it on the main thread.
pub fn run(
    data_dir: PathBuf,
    is_usual: bool,
    recent: Option<usize>,
) -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(target_os = "linux")]
    if gpui_kit::guess_compositor() == "headless" {
        return Err("no screen was found: neither WAYLAND_DISPLAY nor DISPLAY is set".into());
    }
    let failure = Arc::new(std::sync::Mutex::new(None));
    let report = failure.clone();
    gpui_kit::application()
        .with_assets(icons::Icons)
        .run(move |cx| {
            prepare(cx);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            let opened = open(&data_dir, is_usual, recent, cx);
            cx.spawn(async move |cx| {
                let opened = opened.await;
                cx.update(|cx| match opened {
                    Ok(_) => cx.activate(true),
                    Err(problem) => {
                        *report.lock().expect("used only here") = Some(problem.to_string());
                        cx.quit();
                    }
                });
            })
            .detach();
        });
    let problem = failure.lock().expect("used only here").take();
    match problem {
        Some(problem) => Err(format!("the window could not be opened: {problem}").into()),
        None => Ok(()),
    }
}
