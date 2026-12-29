//! Background threads: one reads, saves and calculates in order, one decodes pictures. The window
//! never waits for either.

use std::{
    collections::VecDeque,
    path::{Path, PathBuf},
    sync::{
        Arc, Condvar, Mutex,
        mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    },
    thread,
    time::Duration,
};

use image::RgbImage;
use paint_core::{
    catalogue::{ResolvedPaint, built_in},
    message::PictureProblem,
    mixer::KubelkaMunk,
    project::{ProjectPicture, Shelf, View},
    projects::{DataError, Listing, ProjectStore, Stored},
    shelf::ShelfStore,
    watch::Watch,
};

use crate::memory::{MemoryFile, MemoryProblem, Remember};

/// How often the data folder is checked for changes by others.
const LOOK: Duration = Duration::from_secs(1);
/// Longer side of a picture in a project, and in the list of projects.
const LARGE: u32 = 2048;
const SMALL: u32 = 360;

pub type Outcome<T> = Result<T, Arc<DataError>>;

#[derive(Debug)]
pub enum Ask {
    Projects,
    /// Also reads it again after every change, until another one is asked for.
    Project(String),
    CloseProject,
    Remember(Remember),
    /// Reads everything again now, as after a change by someone else.
    Again,
}

/// A project with everything that depends on the shelf.
#[derive(Clone, Debug)]
pub struct Loaded {
    pub stored: Arc<Stored>,
    pub view: Arc<View>,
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
    Picture(PictureKey, Result<RgbImage, PictureProblem>),
    NotRemembered(MemoryProblem),
}

struct PictureAsk {
    stored: Arc<Stored>,
    picture: ProjectPicture,
    size: PictureSize,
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
        let mut core = Core::new(data_dir, answers.clone());
        let core = thread::spawn(move || core.run(&to_do));
        let waiting = pictures.clone();
        thread::spawn(move || open_pictures(&waiting, &answers));
        Self {
            asks: Some(asks),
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

    /// Waits until everything that was asked for is done. Nothing can be asked for afterwards.
    pub fn finish(&mut self) {
        self.asks = None;
        if let Some(core) = self.core.take() {
            let _ = core.join();
        }
    }

    /// Large pictures come first, because someone is looking at their place.
    pub fn ask_picture(&self, stored: &Arc<Stored>, picture: &ProjectPicture, size: PictureSize) {
        let ask = PictureAsk {
            stored: stored.clone(),
            picture: picture.clone(),
            size,
        };
        let mut asks = self.pictures.asks.lock().expect("no thread panics with it");
        match size {
            PictureSize::Large => asks.0.push_front(ask),
            PictureSize::Small => asks.0.push_back(ask),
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

fn open_pictures(waiting: &Waiting, answers: &Answers) {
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
        let longest = match ask.size {
            PictureSize::Large => LARGE,
            PictureSize::Small => SMALL,
        };
        let opened = ask.stored.open_picture(&ask.picture);
        let key = (ask.picture.id, ask.size);
        answers.send(Told::Picture(key, opened.map(|p| p.reduced(longest))));
    }
}

struct Core {
    data_dir: PathBuf,
    shelf: ShelfStore,
    projects: ProjectStore,
    memory: MemoryFile,
    answers: Answers,
    list_shown: bool,
    project: Option<String>,
}

impl Core {
    fn new(data_dir: &Path, answers: Answers) -> Self {
        Self {
            data_dir: data_dir.to_owned(),
            shelf: ShelfStore::new(data_dir, built_in()),
            projects: ProjectStore::new(data_dir),
            memory: MemoryFile::new(data_dir),
            answers,
            list_shown: false,
            project: None,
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
            Ask::Remember(change) => {
                if let Err(problem) = self.memory.save(&change) {
                    self.answers.send(Told::NotRemembered(problem));
                }
            }
            Ask::Again => self.again(),
        }
    }

    fn again(&self) {
        self.open_project();
        if self.list_shown {
            self.list();
        }
    }

    fn list(&self) {
        let list = self.projects.list().map_err(Arc::new);
        self.answers.send(Told::Projects(list));
    }

    fn open_project(&self) {
        if let Some(folder) = &self.project {
            let project = self.load(folder).map_err(Arc::new);
            self.answers.send(Told::Project(folder.clone(), project));
        }
    }

    fn load(&self, folder: &str) -> Result<Option<Loaded>, DataError> {
        let Some(stored) = self.projects.open(folder)? else {
            return Ok(None);
        };
        let paints: Vec<ResolvedPaint> = self.shelf.paints()?;
        let view = stored.project.view(&KubelkaMunk, &Shelf::new(&paints), &[]);
        Ok(Some(Loaded {
            stored: Arc::new(stored),
            view: Arc::new(view),
        }))
    }
}
