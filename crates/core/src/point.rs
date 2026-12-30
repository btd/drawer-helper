//! Colours that are given as places in pictures. They become values before anything is planned.

use std::borrow::Cow;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde_json::{Map, Value};

use crate::{
    colour::{Colour, Lab},
    message::PictureProblem,
    photo::Picture,
    plan::{Labelled, Pictures, PlanArea},
    project::{StepAt, saved_colour},
};

/// The input of a colour that may also be a place in a picture. Only describes it.
pub struct ColourOrPoint;

impl JsonSchema for ColourOrPoint {
    fn schema_name() -> Cow<'static, str> {
        "ColourOrPoint".into()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "anyOf": [
                generator.subschema_for::<Colour>(),
                {
                    "type": "object",
                    "description": "The colour at a place in a picture, without correction for light",
                    "properties": {
                        "picture": {
                            "type": "string",
                            "description": "Label of the picture. Needed when there are several",
                        },
                        "at": {
                            "type": "array",
                            "items": { "type": "number" },
                            "description": "[x, y] as fractions from 0 to 1 of the upright picture",
                        },
                    },
                    "required": ["at"],
                },
            ]
        })
    }
}

/// A place in a picture and the colour that was read there.
#[derive(Clone, Debug)]
pub struct Point {
    /// What the colour is for, for example "cloak base".
    pub name: String,
    pub at: [f64; 2],
    pub colour: Lab,
}

#[derive(Clone, Debug)]
pub struct PointPicture {
    pub label: String,
    pub picture: Picture,
    pub points: Vec<Point>,
}

/// Adds a point to its picture.
pub fn add_point(pictures: &mut Vec<PointPicture>, label: &str, picture: &Picture, point: Point) {
    if let Some(known) = pictures.iter_mut().find(|p| p.picture.id == picture.id) {
        known.points.push(point);
        return;
    }
    pictures.push(PointPicture {
        label: label.to_owned(),
        picture: picture.clone(),
        points: vec![point],
    });
}

/// `[x, y]` of a point.
pub fn read_at(at: Option<&Value>) -> Result<[f64; 2], String> {
    const EXAMPLE: &str =
        "Give at as [x, y] from 0 to 1 of the upright picture, for example {\"at\": [0.42, 0.31]}";
    let at = at.ok_or_else(|| format!("a picture is given, but no point. {EXAMPLE}"))?;
    let parts = at.as_array().filter(|parts| parts.len() == 2);
    let parts = parts.and_then(|parts| Some([parts[0].as_f64()?, parts[1].as_f64()?]));
    parts
        .filter(|parts| parts.iter().all(|v| (0.0..=1.0).contains(v)))
        .ok_or_else(|| format!("{at} is not a point. {EXAMPLE}"))
}

/// The colour at a point as it is saved.
pub fn read_colour(picture: &Picture, at: [f64; 2]) -> Result<Lab, String> {
    let colour = picture.colour_at(at).map_err(|e| e.to_string())?;
    Ok(saved_colour(colour).lab())
}

fn as_point(colour: &Value) -> Option<&Map<String, Value>> {
    let fields = colour.as_object()?;
    (fields.contains_key("at") || fields.contains_key("picture")).then_some(fields)
}

/// Replaces every point in the colours of the areas with the colour there. `open` gives a picture
/// that has not been opened yet.
pub fn read_points(
    areas: &mut [PlanArea],
    pictures: &mut Pictures,
    open: impl Fn(&Labelled) -> Result<Picture, PictureProblem>,
) -> Result<Vec<PointPicture>, String> {
    let mut read = Vec::new();
    for area in areas {
        let name = area.name.trim().to_owned();
        for (step, colour) in area.colours.steps_mut() {
            let Some(fields) = colour.as_ref().and_then(as_point) else {
                continue;
            };
            let name = StepAt {
                area: name.clone(),
                step,
            }
            .to_string();
            let value = read_point(fields, &name, pictures, &open, &mut read)
                .map_err(|problem| format!("{name}: {problem}"))?;
            *colour = Some(value);
        }
    }
    Ok(read)
}

fn read_point(
    fields: &Map<String, Value>,
    name: &str,
    pictures: &mut Pictures,
    open: &impl Fn(&Labelled) -> Result<Picture, PictureProblem>,
    read: &mut Vec<PointPicture>,
) -> Result<Value, String> {
    let known = |field: &&String| ["picture", "at"].contains(&field.as_str());
    if let Some(unknown) = fields.keys().find(|field| !known(field)) {
        return Err(format!(
            "a point has no field {unknown}. Use picture and at"
        ));
    }
    let at = read_at(fields.get("at"))?;
    let label = match fields.get("picture").filter(|label| !label.is_null()) {
        Some(label) => Some(label.as_str().ok_or("picture must be the label of one")?),
        None => None,
    };
    let place = pictures.named(
        label,
        "it is a point, but there is no picture",
        "it does not say which picture the point is in",
    )?;
    let labelled = &mut pictures.list[place];
    if labelled.model.is_some() {
        return Err(format!(
            "\"{}\" is a view of a 3D model and has no colours. Take the point in another picture, or give a colour or a paint",
            labelled.label
        ));
    }
    let picture = open(labelled).map_err(|e| e.to_string())?;
    labelled.picture = Ok(picture.clone());
    let colour = read_colour(&picture, at)?;
    let point = Point {
        name: name.to_owned(),
        at,
        colour,
    };
    add_point(read, &labelled.label, &picture, point);
    Ok(serde_json::to_value(saved_colour(colour)).expect("a colour is valid JSON"))
}
