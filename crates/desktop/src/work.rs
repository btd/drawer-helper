//! Background threads: one reads, saves and calculates in order, one decodes pictures, one works out
//! outlines, one looks at highlights, one draws small pictures of effects and one plans an effect,
//! one reads and draws a 3D model, and one compares the open project with the shelf. The window
//! never waits for any of them.

use std::{
    collections::VecDeque,
    fs,
    io::Cursor,
    path::{Path, PathBuf},
    sync::{
        Arc, Condvar, Mutex,
        mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    },
    thread,
    time::Duration,
};

use image::{ImageFormat, RgbImage};
use paint_core::{
    advice::{Target, TargetResult, Wanted, answer, find_paint},
    catalogue::{PaintRef, ProductType, ResolvedPaint, built_in},
    colour::{Lab, screen_hex},
    ground::Ground,
    highlights::{Choices, Suggestion},
    measure::{Measurement, ReferenceInput, TileInput},
    message::{ModelProblem, PictureProblem, Problem, SheetProblem},
    mix::{self, Mix},
    mixer::KubelkaMunk,
    model::Drawn,
    painting::{Coat, grey_copy},
    photo::Picture,
    plan::{DrawnInput, PictureInput, Pictures, Tones},
    point::read_colour,
    project::{OwnIngredient, Project, ProjectPicture, Shelf, View},
    projects::{DataError, Deleted, Listing, ProjectShopping, ProjectStore, Seen, Stored},
    reference::Outline,
    relief::Relief,
    replacements::With,
    replan::StepChange,
    sheet::found::FoundSheet,
    shelf::{AddOutcome, NewPaint, PaintChange, ShelfStore, Updated},
    stl::Model,
    swatches::{
        MixReading, PaintReadings, Photo, Reference, Removed, Restored, SavedPhoto, Saving,
    },
    watch::Watch,
    weathering::{Layer, Paintwork, weathered},
};

use crate::{
    memory::{MemoryFile, MemoryProblem, Remember},
    state::{ForSheet, Wish},
};

mod change;
mod correct;
mod effects;
mod highlights;
mod model;
mod offers;
mod replace;
mod sheet;
mod sketch;

pub use change::{Change, Changed, ProjectChange, Touched};
pub use correct::{Correction, by_hand};
pub use effects::{EffectAsk, EffectLook, PlanAsk, Planned, SmallPictures};
pub use highlights::{AreaLook, HighlightAsk, Known, Pictures as HighlightPictures};
pub use model::ModelAsk;
pub use replace::{Replaced, Ways};
pub use sketch::{SheetKey, Sketch};

/// How often the data folder is checked for changes by others.
const LOOK: Duration = Duration::from_secs(1);
/// Longer side of a picture in a project, and in the list of projects.
const LARGE: u32 = 2048;
const SMALL: u32 = 800;

pub type Outcome<T> = Result<T, Arc<DataError>>;

#[derive(Debug)]
pub enum Ask {
    Projects,
    /// Also reads it again after every change, until another one is asked for.
    Project(String),
    CloseProject,
    /// The number tells answers apart.
    Change(u64, ProjectChange),
    /// Takes back the change that led to this state.
    Undo(u64, Arc<Stored>),
    Delete(u64, Arc<Stored>),
    /// Saves a project without areas.
    Create(u64, NewProject),
    /// Writes a copied picture to this new file, so that it can be used like any other.
    Paste(PathBuf, Vec<u8>),
    /// A picture for a project that is not created yet.
    Preview(PathBuf),
    /// Also reads it again after every change.
    Shelf,
    Add(Box<NewPaint>),
    /// Whether the user has this paint.
    Own(PaintId, bool),
    /// Whether the user uses paints of this type.
    UseKind(ProductType, bool),
    /// Whether the user cannot get this paint.
    CannotGet(PaintId, bool),
    /// What to do without this paint in these projects. Also answers again after every change,
    /// until none is asked for.
    Ways(Option<(PaintId, ListFor)>),
    /// Does without the paint in these projects, if they still are in this state.
    Replace(u64, Box<(ResolvedPaint, With)>, Vec<Seen>),
    /// Takes back the last change of each of these projects.
    TakeBack(u64, Vec<Seen>),
    Correct(Box<Correction>),
    /// What photos say about this paint. Also answers again after every change, until another one
    /// is asked for.
    Paint(Option<PaintId>),
    /// A picture in which any colour is pointed at.
    OpenColour(PathBuf),
    /// Recipes for a colour without a project. Also answers again after every change, until none is
    /// asked for. The number tells answers apart.
    Recipes(Option<(u64, Want)>),
    OpenPhoto(PathBuf),
    /// Also measures again after every change, until the photo is saved or closed.
    Measure(Box<Draft>),
    /// Needs the revision of what is saved from the photo, if anything is.
    SavePhoto(Box<Draft>, Option<String>),
    /// What is saved from the photo with this id.
    LoadPhoto(String),
    ClosePhoto,
    /// Measurements from the photo with this id: all of them if they still have this revision, or
    /// those of one paint.
    RemoveReadings(String, Part),
    Restore(Box<Removed>),
    /// Takes back that a photo was saved.
    UndoSaving(Box<Saving>),
    /// The number tells answers apart.
    DrawSheet(u64, Wish),
    SaveSheet(Wish),
    /// What to buy. Also answers again after every change, until none is asked for.
    Shopping(Option<ListFor>),
    Remember(Remember),
    /// Reads everything again now, as after a change by someone else.
    Again,
}

/// Whose shopping list it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ListFor {
    /// All unfinished projects.
    All,
    /// The project in this folder.
    Project(String),
}

#[derive(Clone, Debug, Default)]
pub struct NewProject {
    pub name: String,
    pub pictures: Vec<PictureInput>,
    pub drawn: Vec<DrawnInput>,
}

/// A picture on the computer that can be used.
#[derive(Debug)]
pub struct Preview {
    pub file: PathBuf,
    pub id: String,
    pub small: RgbImage,
}

/// A colour to mix.
#[derive(Clone, Debug)]
pub enum Want {
    Colour(Lab),
    Paint(PaintId),
    /// At a place in this picture, as fractions of its sides.
    Point(Arc<Picture>, [f64; 2]),
}

/// A picture in which any colour is pointed at.
#[derive(Debug)]
pub struct ColourPicture {
    pub picture: Arc<Picture>,
    pub view: RgbImage,
}

/// What photos say about a paint.
#[derive(Debug)]
pub struct OfPaint {
    /// `None` if it was never measured alone.
    pub readings: Option<PaintReadings>,
    /// The measured mixes that it is in.
    pub mixes: Vec<MixReading>,
}

#[derive(Clone, Debug)]
pub enum Part {
    All { revision: Option<String> },
    Paint(PaintId),
    Mix(Vec<OwnIngredient>),
}

/// The places in a photo that are measured.
#[derive(Clone, Debug)]
pub struct Draft {
    /// Tells answers apart.
    pub number: u64,
    pub picture: Arc<Picture>,
    /// The picture as it is shown, not corrected.
    pub view: Arc<RgbImage>,
    pub references: Vec<ReferenceInput>,
    pub tiles: Vec<TileInput>,
    /// Whether the picture has to be corrected too.
    pub redraw: bool,
}

#[derive(Debug)]
pub struct Opened {
    pub picture: Arc<Picture>,
    pub view: Arc<RgbImage>,
    /// What is saved from this photo.
    pub saved: Option<Photo>,
    /// The printed page in it. Not searched if something is saved already.
    pub sheet: Result<Option<FoundSheet>, SheetProblem>,
    /// A neutral area of the photo that was saved last.
    pub last: Option<Reference>,
}

/// Names one paint, as the shelf file does.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct PaintId {
    pub vendor: String,
    pub code: String,
}

impl PaintId {
    pub fn of(paint: &ResolvedPaint) -> Self {
        Self {
            vendor: paint.vendor.clone(),
            code: paint.code.clone(),
        }
    }

    pub fn find<'a>(&self, paints: &'a [ResolvedPaint]) -> Option<&'a ResolvedPaint> {
        paints.iter().find(|p| p.is_same(&self.vendor, &self.code))
    }

    pub fn to_ref(&self) -> PaintRef {
        PaintRef {
            vendor: Some(self.vendor.clone()),
            code: Some(self.code.clone()),
            name: None,
        }
    }
}

/// A project with everything that depends on the shelf.
#[derive(Clone, Debug)]
pub struct Loaded {
    pub stored: Arc<Stored>,
    pub view: Arc<View>,
}

impl Loaded {
    fn new(stored: Stored, paints: &[ResolvedPaint]) -> Self {
        let view = stored.project.view(&KubelkaMunk, &Shelf::new(paints), &[]);
        Self {
            stored: Arc::new(stored),
            view: Arc::new(view),
        }
    }
}

/// The colour of a mix. Reads no files, so the window calls it directly.
pub fn try_mix(
    paints: &[ResolvedPaint],
    ingredients: &[OwnIngredient],
    wanted: Option<Lab>,
) -> Result<Mix, String> {
    mix::try_mix(&KubelkaMunk, &Shelf::new(paints), ingredients, wanted)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PictureSize {
    Large,
    Small,
}

/// Identifies a picture by its content.
pub type PictureKey = (String, PictureSize);

#[derive(Debug)]
pub enum Told {
    Projects(Outcome<Listing>),
    /// `None` when there is no such project any more.
    Project(String, Outcome<Option<Loaded>>),
    /// What today's shelf would change in the project that was told with this view.
    Compared(Arc<View>, Vec<StepChange>),
    Changed(u64, Outcome<Box<Changed>>),
    Deleted(u64, Outcome<Deleted>),
    Created(u64, Outcome<Arc<Stored>>),
    Previewed(Result<Preview, PictureProblem>),
    /// Whether the picture can be outlined.
    SheetOpened(SheetKey, Result<(), PictureProblem>),
    /// The outlines after the mark with this number.
    Outlined(SheetKey, u64, Vec<Outline>),
    PointRead(u64, Result<Lab, String>),
    /// What suits the area that was asked for with this number, and its colours if they are known.
    Suggested(u64, Suggestion, Option<Tones>),
    /// A small picture of each highlight on it. `None` if there is nothing to draw.
    HighlightsDrawn(u64, Option<Box<(Choices, HighlightPictures)>>),
    /// Small pictures of effects, in the order they were asked for. `None` where it shows nowhere.
    EffectsDrawn(u64, Vec<Option<RgbImage>>),
    /// The effect that was asked for with this number. Fails with the reason of the core.
    EffectPlanned(u64, Result<Box<Planned>, String>),
    Picture(PictureKey, Result<RgbImage, PictureProblem>),
    Drawn(DrawnKey, Result<RgbImage, PictureProblem>),
    /// Every known paint, also those that the user does not have.
    Shelf(Outcome<Arc<Vec<ResolvedPaint>>>),
    ForSheet(ForSheet),
    /// The pages of the sheet that was asked for with this number.
    SheetDrawn(u64, Outcome<Vec<RgbImage>>),
    /// Where the sheet is.
    SheetSaved(Outcome<PathBuf>),
    Added(Outcome<Box<AddOutcome>>),
    Owned(Outcome<Box<Updated>>),
    /// Something that has no other answer was saved on the shelf.
    ShelfSaved(Outcome<()>),
    Ways(PaintId, ListFor, Outcome<Box<Ways>>),
    /// Something was taken instead of a paint, or taken back.
    Replaced(u64, Outcome<Box<Replaced>>),
    /// `None` if someone else changed the same in the meantime. Nothing is saved then.
    PaintCorrected(Outcome<Option<Box<Updated>>>),
    ColourOpened(Result<ColourPicture, PictureProblem>),
    Recipes(u64, Outcome<Box<TargetResult>>),
    /// `None` if the paint was never measured.
    Readings(PaintId, Box<OfPaint>),
    PhotoOpened(Box<Result<Opened, PictureProblem>>),
    Measured(u64, Outcome<Box<Measurement>>),
    /// The photo in corrected colours.
    Corrected(RgbImage),
    PhotoSaved(Outcome<Box<SavedPhoto>>),
    PhotoLoaded(Outcome<Option<Box<Photo>>>),
    ReadingsRemoved(Outcome<Box<Removed>>),
    Restored(Outcome<Box<Restored>>),
    SavingUndone(Outcome<()>),
    Shopping(ListFor, Outcome<ProjectShopping>),
    /// How many files of the model with this number are read, and how many there are.
    ModelRead(u64, usize, usize),
    ModelOpened(u64, Result<Arc<Model>, ModelProblem>),
    /// A view of the model with this number, and whether it is as sharp as it gets.
    ModelDrawn(u64, paint_core::model::View, RgbImage, bool),
    /// A view that is ready to be saved, and a small copy of it.
    ViewTaken(u64, Box<Drawn>, RgbImage),
    NotRemembered(MemoryProblem),
}

/// A picture that is not shown as it is.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawnKey {
    /// Id of the picture.
    pub picture: String,
    pub is_grey: bool,
    /// The areas that are shown in their planned colours, the later ones on top.
    pub coats: Vec<Coat>,
    /// Effects on them, the later ones on top.
    pub layers: Vec<Layer>,
    /// How far from above the picture is seen, in degrees.
    pub above: f64,
}

impl DrawnKey {
    /// Of the same picture and in the same way, maybe with other colours.
    pub fn is_like(&self, other: &Self) -> bool {
        self.picture == other.picture && self.is_grey == other.is_grey
    }

    /// Whether they differ only in their effects.
    fn has_same_ground(&self, other: &Self) -> bool {
        self.is_like(other) && self.coats == other.coats && self.above == other.above
    }
}

/// A picture that is drawn again and again while the user paints.
struct Canvas {
    picture: RgbImage,
    relief: Option<Relief>,
    /// What was drawn last without effects, and what effects lie on. A stroke changes neither.
    clean: Option<(DrawnKey, RgbImage, Option<Ground>)>,
}

impl Canvas {
    fn draw(&mut self, key: &DrawnKey) -> RgbImage {
        let coats = &key.coats;
        let work = Paintwork {
            coats,
            layers: &[],
            relief: self.relief.as_ref(),
            above: key.above,
        };
        let picture = &self.picture;
        let old = self.clean.take();
        let old = old.filter(|(old, ..)| old.has_same_ground(key));
        let (_, clean, ground) = self.clean.insert(old.unwrap_or_else(|| {
            let clean = if key.is_grey {
                grey_copy(picture, coats, self.relief.as_ref())
            } else {
                work.clean(picture)
            };
            (key.clone(), clean, None)
        }));
        if key.layers.is_empty() {
            return clean.clone();
        }
        let ground = ground.get_or_insert_with(|| work.ground(picture));
        let layers = key.layers.iter().cloned();
        let layers: Vec<_> = if key.is_grey {
            layers.map(Layer::grey).collect()
        } else {
            layers.collect()
        };
        weathered(clean, ground, &layers)
    }
}

enum Kind {
    Colour(PictureSize),
    Drawn(DrawnKey),
}

struct PictureAsk {
    stored: Arc<Stored>,
    picture: ProjectPicture,
    kind: Kind,
}

#[derive(Default)]
struct Waiting {
    asks: Mutex<(VecDeque<PictureAsk>, bool)>,
    changed: Condvar,
}

/// Wakes the window. Called from the background threads.
pub type Wake = Arc<dyn Fn() + Send + Sync>;

/// The threads end when this is dropped.
pub struct Work {
    asks: Option<Sender<Ask>>,
    sketches: Sender<Sketch>,
    highlights: Sender<HighlightAsk>,
    effects: Sender<EffectAsk>,
    plans: Sender<PlanAsk>,
    models: model::Models,
    core: Option<thread::JoinHandle<()>>,
    told: Receiver<Told>,
    pictures: Arc<Waiting>,
}

impl Work {
    pub fn start(data_dir: &Path, wake: Wake) -> Self {
        let (asks, to_do) = channel();
        let (tell, told) = channel();
        let pictures = Arc::<Waiting>::default();
        let answers = Answers { tell, wake };
        let (compare, to_compare) = channel();
        let own = answers.clone();
        thread::spawn(move || offers::run(&to_compare, &own));
        let mut core = Core::new(data_dir, answers.clone(), compare);
        let core = thread::spawn(move || core.run(&to_do));
        let waiting = pictures.clone();
        let (sketches, to_draw) = channel();
        let own = answers.clone();
        thread::spawn(move || sketch::run(&to_draw, &own));
        let (highlights, to_highlight) = channel();
        let own = answers.clone();
        thread::spawn(move || highlights::run(&to_highlight, &own));
        let (effects, to_effect) = channel();
        let own = answers.clone();
        thread::spawn(move || effects::draw(&to_effect, &own));
        let (plans, to_plan) = channel();
        let own = answers.clone();
        thread::spawn(move || effects::plan(&to_plan, &own));
        let models = model::Models::start(answers.clone());
        thread::spawn(move || open_pictures(&waiting, &answers));
        Self {
            asks: Some(asks),
            sketches,
            highlights,
            effects,
            plans,
            models,
            core: Some(core),
            told,
            pictures,
        }
    }

    pub fn ask(&self, ask: Ask) {
        if let Some(asks) = &self.asks {
            // Fails only if the thread panicked.
            let _ = asks.send(ask);
        }
    }

    pub fn sketch(&self, ask: Sketch) {
        // Fails only if the thread panicked.
        let _ = self.sketches.send(ask);
    }

    /// Only the last one that was asked for is worked out.
    pub fn highlights(&self, ask: HighlightAsk) {
        // Fails only if the thread panicked.
        let _ = self.highlights.send(ask);
    }

    /// Only the last ones that were asked for are drawn.
    pub fn effects(&self, ask: EffectAsk) {
        // Fails only if the thread panicked.
        let _ = self.effects.send(ask);
    }

    /// Only the last one that was asked for is planned.
    pub fn plan_effect(&self, ask: PlanAsk) {
        // Fails only if the thread panicked.
        let _ = self.plans.send(ask);
    }

    pub fn model(&self, ask: ModelAsk) {
        self.models.ask(ask);
    }

    /// Waits until everything that was asked for is done. Nothing can be asked for afterwards.
    pub fn finish(&mut self) {
        self.asks = None;
        if let Some(core) = self.core.take() {
            let _ = core.join();
        }
    }

    /// Large pictures come first, because someone is looking at their place.
    pub fn ask_picture(&self, stored: &Arc<Stored>, picture: &ProjectPicture, size: PictureSize) {
        self.ask_kind(stored, picture, Kind::Colour(size));
    }

    /// Only the last one that was asked for is drawn.
    /// What was asked before and is not drawn yet is not needed any more.
    pub fn ask_drawn(&self, stored: &Arc<Stored>, asked: Vec<(ProjectPicture, DrawnKey)>) {
        let mut asks = self.pictures.asks.lock().expect("no thread panics with it");
        asks.0.retain(|a| !matches!(a.kind, Kind::Drawn(_)));
        // The first one is drawn first.
        for (picture, key) in asked.into_iter().rev() {
            asks.0.push_front(PictureAsk {
                stored: stored.clone(),
                picture,
                kind: Kind::Drawn(key),
            });
        }
        self.pictures.changed.notify_all();
    }

    fn ask_kind(&self, stored: &Arc<Stored>, picture: &ProjectPicture, kind: Kind) {
        let is_last = matches!(kind, Kind::Colour(PictureSize::Small));
        let ask = PictureAsk {
            stored: stored.clone(),
            picture: picture.clone(),
            kind,
        };
        let mut asks = self.pictures.asks.lock().expect("no thread panics with it");
        if is_last {
            asks.0.push_back(ask);
        } else {
            asks.0.push_front(ask);
        }
        self.pictures.changed.notify_one();
    }

    pub fn next(&self) -> Option<Told> {
        self.told.try_recv().ok()
    }
}

impl Drop for Work {
    fn drop(&mut self) {
        self.finish();
        if let Ok(mut asks) = self.pictures.asks.lock() {
            asks.1 = true;
        }
        self.pictures.changed.notify_one();
    }
}

#[derive(Clone)]
struct Answers {
    tell: Sender<Told>,
    wake: Wake,
}

impl Answers {
    fn send(&self, told: Told) {
        if self.tell.send(told).is_ok() {
            (self.wake)();
        }
    }
}

/// A copied picture as PNG, if it has a format that files cannot have here.
fn as_png(bytes: &[u8]) -> Option<Vec<u8>> {
    let format = image::guess_format(bytes).ok()?;
    if !matches!(format, ImageFormat::Bmp | ImageFormat::Tiff) {
        return None;
    }
    let picture = image::load_from_memory_with_format(bytes, format).ok()?;
    let mut png = Cursor::new(Vec::new());
    picture.write_to(&mut png, ImageFormat::Png).ok()?;
    Some(png.into_inner())
}

fn open_pictures(waiting: &Waiting, answers: &Answers) {
    // While the user paints, the same picture is drawn again and again.
    let mut last: Option<(String, Canvas)> = None;
    loop {
        let mut asks = waiting.asks.lock().expect("no thread panics with it");
        let ask = loop {
            if asks.1 {
                return;
            }
            if let Some(ask) = asks.0.pop_front() {
                break ask;
            }
            asks = waiting
                .changed
                .wait(asks)
                .expect("no thread panics with it");
        };
        drop(asks);
        let open = || ask.stored.open_picture(&ask.picture);
        answers.send(match ask.kind {
            Kind::Colour(size) => {
                let told = |size, picture| Told::Picture((ask.picture.id.clone(), size), picture);
                let picture = open();
                let small = picture.as_ref().map(|p| p.reduced(SMALL));
                let small = told(PictureSize::Small, small.map_err(Clone::clone));
                if size == PictureSize::Large {
                    answers.send(small);
                    told(size, picture.map(|p| p.reduced(LARGE)))
                } else {
                    small
                }
            }
            Kind::Drawn(key) => {
                if last.as_ref().is_none_or(|(id, _)| *id != key.picture) {
                    last = None;
                }
                let canvas = match last.take() {
                    Some((_, seen)) => Ok(seen),
                    None => open().map(|picture| Canvas {
                        picture: picture.reduced(LARGE),
                        relief: ask.stored.relief(&ask.picture),
                        clean: None,
                    }),
                };
                let copy = canvas.map(|mut canvas| {
                    let copy = canvas.draw(&key);
                    last = Some((key.picture.clone(), canvas));
                    copy
                });
                Told::Drawn(key, copy)
            }
        });
    }
}

struct Core {
    data_dir: PathBuf,
    shelf: ShelfStore,
    projects: ProjectStore,
    memory: MemoryFile,
    answers: Answers,
    compare: Sender<offers::Compare>,
    list_shown: bool,
    shelf_shown: bool,
    project: Option<String>,
    paint: Option<PaintId>,
    without: Option<(PaintId, ListFor)>,
    wanted: Option<(u64, Want)>,
    draft: Option<Draft>,
    shopping: Option<ListFor>,
}

impl Core {
    fn new(data_dir: &Path, answers: Answers, compare: Sender<offers::Compare>) -> Self {
        Self {
            data_dir: data_dir.to_owned(),
            shelf: ShelfStore::new(data_dir, built_in()),
            projects: ProjectStore::new(data_dir),
            memory: MemoryFile::new(data_dir),
            answers,
            compare,
            list_shown: false,
            shelf_shown: false,
            project: None,
            paint: None,
            without: None,
            wanted: None,
            draft: None,
            shopping: None,
        }
    }

    fn run(&mut self, to_do: &Receiver<Ask>) {
        let mut watch = Watch::new(&self.data_dir);
        loop {
            match to_do.recv_timeout(LOOK) {
                Ok(ask) => self.answer(ask),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            let changed = watch.look();
            if changed.any() {
                self.again();
            }
        }
    }

    fn answer(&mut self, ask: Ask) {
        match ask {
            Ask::Projects => {
                self.list_shown = true;
                self.list();
            }
            Ask::Project(folder) => {
                self.project = Some(folder);
                self.open_project();
            }
            Ask::CloseProject => self.project = None,
            Ask::Change(number, change) => {
                let changed = self.change(&change);
                self.changed(number, changed);
            }
            Ask::Undo(number, seen) => {
                let undone = self.undo(&seen);
                self.changed(number, undone);
            }
            Ask::Delete(number, seen) => {
                let deleted = self.delete(&seen).map_err(Arc::new);
                if deleted.is_ok() {
                    // That it is gone is no news.
                    self.project.take_if(|own| *own == seen.folder());
                    self.answers.send(Told::Deleted(number, deleted));
                    self.again();
                } else {
                    self.again();
                    self.answers.send(Told::Deleted(number, deleted));
                }
            }
            Ask::Create(number, new) => {
                let created = self.create(&new).map(Arc::new).map_err(Arc::new);
                self.answers.send(Told::Created(number, created));
                self.again();
            }
            Ask::Paste(file, bytes) => {
                let bytes = as_png(&bytes).unwrap_or(bytes);
                // If this fails, using the file says that it cannot be opened.
                let _ = file.parent().map_or(Ok(()), fs::create_dir_all);
                let _ = fs::write(&file, bytes);
            }
            Ask::Preview(file) => {
                let picture = Picture::open(&file);
                let preview = picture.map(|picture| Preview {
                    small: picture.reduced(SMALL),
                    id: picture.id,
                    file,
                });
                self.answers.send(Told::Previewed(preview));
            }
            Ask::Shelf => {
                self.shelf_shown = true;
                self.read_shelf();
            }
            Ask::Add(new) => {
                let added = self.shelf.add(vec![*new]).map_err(Arc::new);
                self.again();
                let added = added.map(|mut a| Box::new(a.pop().expect("one for each")));
                self.answers.send(Told::Added(added));
            }
            Ask::Own(paint, owned) => {
                let change = PaintChange {
                    owned: Some(owned),
                    ..Default::default()
                };
                let updated = self.shelf.update(&paint.to_ref(), change);
                self.again();
                let updated = updated.map(Box::new).map_err(Arc::new);
                self.answers.send(Told::Owned(updated));
            }
            Ask::UseKind(kind, is_used) => {
                let (off, on): (&[_], &[_]) = if is_used {
                    (&[], &[kind])
                } else {
                    (&[kind], &[])
                };
                let set = self.shelf.set_kinds(off, on);
                self.again();
                let set = set.map(drop).map_err(Arc::new);
                self.answers.send(Told::ShelfSaved(set));
            }
            Ask::CannotGet(paint, unavailable) => {
                let change = PaintChange {
                    unavailable: Some(unavailable),
                    ..Default::default()
                };
                let marked = self.shelf.update(&paint.to_ref(), change);
                self.again();
                let marked = marked.map(drop).map_err(Arc::new);
                self.answers.send(Told::ShelfSaved(marked));
            }
            Ask::Ways(without) => {
                self.without = without;
                self.find_ways();
            }
            Ask::Replace(number, what, projects) => {
                let (paint, with) = *what;
                let replaced = self.replace(&paint, &with, &projects);
                self.replaced(number, replaced);
            }
            Ask::TakeBack(number, projects) => {
                let back = self.take_back(&projects);
                self.replaced(number, back);
            }
            Ask::Paint(paint) => {
                self.paint = paint;
                self.about_paint();
            }
            Ask::Correct(correction) => {
                let corrected = self.correct(*correction);
                self.again();
                let corrected = corrected.map(|c| c.map(Box::new)).map_err(Arc::new);
                self.answers.send(Told::PaintCorrected(corrected));
            }
            Ask::OpenColour(file) => {
                let opened = Picture::open(&file).map(|picture| ColourPicture {
                    view: picture.reduced(LARGE),
                    picture: Arc::new(picture),
                });
                self.answers.send(Told::ColourOpened(opened));
            }
            Ask::Recipes(wanted) => {
                self.wanted = wanted;
                self.find_recipes();
            }
            Ask::DrawSheet(number, wish) => self.draw_sheet(number, wish),
            Ask::SaveSheet(wish) => self.save_sheet(wish),
            Ask::OpenPhoto(file) => {
                let opened = Box::new(self.open_photo(&file));
                self.answers.send(Told::PhotoOpened(opened));
            }
            Ask::Measure(draft) => {
                self.measure(&draft);
                self.draft = Some(*draft);
            }
            Ask::SavePhoto(draft, revision) => {
                let Draft {
                    picture,
                    references,
                    tiles,
                    ..
                } = *draft;
                let revision = revision.as_deref();
                let saved = self
                    .shelf
                    .save_picture(picture, &references, &tiles, revision);
                if saved.is_ok() {
                    self.draft = None;
                }
                self.again();
                let saved = saved.map(Box::new).map_err(Arc::new);
                self.answers.send(Told::PhotoSaved(saved));
            }
            Ask::LoadPhoto(id) => {
                let saved = self.saved_photo(&id).map(|p| p.map(Box::new));
                self.answers
                    .send(Told::PhotoLoaded(saved.map_err(Arc::new)));
            }
            Ask::ClosePhoto => self.draft = None,
            Ask::RemoveReadings(photo, part) => {
                let removed = self.remove_readings(&photo, part);
                if removed.is_ok() {
                    self.draft = None;
                }
                self.again();
                let removed = removed.map(Box::new).map_err(Arc::new);
                self.answers.send(Told::ReadingsRemoved(removed));
            }
            Ask::Restore(removed) => {
                let restored = self.shelf.restore_readings(&removed);
                self.again();
                let restored = restored.map(Box::new).map_err(Arc::new);
                self.answers.send(Told::Restored(restored));
            }
            Ask::UndoSaving(saving) => {
                let undone = self.shelf.undo_saving(&saving);
                self.again();
                let undone = undone.map(|_| ()).map_err(Arc::new);
                self.answers.send(Told::SavingUndone(undone));
            }
            Ask::Shopping(of) => {
                self.shopping = of;
                self.shop();
            }
            Ask::Remember(change) => {
                if let Err(problem) = self.memory.save(&change) {
                    self.answers.send(Told::NotRemembered(problem));
                }
            }
            Ask::Again => self.again(),
        }
    }

    /// A change is told before what is read again, so that the app knows that it is its own. A
    /// refusal is told after it, so that the next attempt starts from the newest state.
    fn changed(&self, number: u64, outcome: Result<Changed, DataError>) {
        let outcome = outcome.map(Box::new).map_err(Arc::new);
        if outcome.is_err() {
            self.again();
            self.answers.send(Told::Changed(number, outcome));
        } else {
            self.answers.send(Told::Changed(number, outcome));
            self.again();
        }
    }

    fn again(&self) {
        if self.shelf_shown {
            self.read_shelf();
            self.about_paint();
        }
        self.find_ways();
        self.find_recipes();
        if let Some(draft) = &self.draft {
            let draft = Draft {
                redraw: true,
                ..draft.clone()
            };
            self.measure(&draft);
        }
        self.open_project();
        if self.list_shown {
            self.list();
        }
        self.shop();
    }

    fn create(&self, new: &NewProject) -> Result<Stored, DataError> {
        let refused = |text| DataError::Request(Problem::Call(text));
        self.projects.check_new(&new.name, None)?;
        let mut pictures = Pictures::default();
        pictures.add_all(&new.pictures).map_err(refused)?;
        for own in &new.drawn {
            let added = pictures.add_drawn(&own.label, own.kind, own.drawn.clone());
            added.map_err(refused)?;
        }
        let project = Project::without_areas(&new.name, None, &pictures).map_err(refused)?;
        self.projects.save_new(project, &pictures, None)
    }

    fn list(&self) {
        let list = self.projects.list().map_err(Arc::new);
        self.answers.send(Told::Projects(list));
    }

    fn open_photo(&self, file: &Path) -> Result<Opened, PictureProblem> {
        let picture = Picture::open(file)?;
        // A damaged file is told when measuring.
        let mut photos = self.shelf.swatches().unwrap_or_default().photos;
        let last = photos.last().and_then(|p| p.references.last()).cloned();
        let own = photos.iter().position(|p| p.id == picture.id);
        let picture = Arc::new(picture);
        let saved = own.map(|at| photos.swap_remove(at));
        let sheet = if saved.is_some() {
            Ok(None)
        } else {
            self.find_sheet(&picture)
        };
        Ok(Opened {
            view: Arc::new(picture.reduced(LARGE)),
            picture,
            saved,
            sheet,
            last,
        })
    }

    fn find_sheet(&self, picture: &Arc<Picture>) -> Result<Option<FoundSheet>, SheetProblem> {
        match self.shelf.find_sheet(picture) {
            Ok(sheet) => Ok(Some(sheet)),
            Err(DataError::Request(Problem::Sheet(SheetProblem::NoSheet))) => Ok(None),
            Err(DataError::Request(Problem::Sheet(problem))) => Err(problem),
            // A damaged file is told when measuring.
            Err(_) => Ok(None),
        }
    }

    fn saved_photo(&self, id: &str) -> Result<Option<Photo>, DataError> {
        let photos = self.shelf.swatches()?.photos;
        Ok(photos.into_iter().find(|p| p.id == id))
    }

    fn measure(&self, draft: &Draft) {
        let picture = draft.picture.clone();
        let measured = self
            .shelf
            .measure_picture(picture, &draft.references, &draft.tiles);
        if let (Ok(measurement), true) = (&measured, draft.redraw) {
            let corrected = measurement.corrected((*draft.view).clone());
            self.answers.send(Told::Corrected(corrected));
        }
        let measured = measured.map(Box::new).map_err(Arc::new);
        self.answers.send(Told::Measured(draft.number, measured));
    }

    fn remove_readings(&self, photo: &str, part: Part) -> Result<Removed, DataError> {
        let paint = match part {
            Part::Paint(paint) => Some(paint.to_ref()),
            Part::Mix(mix) => return Ok(self.shelf.remove_mix(photo, &mix)?.removed),
            Part::All { revision } => {
                let saved = self.saved_photo(photo)?;
                if saved.as_ref().map(Photo::revision) != revision {
                    let file = saved.map(|p| p.file).unwrap_or_default();
                    return Err(DataError::Request(Problem::PhotoChanged(file)));
                }
                None
            }
        };
        let done = self.shelf.remove_readings(photo, paint.as_ref())?;
        Ok(done.removed)
    }

    /// Says nothing if the shelf cannot be read, because that is told in its place.
    fn about_paint(&self) {
        let Some(id) = &self.paint else { return };
        if let (Ok(readings), Ok(mut mixes)) = (self.shelf.readings(), self.shelf.mixes()) {
            let mut readings = readings.into_iter();
            let readings = readings.find(|r| r.paint.is_same(&id.vendor, &id.code));
            mixes.retain(|m| m.has(&id.vendor, &id.code));
            let told = Box::new(OfPaint { readings, mixes });
            self.answers.send(Told::Readings(id.clone(), told));
        }
    }

    fn find_recipes(&self) {
        if let Some((number, want)) = &self.wanted {
            let result = self.recipes_for(want).map(Box::new).map_err(Arc::new);
            self.answers.send(Told::Recipes(*number, result));
        }
    }

    fn recipes_for(&self, want: &Want) -> Result<TargetResult, DataError> {
        let refused = |text| DataError::Request(Problem::Call(text));
        let paints = self.shelf.paints()?;
        let wanted = match want {
            Want::Colour(colour) => Wanted::Colour(*colour),
            Want::Paint(id) => {
                let paint = find_paint(&paints, &id.to_ref()).map_err(refused)?;
                Wanted::Paint(Box::new(paint.clone()))
            }
            Want::Point(picture, at) => Wanted::Colour(read_colour(picture, *at).map_err(refused)?),
        };
        let name = match &wanted {
            Wanted::Colour(colour) => screen_hex(*colour),
            Wanted::Paint(paint) => paint.label(),
        };
        let mut report = answer(&KubelkaMunk, &paints, vec![Target::new(name, wanted)]);
        Ok(report.results.pop().expect("one for each target"))
    }

    fn read_shelf(&self) {
        let paints = self.shelf.paints().map(Arc::new).map_err(Arc::new);
        if let Ok(paints) = &paints {
            let can = self.for_sheet(paints);
            self.answers.send(Told::ForSheet(can));
        }
        self.answers.send(Told::Shelf(paints));
    }

    fn open_project(&self) {
        if let Some(folder) = &self.project {
            let project = self.load(folder).map_err(Arc::new);
            let mut compare = None;
            let project = project.map(|found| {
                let (loaded, paints) = found?;
                compare = Some(offers::Compare {
                    loaded: loaded.clone(),
                    paints,
                });
                Some(loaded)
            });
            self.answers.send(Told::Project(folder.clone(), project));
            if let Some(compare) = compare {
                // Fails only if the thread panicked.
                let _ = self.compare.send(compare);
            }
        }
    }

    fn load(&self, folder: &str) -> Result<Option<(Loaded, Vec<ResolvedPaint>)>, DataError> {
        let Some(stored) = self.projects.open(folder)? else {
            return Ok(None);
        };
        let paints = self.shelf.paints()?;
        Ok(Some((Loaded::new(stored, &paints), paints)))
    }

    fn shop(&self) {
        let Some(of) = &self.shopping else { return };
        if let Some(list) = self.shopping_list(of).transpose() {
            let list = list.map_err(Arc::new);
            self.answers.send(Told::Shopping(of.clone(), list));
        }
    }

    /// No names for all projects. `None` if the project is gone, because that is told in its place.
    fn names(&self, of: &ListFor) -> Result<Option<Vec<String>>, DataError> {
        Ok(match of {
            ListFor::All => Some(Vec::new()),
            ListFor::Project(folder) => {
                let stored = self.projects.open(folder)?;
                stored.map(|stored| vec![stored.project.name])
            }
        })
    }

    fn shopping_list(&self, of: &ListFor) -> Result<Option<ProjectShopping>, DataError> {
        let Some(names) = self.names(of)? else {
            return Ok(None);
        };
        let paints = self.shelf.paints()?;
        self.projects.shopping(&names, &paints).map(Some)
    }
}
