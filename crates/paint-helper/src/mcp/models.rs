//! The tool that looks at 3D models.

use std::borrow::Cow;

use paint_core::{
    model::{ModelInput, Side},
    projects::ProjectStore,
    render,
};
use rmcp::{
    ErrorData, handler::server::wrapper::Parameters, model::CallToolResult, tool, tool_router,
};
use schemars::{JsonSchema, Schema, SchemaGenerator};
use serde::{Deserialize, Deserializer, de::Error};
use serde_json::{Map, Value, json};

use super::{Answer, JPEG, PaintServer};
use crate::text::models as text;

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ModelViewInput {
    model: ViewedModel,
}

/// A view of a model. Without side and turn, front, left, back and right are shown.
struct ViewedModel {
    project: Option<String>,
    view: ModelInput,
}

const PROJECT: &str = "project";

impl<'de> Deserialize<'de> for ViewedModel {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut fields = Map::<String, Value>::deserialize(deserializer)?;
        let project = fields.remove(PROJECT).unwrap_or_default();
        Ok(Self {
            project: Option::deserialize(project).map_err(D::Error::custom)?,
            view: ModelInput::deserialize(Value::Object(fields)).map_err(D::Error::custom)?,
        })
    }
}

impl JsonSchema for ViewedModel {
    fn schema_name() -> Cow<'static, str> {
        "ViewedModel".into()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        let mut schema = ModelInput::json_schema(generator);
        let text = "A view of a model. Without side and turn, front, left, back and right are shown. Needs folder or project.";
        schema.insert("description".into(), text.into());
        let fields = schema.get_mut("properties").and_then(Value::as_object_mut);
        if let Some(fields) = fields {
            let project = json!({
                "type": ["string", "null"],
                "description": "Name of a project. Folder, files, hidden parts, up and front are those of its newest picture of a model, unless they are given.",
            });
            fields.insert(PROJECT.into(), project);
        }
        schema
    }
}

#[tool_router(router = model_router, vis = "pub(super)")]
impl PaintServer {
    #[tool(
        description = "Look at a 3D model of a miniature from a folder with STL files: from all sides, from one side, enlarged, with parts hidden or each part in its own colour. Saves nothing. To use a view as a picture of a project or plan, give the same values as model in a picture there. The model has no paint colours. Show the user the image.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    async fn model_view(
        &self,
        Parameters(input): Parameters<ModelViewInput>,
    ) -> Result<CallToolResult, ErrorData> {
        let projects = self.projects.clone();
        self.run(move |_| view(&projects, &input.model)).await
    }
}

fn view(projects: &ProjectStore, input: &ViewedModel) -> Result<Answer, String> {
    let of_project = match &input.project {
        None => None,
        Some(name) => {
            let project = projects.find(name).map_err(|e| e.to_string())?.project;
            let mut newest = project.pictures.iter().rev();
            let known = newest.find_map(|p| p.model.clone());
            if known.is_none() && input.view.folder.is_none() {
                return Err(format!(
                    "\"{}\" has no picture of a model. Give the full path of the folder with the STL files",
                    project.name
                ));
            }
            known
        }
    };
    let input = input.view.with_known(of_project.as_ref());
    let model = input.open()?;
    let view = input.view(&model)?;
    let is_one = input.side.is_some() || input.turn.is_some();
    let image = if is_one {
        render::model_view(&model, &view)
    } else {
        render::model_sides(&model, &view)
    };
    let colours = view.part_colours.then(|| model.part_colours());
    let parts = model.parts.iter().enumerate().map(|(index, part)| {
        json!({
            "name": part.name,
            "files": part.files,
            "hidden": view.is_hidden(part),
            "colour": colours.as_ref().map(|c| c[index].name),
        })
    });
    let unread = model.unread.iter();
    let unread = unread.map(|u| json!({ "file": u.file, "problem": u.problem.to_string() }));
    let sides = if is_one {
        json!([view.side()])
    } else {
        json!(Side::AROUND)
    };
    Ok(Answer {
        text: text::view(&model, &view, colours.as_deref(), is_one),
        data: json!({
            "parts": parts.collect::<Vec<_>>(),
            "unread": unread.collect::<Vec<_>>(),
            "for_printing": model.for_printing,
            "view": {
                "folder": view.folder,
                "files": view.files,
                "up": view.up,
                "front": view.front,
                "sides": sides,
                "turn": is_one.then_some(view.turn),
                "zoom": view.zoom,
                "centre": view.centre,
            },
        }),
        images: vec![(image.map_err(|e| e.to_string())?, JPEG)],
    })
}
