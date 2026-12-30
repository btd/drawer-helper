//! The thread that works out outlines, and reads colours at places of a picture.

use std::{
    collections::{BTreeMap, HashMap},
    sync::{Arc, mpsc::Receiver},
};

use paint_core::{
    message::PictureProblem,
    outline::{Canvas, Mark, Selection},
    photo::Picture,
    point::read_colour,
    project::ProjectPicture,
    projects::Stored,
    reference::Outline,
};

use super::{Answers, Told};

/// One picture of an area that is being outlined: the number of the outlining, and the picture.
pub type SheetKey = (u64, String);

#[derive(Debug)]
pub enum Sketch {
    /// Starts with these outlines. Marks may be sent before the picture is ready.
    Open {
        key: SheetKey,
        stored: Arc<Stored>,
        picture: ProjectPicture,
        saved: Vec<Outline>,
    },
    /// Each has a number that its answer repeats.
    Mark(SheetKey, u64, Mark),
    /// Adds a shape by its corners.
    Draw(SheetKey, u64, Outline),
    Undo(SheetKey, u64),
    /// Forgets all pictures of an outlining.
    Close(u64),
    /// The colour at a place of a picture.
    Point {
        number: u64,
        stored: Arc<Stored>,
        picture: ProjectPicture,
        at: [f64; 2],
    },
}

struct Sheet {
    selection: Selection,
    /// Whether each mark changed the selection, so that taking it back does nothing if not.
    did: Vec<bool>,
    /// The shape in a picture of a model is lost, so the brush has nothing to follow.
    is_lost: bool,
}

impl Sheet {
    fn undo(&mut self) {
        if self.did.pop() == Some(true) {
            self.selection.undo();
        }
    }
}

#[derive(Default)]
struct Sheets {
    open: HashMap<SheetKey, Sheet>,
    /// The picture that was opened last, because it is often needed again.
    last: Option<Picture>,
}

impl Sheets {
    fn picture(
        &mut self,
        stored: &Stored,
        picture: &ProjectPicture,
    ) -> Result<Picture, PictureProblem> {
        if let Some(last) = self.last.as_ref().filter(|p| p.id == picture.id) {
            return Ok(last.clone());
        }
        let opened = stored.open_picture(picture)?;
        self.last = Some(opened.clone());
        Ok(opened)
    }

    /// What the brush follows. With a lost shape there is a canvas to draw on, and the problem.
    fn canvas(
        &mut self,
        stored: &Stored,
        picture: &ProjectPicture,
    ) -> (Option<Canvas>, Result<(), PictureProblem>) {
        let shape = stored.open_shape(picture);
        if let Ok(Some(shape)) = &shape {
            return (Some(Canvas::of_shape(shape)), Ok(()));
        }
        match self.picture(stored, picture) {
            Ok(picture) => (Some(Canvas::new(&picture)), shape.map(|_| ())),
            Err(problem) => (None, Err(problem)),
        }
    }

    /// The sheet that needs new outlines, and the number to answer with.
    fn answer(&mut self, ask: Sketch, answers: &Answers) -> Option<(SheetKey, u64)> {
        match ask {
            Sketch::Open {
                key,
                stored,
                picture,
                saved,
            } => {
                let (canvas, opened) = self.canvas(&stored, &picture);
                if let Some(canvas) = canvas {
                    let sheet = Sheet {
                        selection: Selection::new(Arc::new(canvas), &saved),
                        did: Vec::new(),
                        is_lost: opened.is_err(),
                    };
                    self.open.insert(key.clone(), sheet);
                }
                answers.send(Told::SheetOpened(key, opened));
                None
            }
            Sketch::Mark(key, number, mark) => {
                let sheet = self.open.get_mut(&key)?;
                let did = !sheet.is_lost && sheet.selection.mark(&mark);
                sheet.did.push(did);
                Some((key, number))
            }
            Sketch::Draw(key, number, shape) => {
                let sheet = self.open.get_mut(&key)?;
                let did = sheet.selection.draw(&shape, true);
                sheet.did.push(did);
                Some((key, number))
            }
            Sketch::Undo(key, number) => {
                self.open.get_mut(&key)?.undo();
                Some((key, number))
            }
            Sketch::Close(id) => {
                self.open.retain(|key, _| key.0 != id);
                None
            }
            Sketch::Point {
                number,
                stored,
                picture,
                at,
            } => {
                let opened = self.picture(&stored, &picture).map_err(|e| e.to_string());
                let colour = opened.and_then(|picture| read_colour(&picture, at));
                answers.send(Told::PointRead(number, colour));
                None
            }
        }
    }
}

/// Several marks that arrived in the meantime are answered together.
pub(super) fn run(asks: &Receiver<Sketch>, answers: &Answers) {
    let mut sheets = Sheets::default();
    while let Ok(first) = asks.recv() {
        let mut changed = BTreeMap::new();
        let mut next = Some(first);
        while let Some(ask) = next {
            changed.extend(sheets.answer(ask, answers));
            next = asks.try_recv().ok();
        }
        for (key, number) in changed {
            if let Some(sheet) = sheets.open.get(&key) {
                let outlines = sheet.selection.outlines();
                answers.send(Told::Outlined(key, number, outlines));
            }
        }
    }
}
