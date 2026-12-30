//! Outlines from places: strokes on a detail and beside it, as the brush makes them.

use std::{collections::HashMap, sync::Arc};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{
    message::PictureProblem,
    model::Shape,
    outline::{Canvas, Mark, Selection},
    photo::Picture,
    plan::{Labelled, Pictures, PlanArea},
};

/// Radius of the brush for places, as a fraction of the longer side.
pub const PLACES_BRUSH: f64 = 0.006;

/// Strokes that become the outlines of an area. Each has one or more points [x, y] as fractions from
/// 0 to 1 of the upright picture.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Places {
    /// On the detail, through its middle rather than along its edge.
    pub on: Vec<Vec<[f64; 2]>>,
    /// On neighbours that were outlined too and do not belong to it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub beside: Vec<Vec<[f64; 2]>>,
}

/// An area whose outlines were made from places.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Placed {
    pub name: String,
    pub picture: String,
    pub outlines: usize,
    pub corners: usize,
}

impl Places {
    fn check(&self) -> Result<(), String> {
        if self.on.is_empty() {
            return Err("places need at least one stroke in on".into());
        }
        for (field, strokes) in [("on", &self.on), ("beside", &self.beside)] {
            for (index, stroke) in strokes.iter().enumerate() {
                let number = index + 1;
                if stroke.is_empty() {
                    return Err(format!("stroke {number} of places.{field} has no points"));
                }
                let mut values = stroke.iter().flatten();
                if let Some(value) = values.find(|v| !(0.0..=1.0).contains(*v)) {
                    return Err(format!(
                        "stroke {number} of places.{field} has the value {value}. Points are fractions from 0 to 1 of the picture"
                    ));
                }
            }
        }
        Ok(())
    }

    fn select(&self, canvas: Arc<Canvas>) -> Result<Selection, String> {
        let mut selection = Selection::new(canvas, &[]);
        let mark = |points: &Vec<[f64; 2]>, adds: bool| Mark {
            points: points.clone(),
            radius: PLACES_BRUSH,
            adds,
        };
        for (index, stroke) in self.on.iter().enumerate() {
            if !selection.mark(&mark(stroke, true)) {
                return Err(format!(
                    "stroke {} of places.on lies beside the model. Look at the picture again",
                    index + 1
                ));
            }
        }
        for stroke in &self.beside {
            selection.mark(&mark(stroke, false));
        }
        Ok(selection)
    }
}

/// Replaces the places of the areas with the outlines they give. `open` gives a picture that has not
/// been opened yet, and `shape` what is seen in a picture of a model.
pub fn read_places(
    areas: &mut [PlanArea],
    pictures: &mut Pictures,
    open: impl Fn(&Labelled) -> Result<Picture, PictureProblem>,
    shape: impl Fn(&Labelled) -> Result<Option<Shape>, PictureProblem>,
) -> Result<Vec<Placed>, String> {
    let mut placed = Vec::new();
    let mut canvases: HashMap<usize, Arc<Canvas>> = HashMap::new();
    for area in areas {
        let Some(places) = area.places.take() else {
            continue;
        };
        let name = area.name.trim().to_owned();
        let problem = |text: String| format!("{name}: {text}");
        if !area.outlines.is_empty() {
            return Err(problem("give places or outlines, not both".into()));
        }
        places.check().map_err(problem)?;
        let own = pictures.named(
            area.picture.as_deref(),
            "it has places, but there is no picture",
            "it does not say which picture its places are in",
        );
        let own = own.map_err(problem)?;
        let labelled = &mut pictures.list[own];
        let canvas = if let Some(known) = canvases.get(&own) {
            known.clone()
        } else {
            let text = |e: PictureProblem| problem(e.to_string());
            let canvas = match shape(labelled).map_err(text)? {
                Some(shape) => Canvas::of_shape(&shape),
                None => {
                    let picture = open(labelled).map_err(text)?;
                    labelled.picture = Ok(picture.clone());
                    Canvas::new(&picture)
                }
            };
            canvases.entry(own).or_insert(Arc::new(canvas)).clone()
        };
        let outlines = places.select(canvas).map_err(problem)?.outlines();
        if outlines.is_empty() {
            return Err(problem(
                "nothing is left of its places. Move the strokes in beside further away".into(),
            ));
        }
        placed.push(Placed {
            name: name.clone(),
            picture: labelled.label.clone(),
            outlines: outlines.len(),
            corners: outlines.iter().map(Vec::len).sum(),
        });
        area.outlines = outlines;
    }
    Ok(placed)
}

impl Labelled {
    /// What is seen in a new picture of a model. `None` for other pictures.
    pub fn new_shape(&self) -> Result<Option<Shape>, PictureProblem> {
        let new = self.model.as_ref().and_then(|model| model.shape.as_ref());
        let damaged = |_| PictureProblem::ShapeMissing {
            file: self.label.clone(),
            detail: None,
        };
        new.map(|bytes| Shape::read(bytes).map_err(damaged))
            .transpose()
    }
}
