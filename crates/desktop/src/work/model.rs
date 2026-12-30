//! The thread that reads and draws a 3D model.

use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
        mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    },
    thread,
    time::Duration,
};

use paint_core::{
    message::ModelProblem,
    model::View,
    stl::{Files, Model},
};

use super::{Answers, SMALL, Told};

/// Longer side of the picture on screen, while the model turns and when it rests.
const COARSE: u32 = 700;
const SHARP: u32 = 1800;
/// How long nothing else must be asked for before the model rests.
const REST: Duration = Duration::from_millis(100);

#[derive(Debug)]
pub enum ModelAsk {
    /// Reads another model. The number tells its answers apart.
    Open {
        number: u64,
        folder: PathBuf,
        files: Option<Vec<String>>,
    },
    /// Only the last of several waiting views is drawn.
    Draw(View),
    /// Draws a view that is saved.
    Take(u64, View),
    /// Stops reading, and releases the model.
    Close,
}

pub(super) struct Models {
    asks: Sender<ModelAsk>,
    /// Number of the model that is wanted, so that reading another one stops.
    wanted: Arc<AtomicU64>,
}

impl Models {
    pub(super) fn start(answers: Answers) -> Self {
        let (asks, to_do) = channel();
        let wanted = Arc::<AtomicU64>::default();
        let own = wanted.clone();
        thread::spawn(move || run(&to_do, &own, &answers));
        Self { asks, wanted }
    }

    pub(super) fn ask(&self, ask: ModelAsk) {
        match &ask {
            ModelAsk::Open { number, .. } => self.wanted.store(*number, Ordering::Relaxed),
            ModelAsk::Close => self.wanted.store(0, Ordering::Relaxed),
            _ => {}
        }
        // Fails only if the thread panicked.
        let _ = self.asks.send(ask);
    }
}

impl Drop for Models {
    fn drop(&mut self) {
        self.wanted.store(0, Ordering::Relaxed);
    }
}

type Opened = Result<Arc<Model>, ModelProblem>;

/// `None` if another model or none is wanted in the meantime.
fn open(
    number: u64,
    folder: &std::path::Path,
    files: Option<&[String]>,
    wanted: &AtomicU64,
    answers: &Answers,
) -> Option<Opened> {
    let files = match Files::find(folder, files) {
        Ok(files) => files,
        Err(problem) => return Some(Err(problem)),
    };
    let model = files.read(|read| {
        let goes_on = wanted.load(Ordering::Relaxed) == number;
        if goes_on {
            answers.send(Told::ModelRead(number, read, files.names.len()));
        }
        goes_on
    })?;
    Some(model.map(Arc::new))
}

fn run(asks: &Receiver<ModelAsk>, wanted: &AtomicU64, answers: &Answers) {
    let mut opened: Option<(u64, Arc<Model>)> = None;
    // A view that is only drawn coarsely so far.
    let mut coarse: Option<View> = None;
    loop {
        let first = if coarse.is_some() {
            match asks.recv_timeout(REST) {
                Ok(ask) => Some(ask),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => return,
            }
        } else {
            match asks.recv() {
                Ok(ask) => Some(ask),
                Err(_) => return,
            }
        };
        let mut waiting: Vec<_> = first.into_iter().chain(asks.try_iter()).collect();
        if waiting.is_empty() {
            if let (Some((number, model)), Some(view)) = (&opened, coarse.take()) {
                let picture = model.draw(&view, SHARP);
                answers.send(Told::ModelDrawn(*number, view, picture, true));
            }
            continue;
        }
        let last = waiting.iter().rposition(|a| matches!(a, ModelAsk::Draw(_)));
        let mut index = 0;
        waiting.retain(|ask| {
            index += 1;
            !matches!(ask, ModelAsk::Draw(_)) || Some(index - 1) == last
        });
        for ask in waiting {
            match ask {
                ModelAsk::Open {
                    number,
                    folder,
                    files,
                } => {
                    (opened, coarse) = (None, None);
                    let model = open(number, &folder, files.as_deref(), wanted, answers);
                    if let Some(Ok(model)) = &model {
                        opened = Some((number, model.clone()));
                    }
                    if let Some(model) = model {
                        answers.send(Told::ModelOpened(number, model));
                    }
                }
                ModelAsk::Draw(view) => {
                    if let Some((number, model)) = &opened {
                        let picture = model.draw(&view, COARSE);
                        answers.send(Told::ModelDrawn(*number, view.clone(), picture, false));
                        coarse = Some(view);
                    }
                }
                ModelAsk::Take(number, view) => {
                    if let Some((_, model)) = &opened {
                        let drawn = Box::new(model.picture(&view));
                        let small = drawn.picture.reduced(SMALL);
                        answers.send(Told::ViewTaken(number, drawn, small));
                    }
                }
                ModelAsk::Close => (opened, coarse) = (None, None),
            }
        }
    }
}
