//! Fields with the look of a paint. The core draws them, for the size that the screen needs.

use std::{cell::RefCell, collections::HashMap, sync::Arc};

use gpui_kit::{App, Bounds, Corners, Pixels, RenderImage, Window, canvas, prelude::*};
use paint_core::{
    catalogue::ResolvedPaint,
    colour::{Lab, screen_hex},
    look::{self, Look},
};

/// What a field shows: the colour of something that is not a paint alone, or a paint.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    pub colour: Option<Lab>,
    pub look: Look,
}

impl Sample {
    pub fn of(paint: &ResolvedPaint) -> Self {
        Self {
            colour: paint.lab(),
            look: paint.look,
        }
    }
}

impl From<Option<Lab>> for Sample {
    fn from(colour: Option<Lab>) -> Self {
        Self {
            colour,
            look: Look::Flat,
        }
    }
}

impl From<Lab> for Sample {
    fn from(colour: Lab) -> Self {
        Some(colour).into()
    }
}

/// How many pictures are kept, unless more are on the screen at the same time.
pub const MOST_PICTURES: usize = 100;

/// Without a colour, only the look shows.
const NEUTRAL: Lab = Lab::new(45.0, 0.0, 0.0);

type Key = (Look, String, [u32; 2]);

struct Kept {
    image: Arc<RenderImage>,
    /// The drawing of the window that used it last.
    used: u64,
}

#[derive(Default)]
struct Pictures {
    drawing: u64,
    kept: HashMap<Key, Kept>,
}

thread_local! {
    static PICTURES: RefCell<Pictures> = RefCell::default();
}

/// Tells that the window is drawn anew.
pub(super) fn start() {
    PICTURES.with_borrow_mut(|all| all.drawing += 1);
}

/// How many pictures are kept now.
pub fn kept() -> usize {
    PICTURES.with_borrow(|all| all.kept.len())
}

impl Pictures {
    fn get(&mut self, key: Key, colour: Lab) -> Option<Arc<RenderImage>> {
        if let Some(kept) = self.kept.get_mut(&key) {
            kept.used = self.drawing;
            return Some(kept.image.clone());
        }
        let drawn = look::picture(key.0, colour, key.2).ok()?;
        let image = Arc::new(crate::on_screen(&drawn));
        let kept = Kept {
            image: image.clone(),
            used: self.drawing,
        };
        self.kept.insert(key, kept);
        Some(image)
    }

    /// Those to give back to the window. One that is on the screen now must stay.
    fn too_many(&mut self) -> Vec<Arc<RenderImage>> {
        let mut removed = Vec::new();
        while self.kept.len() > MOST_PICTURES {
            let oldest = self.kept.iter().min_by_key(|(_, kept)| kept.used);
            let Some((key, _)) = oldest.filter(|(_, kept)| kept.used < self.drawing) else {
                break;
            };
            let key = key.clone();
            removed.extend(self.kept.remove(&key).map(|kept| kept.image));
        }
        removed
    }
}

/// Fills the element that it is in.
pub(super) fn surface(sample: Sample, corners: Corners<Pixels>) -> impl IntoElement {
    let colour = sample.colour.unwrap_or(NEUTRAL);
    let draw = move |bounds: Bounds<Pixels>, (), window: &mut Window, cx: &mut App| {
        if !bounds.intersects(&window.content_mask().bounds) {
            return;
        }
        let scale = window.scale_factor();
        let pixels = |side: Pixels| (f32::from(side) * scale).round().max(1.0) as u32;
        let size = [bounds.size.width, bounds.size.height].map(pixels);
        let key = (sample.look, screen_hex(colour), size);
        let (image, removed) =
            PICTURES.with_borrow_mut(|all| (all.get(key, colour), all.too_many()));
        for old in removed {
            cx.drop_image(old, Some(window));
        }
        if let Some(image) = image {
            // It fails only if the graphics memory is full. The plain colour below it stays.
            window
                .paint_image(bounds, bounds, corners, image, 0, false)
                .ok();
        }
    };
    canvas(|_, _, _| (), draw).absolute().inset_0()
}
