//! MCP tools. Reads requests, calls the core and formats its answers.

mod models;
mod projects;

use std::path::PathBuf;

use base64::{Engine, prelude::BASE64_STANDARD};
use paint_core::{
    advice::{self, Recipe, Report, Suggestion, Target, TargetResult, Wanted, is_measured},
    catalogue::{
        Lookup, PaintRef, ProductType, ResolvedPaint, built_in, in_use_only, look_up, search,
    },
    colour::{Colour, Lab, difference, screen_hex},
    compromise::to_buy,
    effects::Effect,
    highlights::{self, Choices},
    measure::{BoxRef, MeasureRequest, Outcome, ReferenceInput, Tile, TileInput},
    mix::{Compared, try_mix},
    mixer::KubelkaMunk,
    painting::{DETAILS_FROM, details},
    photo::{Area, Picture},
    places::Placed,
    plan::{AreaPlan, OfModel, PaintPlan, PlanRequest, PlanStep, Step, plan},
    point::{Point, PointPicture, add_point, read_at, read_colour as colour_at},
    project::{OwnIngredient, Owner, Shelf, StepAt},
    projects::{ProjectMix, ProjectStore},
    reference::Outline,
    relief::Relief,
    render,
    sheet::{
        self, Content, SheetRequest,
        found::{BoxState, FoundBox},
    },
    shelf::{Change, Details, NewPaint, PaintChange, ShelfStore, no_match},
    swatches::{MixReading, PaintId, PaintReadings, Part, Photo, Reference, Removed},
};
use rmcp::{
    ErrorData, ServerHandler,
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    model::{CallToolResult, ContentBlock, Implementation, ServerCapabilities, ServerConfig},
    tool, tool_handler, tool_router,
};
use schemars::JsonSchema;
use serde::{Deserialize, Deserializer};
use serde_json::{Value, json};

use crate::text;

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RecipeFindInput {
    /// One or more colours to reach. For a whole miniature, give all its colours at once to get one
    /// shopping list.
    targets: Vec<TargetInput>,
}

/// Give exactly one of colour, paint or point.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct TargetInput {
    /// What the colour is for, for example "cloak".
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    #[schemars(with = "Option<Colour>")]
    colour: Option<Value>,
    /// A known paint to match, owned or not.
    #[serde(default)]
    paint: Option<PaintRef>,
    /// The colour at a place in a picture, without correction for light.
    #[serde(default)]
    point: Option<PointInput>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(extend("required" = ["picture", "at"]))]
struct PointInput {
    /// Full path of a JPEG, PNG or WebP file on the user's computer.
    #[serde(default)]
    picture: Option<PathBuf>,
    /// [x, y] as fractions from 0 to 1 of the upright picture.
    #[serde(default)]
    #[schemars(with = "Vec<f64>")]
    at: Option<Value>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MixInput {
    /// 1 to 3 owned paints that can be mixed.
    ingredients: Vec<OwnIngredient>,
    /// Compare the mix with this.
    #[serde(default)]
    wanted: Option<MixWanted>,
}

/// Give colour, paint, or project with area and step.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct MixWanted {
    #[serde(default)]
    #[schemars(with = "Option<Colour>")]
    colour: Option<Value>,
    /// A known paint, owned or not.
    #[serde(default)]
    paint: Option<PaintRef>,
    /// Name of a project.
    #[serde(default)]
    project: Option<String>,
    #[serde(default)]
    area: Option<String>,
    /// Instead of area.
    #[serde(default)]
    effect: Option<Effect>,
    #[serde(default)]
    step: Option<Step>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PaintSearchInput {
    /// Any words from vendor, article code, name, range or type, for example "game color blue" or "wash black".
    query: String,
    /// Most paints to return. Default 20.
    #[serde(default)]
    limit: Option<usize>,
    /// true also finds paints of types that the user does not use.
    #[serde(default)]
    all_kinds: bool,
}

/// Without off and on, only shows which types are used.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ShelfKindsInput {
    /// Types that the user does not use, for example ["ink"].
    #[serde(default)]
    #[schemars(with = "Vec<ProductType>")]
    off: Vec<String>,
    /// Types that the user uses again.
    #[serde(default)]
    #[schemars(with = "Vec<ProductType>")]
    on: Vec<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ShelfAddInput {
    paints: Vec<AddInput>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct AddInput {
    /// For example "Vallejo" or "The Army Painter".
    #[serde(default)]
    vendor: Option<String>,
    /// Article code, for example "72.021". Prefer it to the name, which several paints can share.
    #[serde(default)]
    code: Option<String>,
    #[serde(default)]
    name: Option<String>,
    /// Only needed for a paint that is not in the catalogue.
    #[serde(default)]
    details: Option<DetailsInput>,
}

#[derive(Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct DetailsInput {
    #[serde(default)]
    name: Option<String>,
    /// The vendor's range, for example "Game Color". "" removes a corrected one.
    #[serde(default)]
    range: Option<String>,
    #[serde(default)]
    #[schemars(with = "Option<ProductType>")]
    product_type: Option<String>,
    /// The colour the vendor states.
    #[serde(default)]
    #[schemars(with = "Option<Colour>")]
    chart_colour: Option<Value>,
}

fn read_type(text: &str) -> Result<ProductType, String> {
    ProductType::parse(text).ok_or_else(|| {
        let known = ProductType::ALL.map(ProductType::name).join(", ");
        format!("unknown product type \"{text}\". Use one of: {known}")
    })
}

impl DetailsInput {
    fn read(self) -> Result<Details, String> {
        let product_type = self.product_type.as_deref().map(read_type).transpose()?;
        Ok(Details {
            name: self.name,
            range: self.range,
            product_type,
            chart_colour: read_colour(self.chart_colour)?,
        })
    }
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ShelfUpdateInput {
    paint: PaintRef,
    /// false when it is used up, true when it is bought again.
    #[serde(default)]
    owned: Option<bool>,
    /// The colour of the user's own dry swatch. null removes it.
    #[serde(default, deserialize_with = "present")]
    #[schemars(with = "Option<Colour>")]
    measured_colour: Option<Value>,
    /// true when the user cannot get it anywhere. It is then not suggested until this is false again.
    #[serde(default)]
    unavailable: Option<bool>,
    /// Corrections. Only the given fields change.
    #[serde(default)]
    details: Option<DetailsInput>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SwatchInput {
    /// Full path of a JPEG, PNG or WebP file on the user's computer.
    photo: PathBuf,
    /// One or more areas that are neutral grey, white or black, with their true colour. Ask the user
    /// what they are, never assume it. Leave them out for a printed sheet, which has its own.
    #[serde(default)]
    references: Vec<SwatchReference>,
    /// The painted areas to measure. Leave them out for a printed sheet: its boxes are found.
    #[serde(default)]
    tiles: Vec<SwatchTile>,
    /// Only for a printed sheet: paints or mixes whose boxes are skipped.
    #[serde(default)]
    leave_out: Vec<SheetBox>,
    /// Only for a printed sheet: paints or mixes whose boxes are painted, although they look empty.
    /// Ask the user.
    #[serde(default)]
    painted: Vec<SheetBox>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SwatchSaveInput {
    /// Full path of a JPEG, PNG or WebP file on the user's computer.
    photo: PathBuf,
    /// As in swatch_measure.
    #[serde(default)]
    references: Vec<SwatchReference>,
    /// The tiles the user confirmed. Without them, all painted boxes of a printed sheet.
    #[serde(default)]
    tiles: Vec<SwatchTile>,
    /// As in swatch_measure.
    #[serde(default)]
    leave_out: Vec<SheetBox>,
    /// As in swatch_measure.
    #[serde(default)]
    painted: Vec<SheetBox>,
    /// Needed if the photo was saved before: its revision from swatch_measure, swatch_list or
    /// swatch_save.
    #[serde(default)]
    revision: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SwatchRestoreInput {
    /// Exactly the value that swatch_remove returned as removed.
    #[schemars(with = "serde_json::Map<String, Value>")]
    removed: Value,
}

/// Give exactly one of paint or colour.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct SwatchReference {
    /// A known paint, for example a grey primer.
    #[serde(default)]
    paint: Option<PaintRef>,
    /// The true colour of anything else that is neutral, for example a grey card.
    #[serde(default)]
    #[schemars(with = "Option<Colour>")]
    colour: Option<Value>,
    /// What the area is. Only with colour.
    #[serde(default)]
    label: Option<String>,
    /// true when the colour is a guess. Only with colour.
    #[serde(default)]
    estimated: Option<bool>,
    /// [left, top, right, bottom] as fractions from 0 to 1 of the upright photo.
    #[schemars(with = "[f64; 4]")]
    area: Vec<f64>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct SwatchTile {
    /// Leave it out when the code cannot be read. The tile is then listed as unsure.
    #[serde(default)]
    paint: Option<PaintRef>,
    /// Instead of paint, if a mix is painted there: 2 or 3 paints with the whole drops that were
    /// really mixed, at most 6 together. They need not be owned.
    #[serde(default)]
    mix: Vec<OwnIngredient>,
    /// Where the tile is or what can be read, for example "top left, smudged".
    #[serde(default)]
    label: Option<String>,
    /// Only the painted surface: [left, top, right, bottom] as fractions from 0 to 1 of the upright
    /// photo.
    #[schemars(with = "[f64; 4]")]
    area: Vec<f64>,
}

/// A box of a printed sheet: a paint as elsewhere, or only mix.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct SheetBox {
    #[serde(default)]
    vendor: Option<String>,
    #[serde(default)]
    code: Option<String>,
    #[serde(default)]
    name: Option<String>,
    /// The paints and drops of a mix, as swatch_measure returned them.
    #[serde(default)]
    mix: Vec<OwnIngredient>,
}

impl SheetBox {
    fn read(self) -> Result<BoxRef, String> {
        let paint = PaintRef {
            vendor: self.vendor,
            code: self.code,
            name: self.name,
        };
        if self.mix.is_empty() {
            return Ok(BoxRef::Paint(paint));
        }
        if paint != PaintRef::default() {
            return Err("a box has either a paint or a mix. Give one of them".into());
        }
        Ok(BoxRef::Mix(self.mix))
    }
}

fn read_boxes(boxes: Vec<SheetBox>) -> Result<Vec<BoxRef>, String> {
    boxes.into_iter().map(SheetBox::read).collect()
}

impl SwatchInput {
    fn read(self) -> Result<MeasureRequest, String> {
        let references = self.references.into_iter().enumerate().map(|(n, r)| {
            let place = |e| format!("reference {}: {e}", n + 1);
            Ok(ReferenceInput {
                paint: r.paint,
                colour: read_colour(r.colour).map_err(place)?,
                label: r.label,
                estimated: r.estimated,
                area: read_area(&r.area).map_err(place)?,
            })
        });
        let tiles = self.tiles.into_iter().enumerate().map(|(n, t)| {
            Ok(TileInput {
                paint: t.paint,
                mix: t.mix,
                label: t.label,
                area: read_area(&t.area).map_err(|e| format!("tile {}: {e}", n + 1))?,
            })
        });
        Ok(MeasureRequest {
            photo: self.photo,
            references: references.collect::<Result<_, String>>()?,
            tiles: tiles.collect::<Result<_, String>>()?,
            leave_out: read_boxes(self.leave_out)?,
            painted: read_boxes(self.painted)?,
        })
    }
}

fn read_area(area: &[f64]) -> Result<Area, String> {
    let area = area.try_into().map_err(
        |_| "area must be four numbers: [left, top, right, bottom] as fractions from 0 to 1",
    )?;
    Ok(Area(area))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SheetInput {
    /// Owned paints, each gets a box. Without paints and mixes, those that are worth a swatch for the
    /// projects, and the mix of the projects that is worth measuring first.
    #[serde(default)]
    paints: Option<Vec<PaintRef>>,
    /// Mixes of owned paints, each gets a box: 2 or 3 paints with whole drops, at most 6 together.
    /// If paints is left out, those of their paints that nobody measured get a box too. With an empty
    /// list of paints, only the mixes do.
    #[serde(default)]
    mixes: Vec<Vec<OwnIngredient>>,
    /// An owned neutral grey paint for the places that show the light. Without it, the one that the
    /// user used before.
    #[serde(default)]
    primer: Option<PaintRef>,
    /// The text at the top: how to paint the sheet, in the language of the user. English without it.
    #[serde(default)]
    note: Option<String>,
}

/// Give paint, photo or neither, but not both.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SwatchListInput {
    #[serde(default)]
    paint: Option<PaintRef>,
    /// Id of a saved photo, its first characters, or the file name.
    #[serde(default)]
    photo: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SwatchRemoveInput {
    /// Id of a saved photo, its first characters, or the file name.
    photo: String,
    /// Remove only the readings of this paint. Without it and mix, everything from the photo goes.
    #[serde(default)]
    paint: Option<PaintRef>,
    /// Remove only this mix.
    #[serde(default)]
    mix: Vec<OwnIngredient>,
}

/// Keeps `null` apart from a missing field.
fn present<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<Value>, D::Error> {
    Value::deserialize(deserializer).map(Some)
}

fn read_colour(value: Option<Value>) -> Result<Option<Colour>, String> {
    value
        .map(|v| Colour::parse(&v))
        .transpose()
        .map_err(|e| e.to_string())
}

/// Text, structured data and images of a successful answer.
struct Answer {
    text: String,
    data: Value,
    /// Each with its media type.
    images: Vec<Image>,
}

const PNG: &str = "image/png";
const JPEG: &str = "image/jpeg";

impl Answer {
    fn new(text: String, data: Value) -> Self {
        Self {
            text,
            data,
            images: Vec::new(),
        }
    }
}

#[derive(Clone)]
pub struct PaintServer {
    store: ShelfStore,
    projects: ProjectStore,
}

impl PaintServer {
    pub fn new(data_dir: PathBuf) -> Self {
        Self {
            projects: ProjectStore::new(&data_dir),
            store: ShelfStore::new(data_dir, built_in()),
        }
    }

    fn all_tools() -> ToolRouter<Self> {
        Self::tool_router() + Self::project_router() + Self::model_router()
    }

    /// Runs blocking work and turns its error into a tool result the agent can act on.
    async fn run(
        &self,
        work: impl FnOnce(&ShelfStore) -> Result<Answer, String> + Send + 'static,
    ) -> Result<CallToolResult, ErrorData> {
        let store = self.store.clone();
        let answer = tokio::task::spawn_blocking(move || work(&store))
            .await
            .map_err(|e| ErrorData::internal_error(e.to_string(), None))?;
        Ok(match answer {
            Ok(answer) => {
                let mut content = vec![ContentBlock::text(answer.text)];
                content.extend(answer.images.iter().map(|(image, kind)| {
                    ContentBlock::image(BASE64_STANDARD.encode(image), *kind)
                }));
                let mut result = CallToolResult::success(content);
                result.structured_content = Some(answer.data);
                result
            }
            Err(message) => CallToolResult::error(vec![ContentBlock::text(message)]),
        })
    }
}

#[tool_router]
impl PaintServer {
    #[tool(
        description = "Find how to mix target colours using only paints the user owns, and whether buying a paint makes more sense. Returns recipes in whole drops, the advice and comparison images. If nothing owned is close, the recipes are compromises with the names of what they are best in, and closer has paints to buy that come nearer.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    async fn recipe_find(
        &self,
        Parameters(input): Parameters<RecipeFindInput>,
    ) -> Result<CallToolResult, ErrorData> {
        self.run(move |store| recipe_find(store, input)).await
    }

    #[tool(
        description = "See what colour a mix of owned paints gives, how it compares with a wanted colour, and what one more drop of each paint does. For trying the user's own mixes. Saves nothing; project_update saves a recipe. To find a mix, use recipe_find.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    async fn mix_try(
        &self,
        Parameters(input): Parameters<MixInput>,
    ) -> Result<CallToolResult, ErrorData> {
        let projects = self.projects.clone();
        self.run(move |store| mix_try(store, &projects, input))
            .await
    }

    #[tool(
        description = "Measure areas in one or more pictures of a miniature and plan the steps of each, from dark to light: shadow, base and highlights by layers, dry brush or on the edges. Gives recipes from the user's paints, a shopping list and a contrast check. Saves nothing. You find and outline the areas, the tool measures their colours. To correct a plan, send the complete corrected request. Show the user all images: the outlined areas of each picture and the planned colours.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    async fn reference_plan(
        &self,
        Parameters(input): Parameters<PlanRequest>,
    ) -> Result<CallToolResult, ErrorData> {
        self.run(move |store| reference_plan(store, &input)).await
    }

    #[tool(
        description = "Find paints in the catalogue and on the shelf by vendor, name, article code, range or type. Leaves out types that the user does not use and says how many.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    async fn paint_search(
        &self,
        Parameters(input): Parameters<PaintSearchInput>,
    ) -> Result<CallToolResult, ErrorData> {
        self.run(move |store| {
            let paints = store.paints().map_err(|e| e.to_string())?;
            let found = search(&paints, &input.query);
            let (found, left_out) = match input.all_kinds {
                true => (found, 0),
                false => in_use_only(found),
            };
            let shown = &found[..found.len().min(input.limit.unwrap_or(20))];
            Ok(Answer::new(
                text::search(&input.query, shown, found.len(), left_out),
                json!({ "paints": shown, "total": found.len(), "left_out": left_out }),
            ))
        })
        .await
    }

    #[tool(
        description = "Put one or more paints on the user's shelf. A catalogue paint needs only vendor and code or name.",
        annotations(
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn shelf_add(
        &self,
        Parameters(input): Parameters<ShelfAddInput>,
    ) -> Result<CallToolResult, ErrorData> {
        self.run(move |store| shelf_add(store, input)).await
    }

    #[tool(
        description = "Change a paint's details, measured colour, whether the user owns it, or whether it cannot be got in any shop.",
        annotations(
            destructive_hint = true,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn shelf_update(
        &self,
        Parameters(input): Parameters<ShelfUpdateInput>,
    ) -> Result<CallToolResult, ErrorData> {
        self.run(move |store| {
            let measured_colour = match input.measured_colour {
                None => None,
                Some(Value::Null) => Some(None),
                value => Some(read_colour(value)?),
            };
            let change = PaintChange {
                owned: input.owned,
                measured_colour,
                unavailable: input.unavailable,
                details: input.details.unwrap_or_default().read()?,
            };
            let updated = store
                .update(&input.paint, change)
                .map_err(|e| e.to_string())?;
            Ok(Answer::new(text::updated(&updated), json!(updated)))
        })
        .await
    }

    #[tool(
        description = "List the paints the user owns and whether each can be mixed.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    async fn shelf_list(&self) -> Result<CallToolResult, ErrorData> {
        self.run(move |store| {
            let paints = store.paints().map_err(|e| e.to_string())?;
            let owned: Vec<_> = paints.iter().filter(|p| p.owned).collect();
            let mixable = owned
                .iter()
                .filter(|p| p.mixable && p.colour().is_some())
                .count();
            let unavailable: Vec<_> = paints
                .iter()
                .filter(|p| p.unavailable && !p.owned)
                .collect();
            let off = store.read().map_err(|e| e.to_string())?.kinds_off;
            Ok(Answer::new(
                text::shelf(&owned, mixable, &unavailable, &off),
                json!({
                    "paints": owned,
                    "mixable_count": mixable,
                    "unavailable": unavailable,
                    "kinds_off": off,
                }),
            ))
        })
        .await
    }

    #[tool(
        description = "Show or change which types of paint the user uses, such as speedpaint, ink or airbrush. Paints of other types are left out of search, recipes and advice to buy.",
        annotations(
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn shelf_kinds(
        &self,
        Parameters(input): Parameters<ShelfKindsInput>,
    ) -> Result<CallToolResult, ErrorData> {
        self.run(move |store| shelf_kinds(store, &input)).await
    }

    #[tool(
        description = "Make an A4 sheet to print, with a box for each paint to swatch, its name and code, a box for each mix with its drops, and places for a grey primer. Without paints and mixes, it has those that are worth a swatch for the projects. Show the image and say where the file is.",
        annotations(
            destructive_hint = false,
            idempotent_hint = false,
            open_world_hint = false
        )
    )]
    async fn swatch_sheet(
        &self,
        Parameters(input): Parameters<SheetInput>,
    ) -> Result<CallToolResult, ErrorData> {
        let projects = self.projects.clone();
        self.run(move |store| swatch_sheet(store, &projects, input))
            .await
    }

    #[tool(
        description = "Measure paint tiles, or mixes, in a photo of painted swatches. For a printed sheet of swatch_sheet, give only the photo: its boxes, paints and mixes are found. Saves nothing. Returns the colour of each tile, warnings, the photo with every tile outlined, the same part in corrected colours, and the measured colours next to those of the chart, or for a mix to the expected one. Show the images and ask the user before saving.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    async fn swatch_measure(
        &self,
        Parameters(input): Parameters<SwatchInput>,
    ) -> Result<CallToolResult, ErrorData> {
        self.run(move |store| swatch_measure(store, input)).await
    }

    #[tool(
        description = "Save confirmed readings from a photo, so that recipes use them. Takes the same input as swatch_measure, with only the tiles the user confirmed. Replaces everything saved from this photo before, so always send all of its tiles, and its revision. Recipes come closer to real mixes with each saved mix. For a printed sheet without changes, give only the photo.",
        annotations(
            destructive_hint = true,
            idempotent_hint = false,
            open_world_hint = false
        )
    )]
    async fn swatch_save(
        &self,
        Parameters(input): Parameters<SwatchSaveInput>,
    ) -> Result<CallToolResult, ErrorData> {
        self.run(move |store| {
            let revision = input.revision;
            let request = SwatchInput {
                photo: input.photo,
                references: input.references,
                tiles: input.tiles,
                leave_out: input.leave_out,
                painted: input.painted,
            };
            let saved = store
                .save_photo(&request.read()?, revision.as_deref())
                .map_err(|e| e.to_string())?;
            let readings = store.readings().map_err(|e| e.to_string())?;
            let before = saved.before.as_ref().map(|former| {
                let mut input = photo_input(&former.photo());
                input["revision"] = json!(saved.revision);
                input
            });
            Ok(Answer::new(
                text::photo_saved(&saved, &readings),
                json!({
                    "revision": saved.revision,
                    "saved": saved.saved,
                    "mixes": saved.mixes.iter().map(tile_data).collect::<Vec<_>>(),
                    "learned": learned_data(&saved.learned),
                    "before": before,
                    "removed": saved.removed,
                    "not_saved": saved.not_saved.iter().map(tile_data).collect::<Vec<_>>(),
                }),
            ))
        })
        .await
    }

    #[tool(
        description = "List saved swatch readings and measured mixes by paint or photo, with how far readings are apart. With a paint, also says how strong it is in mixes. With a photo, also returns the saved input, to correct it and send it to swatch_save with its revision. Also returns the references of the last photo.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    async fn swatch_list(
        &self,
        Parameters(input): Parameters<SwatchListInput>,
    ) -> Result<CallToolResult, ErrorData> {
        let projects = self.projects.clone();
        self.run(move |store| swatch_list(store, &projects, input))
            .await
    }

    #[tool(
        description = "Remove a saved photo with all its readings and mixes, or only its readings of one paint, or only one mix. Returns what was removed, so that swatch_restore can put it back.",
        annotations(
            destructive_hint = true,
            idempotent_hint = false,
            open_world_hint = false
        )
    )]
    async fn swatch_remove(
        &self,
        Parameters(input): Parameters<SwatchRemoveInput>,
    ) -> Result<CallToolResult, ErrorData> {
        self.run(move |store| {
            let result = match (&input.paint, &input.mix[..]) {
                (Some(_), [_, ..]) => return Err("give paint or mix, not both".into()),
                (paint, []) => store.remove_readings(&input.photo, paint.as_ref()),
                (None, mix) => store.remove_mix(&input.photo, mix),
            };
            let result = result.map_err(|e| e.to_string())?;
            Ok(Answer::new(
                text::removed(&result),
                json!({
                    "changed": result.changed,
                    "learned": learned_data(&result.learned),
                    "removed": result.removed,
                }),
            ))
        })
        .await
    }

    #[tool(
        description = "Put back readings that swatch_remove removed. A paint or mix that has another reading in that photo by now is left as it is.",
        annotations(
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn swatch_restore(
        &self,
        Parameters(input): Parameters<SwatchRestoreInput>,
    ) -> Result<CallToolResult, ErrorData> {
        self.run(move |store| {
            let removed: Removed = serde_json::from_value(input.removed).map_err(|e| {
                format!("removed: {e}. Send exactly what swatch_remove returned as removed")
            })?;
            let result = store
                .restore_readings(&removed)
                .map_err(|e| e.to_string())?;
            Ok(Answer::new(
                text::restored(&result),
                json!({
                    "changed": result.changed,
                    "learned": learned_data(&result.learned),
                    "not_restored": result.not_restored,
                    "mixes_not_restored": (result.mixes_not_restored.iter())
                        .map(|m| parts_data(&m.paints))
                        .collect::<Vec<_>>(),
                }),
            ))
        })
        .await
    }
}

#[tool_handler(router = Self::all_tools())]
impl ServerHandler for PaintServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("paint-helper", env!("CARGO_PKG_VERSION")))
            .with_instructions(
                "Keeps the user's miniature paints, finds mixing recipes from them, plans paints for a \
                 miniature from reference pictures, shows 3D models of miniatures from STL files, saves plans as projects with their progress, and measures \
                 paint colours in photos of swatches. The shelf is the only reliable list of what the user owns, \
                 and the projects are the only reliable record of a saved plan, so do not rely on memory for \
                 them. Show the user the returned images. Paints of different makers or series are never mixed, so \
                 do not suggest it, and do not suggest paints of a type that the user does not use. If the user cannot \
                 get a paint, mark it with shelf_update and call paint_replacements. If nothing owned is close to a colour, \
                 say so first and let the user choose by eye from the image; a paint in closer is no match. Do not ask for \
                 swatches. If the user asks which paints are worth one, name only those in worth_a_swatch of swatch_list. \
                 Make a sheet with swatch_sheet only when the user asks for one. If a photo shows such a printed sheet, call \
                 swatch_measure with only the photo, ask about each paint in is_painted, and save after the user confirmed. \
                 If the user says that a mix came out differently, offer to measure it with swatch_measure, but do not ask for \
                 mixes on your own. Take the drops that were really mixed, not those of the recipe, and repeat them before \
                 saving, because exchanged drops cannot be noticed. \
                 If a colour is estimated, say so when you name it, and offer a swatch only if the user asks how good the \
                 estimate is. Metal, wet, glowing and rough looks in images only show the kind of paint, so do not read a \
                 colour from them.",
            )
    }
}

fn shelf_kinds(store: &ShelfStore, input: &ShelfKindsInput) -> Result<Answer, String> {
    let read = |types: &[String]| -> Result<Vec<ProductType>, String> {
        types.iter().map(|t| read_type(t)).collect()
    };
    let (off, on) = (read(&input.off)?, read(&input.on)?);
    if !off.is_empty() || !on.is_empty() {
        store.set_kinds(&off, &on).map_err(|e| e.to_string())?;
    }
    let off = store.read().map_err(|e| e.to_string())?.kinds_off;
    let paints = store.paints().map_err(|e| e.to_string())?;
    let owned = |kind| {
        let of_kind = paints.iter().filter(|p| p.owned && p.product_type == kind);
        of_kind.count()
    };
    let kinds = ProductType::ALL.map(|kind| (kind, !off.contains(&kind), owned(kind)));
    Ok(Answer::new(
        text::kinds(&kinds),
        json!({ "kinds": kinds.map(|(kind, used, owned)| {
            json!({ "type": kind, "used": used, "owned": owned })
        }) }),
    ))
}

fn shelf_add(store: &ShelfStore, input: ShelfAddInput) -> Result<Answer, String> {
    if input.paints.is_empty() {
        return Err("no paints given. Example: {\"paints\": [{\"vendor\": \"Vallejo\", \"code\": \"72.021\"}]}".into());
    }
    let labels: Vec<_> = input
        .paints
        .iter()
        .map(|p| PaintRef {
            vendor: p.vendor.clone(),
            code: p.code.clone(),
            name: p.name.clone(),
        })
        .collect();
    let read: Vec<_> = input
        .paints
        .into_iter()
        .zip(&labels)
        .map(|(p, paint)| {
            let details = p.details.unwrap_or_default().read()?;
            Ok(NewPaint {
                paint: paint.clone(),
                details,
            })
        })
        .collect();
    let valid = read
        .iter()
        .filter_map(|r: &Result<_, String>| r.as_ref().ok())
        .cloned();
    let mut outcomes = store
        .add(valid.collect())
        .map_err(|e| e.to_string())?
        .into_iter();

    let mut lines = Vec::new();
    let mut data = Vec::new();
    for (request, label) in read.iter().zip(&labels) {
        match request {
            Ok(_) => {
                let outcome = outcomes.next().expect("one outcome for each valid paint");
                lines.push(text::added(label, &outcome));
                data.push(json!(outcome));
            }
            Err(message) => {
                lines.push(format!("Not added: {label}. {message}"));
                data.push(json!({ "outcome": "invalid", "message": message }));
            }
        }
    }
    Ok(Answer::new(lines.join("\n"), json!({ "paints": data })))
}

fn swatch_sheet(
    store: &ShelfStore,
    projects: &ProjectStore,
    input: SheetInput,
) -> Result<Answer, String> {
    let request = SheetRequest {
        paints: input
            .paints
            .filter(|paints| !(paints.is_empty() && input.mixes.is_empty())),
        mixes: input.mixes,
        primer: input.primer,
        note: input.note,
    };
    let made = store.sheet(&request, projects).map_err(|e| e.to_string())?;
    let file = store.save_sheet(&made).map_err(|e| e.to_string())?;
    let images = (0..made.pages()).map(|page| {
        let page = made.page(page).map_err(|e| e.to_string())?;
        let shown = sheet::preview(&page, sheet::PREVIEW);
        Ok((sheet::to_png(&shown).map_err(|e| e.to_string())?, PNG))
    });
    Ok(Answer {
        text: text::sheet(&made, &file),
        data: json!({
            "file": file,
            "pages": made.pages(),
            "paints": made.paints,
            "mixes": made.mixes.iter().map(|m| ingredients(m)).collect::<Vec<_>>(),
            "added": made.added,
            "not_measured": made.not_measured(),
            "primer": made.primer,
        }),
        images: images.collect::<Result<_, String>>()?,
    })
}

fn swatch_measure(store: &ShelfStore, input: SwatchInput) -> Result<Answer, String> {
    let measurement = store.measure(&input.read()?).map_err(|e| e.to_string())?;
    let mut images = vec![
        (
            render::check_picture(&measurement).map_err(|e| e.to_string())?,
            JPEG,
        ),
        (
            render::corrected_picture(&measurement).map_err(|e| e.to_string())?,
            JPEG,
        ),
    ];
    if let Some(sheet) = render::colour_sheet_svg(&measurement) {
        images.push((render::to_png(&sheet).map_err(|e| e.to_string())?, PNG));
    }
    let mut photo = json!({
        "id": measurement.picture.id,
        "file": measurement.picture.file,
        "saved_before": measurement.revision.is_some(),
    });
    if let Some(revision) = &measurement.revision {
        photo["revision"] = json!(revision);
    }
    let mut data = json!({
        "photo": photo,
        "tiles": measurement.tiles.iter().map(tile_data).collect::<Vec<_>>(),
        "warnings": measurement.warnings.iter().map(ToString::to_string).collect::<Vec<_>>(),
    });
    if let Some(sheet) = &measurement.sheet {
        let content = |own: &FoundBox| match &own.content {
            Content::Paint(paint) => json!(paint),
            Content::Mix(parts) => json!({ "mix": parts_data(parts) }),
        };
        let boxes = |state| sheet.with(state).map(content).collect::<Vec<_>>();
        data["sheet"] = json!({
            "primer": sheet.primer,
            "empty": boxes(BoxState::Empty),
            "is_painted": boxes(BoxState::Unsure),
        });
        let used = measurement.references.iter().map(|r| &r.reference);
        let tiles = measurement.with(Outcome::Measured);
        let tiles = tiles.filter_map(|t| {
            if let Some(mix) = &t.mix {
                let parts: Vec<_> = mix.ingredients.iter().map(Part::of).collect();
                return Some(json!({ "mix": parts_data(&parts), "area": t.area }));
            }
            let paint = PaintId::of(t.paint.as_ref()?);
            Some(json!({ "paint": paint, "area": t.area }))
        });
        data["input"] = swatch_input(used, tiles);
    }
    Ok(Answer {
        text: text::measured(&measurement),
        data,
        images,
    })
}

fn tile_data(tile: &Tile) -> Value {
    let mut data = json!({ "outcome": tile.outcome, "warnings": tile.warnings });
    if let Some(paint) = &tile.paint {
        data["paint"] = json!(paint);
    }
    if let Some(mix) = &tile.mix {
        data["mix"] = ingredients(&mix.ingredients);
        if let (Some(expected), Some(delta_e)) = (mix.expected, mix.delta_e) {
            data["expected"] = json!(screen_hex(expected));
            data["delta_e"] = json!(round(delta_e));
            data["difference"] = json!(tile.difference().as_ref().map(ToString::to_string));
            data["fit"] = json!(mix.fit);
            data["not_measured"] = json!(mix.not_measured);
        }
    }
    if let Some(label) = &tile.label {
        data["label"] = json!(label);
    }
    if let Some(colour) = tile.colour {
        data["colour"] = json!(screen_hex(colour));
    }
    if let Some(delta_e) = tile.catalogue_delta_e {
        data["catalogue_delta_e"] = json!(round(delta_e));
    }
    if tile.outcome == Outcome::Unsure {
        data["matches"] = json!(tile.matches);
    }
    if let Some(message) = &tile.message {
        data["message"] = json!(message.to_string());
    }
    data
}

fn swatch_list(
    store: &ShelfStore,
    projects: &ProjectStore,
    input: SwatchListInput,
) -> Result<Answer, String> {
    let swatches = store.swatches().map_err(|e| e.to_string())?;
    let mut readings = store.readings().map_err(|e| e.to_string())?;
    let mut mixes = store.mixes().map_err(|e| e.to_string())?;
    let mut photos: Vec<&Photo> = swatches.photos.iter().collect();
    let mut asked_paint = None;
    let mut saved = None;
    match (&input.paint, &input.photo) {
        (Some(_), Some(_)) => return Err("give paint or photo, not both".into()),
        (Some(wanted), None) => {
            let paints = store.paints().map_err(|e| e.to_string())?;
            let paint = match look_up(&paints, wanted) {
                Lookup::One(paint) => paint.clone(),
                other => return Err(no_match(wanted, &other).to_string()),
            };
            readings.retain(|r| r.paint.is_same(&paint.vendor, &paint.code));
            let id = PaintId::of(&paint);
            mixes.retain(|m| m.has(&id));
            let own = |photo: &Photo| {
                let mut all = readings.iter().flat_map(|r| &r.readings);
                all.any(|r| r.photo == photo.id) || mixes.iter().any(|m| m.photo == photo.id)
            };
            photos.retain(|p| own(p));
            asked_paint = Some(paint);
        }
        (None, Some(wanted)) => {
            let photo = swatches.find_photo(wanted)?;
            photos = vec![photo];
            for paint in &mut readings {
                paint.readings.retain(|r| r.photo == photo.id);
            }
            readings.retain(|r| !r.readings.is_empty());
            mixes.retain(|m| m.photo == photo.id);
            saved = Some((photo_input(photo), photo.revision()));
        }
        (None, None) => {}
    }
    let photo_data: Vec<_> = photos
        .iter()
        .map(|p| {
            json!({
                "id": p.id,
                "file": p.file,
                "added": p.added,
                "readings": p.readings.len(),
                "mixes": p.mixes.len(),
            })
        })
        .collect();
    let mut last_references: Vec<Value> = swatches
        .photos
        .last()
        .map(|p| {
            p.references
                .iter()
                .map(|r| reference_data(r, false))
                .collect()
        })
        .unwrap_or_default();
    last_references.dedup();
    let mut data = json!({
        "paints": readings.iter().map(readings_data).collect::<Vec<_>>(),
        "mixes": mixes.iter().map(mix_reading_data).collect::<Vec<_>>(),
        "photos": photo_data,
        "last_references": last_references,
    });
    if let Some(learned) = asked_paint.as_ref().and_then(|p| p.learned.as_ref())
        && let Some(word) = learned.in_words()
    {
        data["strength"] = json!({ "drops": round(learned.strength), "is": word });
    }
    if let Some((input, revision)) = saved {
        data["input"] = input;
        data["revision"] = json!(revision);
    }
    let in_detail = input.paint.is_some() || input.photo.is_some();
    let mut text = text::readings(&readings, &mixes, &photos, asked_paint.as_ref(), in_detail);
    if !in_detail {
        let paints = store.paints().map_err(|e| e.to_string())?;
        let worth = projects
            .worth_a_swatch(&paints)
            .map_err(|e| e.to_string())?;
        if !worth.is_empty() {
            text += &format!("\n\n{}", text::worth_a_swatch(&worth));
        }
        let worth = worth.iter().map(|w| {
            let projects = w.projects();
            json!({ "paint": w.paint, "steps": w.needed_for.len(), "projects": projects })
        });
        data["worth_a_swatch"] = worth.collect();
        let project_mixes = projects.mixes(&paints).map_err(|e| e.to_string())?;
        let proposed = ProjectMix::proposed(&project_mixes);
        if !project_mixes.is_empty() {
            text += &format!("\n\n{}", text::project_mixes(&project_mixes, proposed));
        }
        let all = project_mixes.iter().enumerate().map(|(at, mix)| {
            json!({
                "mix": ingredients(&mix.ingredients),
                "colour": screen_hex(mix.predicted),
                "steps": mix.needed_for.len(),
                "projects": mix.projects(),
                "measured": mix.measured,
                "proposed": proposed == Some(at),
            })
        });
        data["project_mixes"] = all.collect();
    }
    Ok(Answer::new(text, data))
}

fn learned_data(learned: &[Change]) -> Vec<PaintId> {
    learned.iter().map(|c| PaintId::of(&c.after)).collect()
}

fn mix_reading_data(mix: &MixReading) -> Value {
    let mut data = json!({
        "mix": ingredients(&mix.ingredients),
        "photo": mix.photo,
        "file": mix.file,
        "added": mix.added,
        "rough": mix.rough,
        "used": mix.used,
    });
    if let Some(colour) = mix.colour {
        data["colour"] = json!(screen_hex(colour));
    }
    if let Some(message) = &mix.message {
        data["message"] = json!(message.to_string());
    }
    if let (Some(expected), Some(delta_e)) = (mix.expected, mix.delta_e()) {
        data["expected"] = json!(screen_hex(expected));
        data["delta_e"] = json!(round(delta_e));
        data["difference"] = json!(mix.difference().as_ref().map(ToString::to_string));
        data["fit"] = json!(mix.fit);
    }
    data
}

fn readings_data(paint: &PaintReadings) -> Value {
    let readings: Vec<_> = paint
        .readings
        .iter()
        .map(|r| {
            let mut data =
                json!({ "photo": r.photo, "file": r.file, "added": r.added, "odd": r.odd, "rough": r.rough, "used": r.used });
            match (r.colour, &r.message) {
                (Some(colour), _) => data["colour"] = json!(screen_hex(colour)),
                (None, message) => {
                    data["message"] = json!(message.as_ref().map(ToString::to_string));
                }
            }
            data
        })
        .collect();
    json!({ "paint": paint.paint, "spread": paint.spread.map(round), "readings": readings })
}

fn photo_input(photo: &Photo) -> Value {
    let tiles = photo.readings.iter().map(|r| {
        let paint = PaintId {
            vendor: r.vendor.clone(),
            code: r.code.clone(),
        };
        json!({ "paint": paint, "area": r.area })
    });
    let mixes = photo.mixes.iter();
    let mixes = mixes.map(|m| json!({ "mix": parts_data(&m.paints), "area": m.area }));
    swatch_input(photo.references.iter(), tiles.chain(mixes))
}

/// A mix in the form the tools take.
fn parts_data(parts: &[Part]) -> Value {
    let part = |p: &Part| {
        let paint = json!({ "vendor": p.vendor, "code": p.code });
        json!({ "paint": paint, "drops": p.drops })
    };
    parts.iter().map(part).collect()
}

/// References and tiles in the form `swatch_save` takes.
fn swatch_input<'a>(
    references: impl Iterator<Item = &'a Reference>,
    tiles: impl Iterator<Item = Value>,
) -> Value {
    let references: Vec<_> = references.map(|r| reference_data(r, true)).collect();
    json!({ "references": references, "tiles": tiles.collect::<Vec<_>>() })
}

fn reference_data(reference: &Reference, with_area: bool) -> Value {
    let mut data = json!(reference);
    let fields = data.as_object_mut().expect("a reference is an object");
    fields.remove("raw");
    if !with_area {
        fields.remove("area");
    }
    data
}

fn recipe_find(store: &ShelfStore, input: RecipeFindInput) -> Result<Answer, String> {
    if input.targets.is_empty() {
        return Err("no targets given. Example: {\"targets\": [{\"colour\": \"#2F6F73\"}]}".into());
    }
    let several = input.targets.len() > 1;
    let paints = store.paints().map_err(|e| e.to_string())?;
    let mut targets = Vec::new();
    let mut errors = Vec::new();
    let mut points = Vec::new();
    for (index, target) in input.targets.into_iter().enumerate() {
        let name = target.name.clone().filter(|n| !n.trim().is_empty());
        match read_target(target, name.as_deref(), &paints, &mut points) {
            Ok((wanted, label)) => targets.push(Target::new(name.unwrap_or(label), wanted)),
            Err(message) => {
                errors.push((
                    name.unwrap_or_else(|| format!("target {}", index + 1)),
                    message,
                ));
            }
        }
    }
    if targets.is_empty() {
        let messages: Vec<_> = errors
            .iter()
            .map(|(name, e)| format!("{name}: {e}"))
            .collect();
        return Err(messages.join("\n"));
    }

    let report = advice::answer(&KubelkaMunk, &paints, targets);
    let notes = text::notes(&report);
    let mut images = Vec::new();
    if several && let Some(svg) = render::overview_svg(&report.results) {
        images.push(svg);
    }
    images.extend(report.results.iter().filter_map(render::comparison_svg));
    let images: Result<Vec<_>, _> = images
        .iter()
        .map(|svg| render::to_png(svg).map(|png| (png, PNG)))
        .collect();
    let mut images = images.map_err(|e| e.to_string())?;
    images.extend(point_pictures(&points)?);
    let mut data = report_data(&report, &errors, &notes, several);
    add_points(&mut data, &points);
    Ok(Answer {
        text: text::with_points(text::report(&report, &errors, &notes, several), &points),
        data,
        images,
    })
}

/// The wanted colour, and a label for a target without a name. A place in a picture is added to
/// `points`.
fn read_target(
    target: TargetInput,
    name: Option<&str>,
    paints: &[ResolvedPaint],
    points: &mut Vec<PointPicture>,
) -> Result<(Wanted, String), String> {
    match (target.colour, target.paint, target.point) {
        (None, None, Some(PointInput { picture, at })) => {
            let at = read_at(at.as_ref())?;
            let file = picture.ok_or("the point has no picture. Give the full path of its file")?;
            let picture = Picture::open(&file).map_err(|e| e.to_string())?;
            let colour = colour_at(&picture, at)?;
            let label = screen_hex(colour);
            let point = Point {
                name: name.unwrap_or(&label).to_owned(),
                at,
                colour,
            };
            add_point(points, &picture.file, &picture, point);
            Ok((Wanted::Colour(colour), label))
        }
        (Some(value), None, None) => {
            let lab = Colour::parse(&value).map_err(|e| e.to_string())?.lab();
            Ok((Wanted::Colour(lab), screen_hex(lab)))
        }
        (None, Some(wanted), None) => {
            let paint = advice::find_paint(paints, &wanted)?;
            Ok((Wanted::Paint(Box::new(paint.clone())), paint.label()))
        }
        _ => Err(
            "give exactly one of colour, paint or point, for example {\"colour\": \"#2F6F73\"}"
                .into(),
        ),
    }
}

fn mix_try(store: &ShelfStore, projects: &ProjectStore, input: MixInput) -> Result<Answer, String> {
    let paints = store.paints().map_err(|e| e.to_string())?;
    let wanted = input.wanted.map(|w| read_wanted(w, &paints, projects));
    let (wanted, name) = wanted.transpose()?.unzip();
    let mix = try_mix(
        &KubelkaMunk,
        &Shelf::new(&paints),
        &input.ingredients,
        wanted,
    )
    .map_err(|e| format!("this mix cannot be tried: {e}"))?;
    let result = |predicted, compared: &Option<Compared>| {
        let mut data = json!({ "predicted_hex": screen_hex(predicted) });
        if let Some(compared) = compared {
            data["delta_e"] = json!(round(compared.delta_e));
            data["difference"] = json!(compared.difference.as_ref().map(ToString::to_string));
            data["verdict"] = json!(compared.verdict);
        }
        data
    };
    let more = mix.one_more.iter().map(|more| {
        let mut data = result(more.predicted, &more.compared);
        data["paint"] = json!(more.paint.label());
        data
    });
    let mut data = result(mix.predicted, &mix.compared);
    data["ingredients"] = ingredients(&mix.ingredients);
    if is_measured(&mix.ingredients) {
        data["measured"] = json!(true);
    }
    data["one_more_drop"] = more.collect();
    data["fewer_drops"] = json!(mix.with_fewer_drops().as_deref().map(ingredients));
    if let (Some(name), Some(colour)) = (&name, mix.wanted) {
        data["wanted"] = json!({ "name": name, "hex": screen_hex(colour) });
    }
    let svg = render::mix_svg(&mix, name.as_deref());
    Ok(Answer {
        text: text::mix(&mix, name.as_deref()),
        data,
        images: vec![(render::to_png(&svg).map_err(|e| e.to_string())?, PNG)],
    })
}

/// The colour to compare a mix with, and what to call it.
fn read_wanted(
    wanted: MixWanted,
    paints: &[ResolvedPaint],
    projects: &ProjectStore,
) -> Result<(Lab, String), String> {
    let of = Owner::read(wanted.area.clone(), wanted.effect).ok();
    let has_owner = wanted.area.is_some() || wanted.effect.is_some();
    let place = (wanted.project, has_owner.then_some(of), wanted.step);
    match (wanted.colour, wanted.paint, place) {
        (Some(value), None, (None, None, None)) => {
            let lab = Colour::parse(&value).map_err(|e| e.to_string())?.lab();
            Ok((lab, screen_hex(lab)))
        }
        (None, Some(wanted), (None, None, None)) => {
            let paint = advice::find_paint(paints, &wanted)?;
            let lab = paint.lab().filter(|_| paint.mixable).ok_or_else(|| {
                let kind = paint.product_type.name();
                format!("{} is {kind}, and a mix cannot look like it", paint.label())
            })?;
            Ok((lab, paint.label()))
        }
        (None, None, (Some(project), Some(Some(of)), Some(step))) => {
            let stored = projects.find(&project).map_err(|e| e.to_string())?;
            let of = match of {
                Owner::Area(name) => Owner::Area(name.trim().to_owned()),
                effect @ Owner::Effect(_) => effect,
            };
            let at = StepAt { of, step };
            Ok((stored.project.wanted_at(&at)?, at.to_string()))
        }
        _ => Err(
            "wanted needs exactly one of colour, paint, or project with area or effect, and step"
                .into(),
        ),
    }
}

fn report_data(
    report: &Report,
    errors: &[(String, String)],
    notes: &[String],
    several: bool,
) -> Value {
    let errors: Vec<_> = errors
        .iter()
        .map(|(name, message)| json!({ "name": name, "message": message }))
        .collect();
    let mut data = json!({
        "results": report.results.iter().map(result_data).collect::<Vec<_>>(),
        "errors": errors,
        "notes": notes,
    });
    if several {
        data["shopping_list"] = shopping_data(&report.shopping_list);
    }
    data
}

fn shopping_data(list: &advice::ShoppingList) -> Value {
    let listed = |paints: &[advice::ListedPaint]| -> Vec<Value> {
        paints
            .iter()
            .map(|l| json!({ "paint": l.paint, "for": l.targets }))
            .collect()
    };
    json!({ "needed": listed(&list.needed), "optional": listed(&list.optional) })
}

fn reference_plan(store: &ShelfStore, input: &PlanRequest) -> Result<Answer, String> {
    let shown = shown_areas(input)?;
    let paints = store.paints().map_err(|e| e.to_string())?;
    let plan = plan(&KubelkaMunk, &paints, input)?;
    let mut images = area_pictures(&plan)?;
    images.push(plan_picture(&plan)?);
    images.extend(far_picture(&plan)?);
    images.extend(point_pictures(&plan.points)?);
    let mut highlights = Vec::new();
    for name in shown {
        let (image, text) = planned_choices(&plan, name)?;
        images.push(image);
        highlights.push(text);
    }
    let mut data = json!({
        "areas": plan.areas.iter().map(planned_data).collect::<Vec<_>>(),
        "not_planned": plan.not_planned,
        "same_pictures": plan.same_pictures,
        "shopping_list": shopping_data(&plan.shopping_list),
        "take_from_shelf": plan.take_from_shelf,
        "alike": plan.alike,
    });
    add_points(&mut data, &plan.points);
    add_placed(&mut data, &plan.from_places);
    Ok(Answer {
        text: text::with_highlights(
            text::with_points(
                text::with_placed(text::plan(&plan), &plan.from_places),
                &plan.points,
            ),
            &highlights,
        ),
        data,
        images,
    })
}

/// Names of the areas whose highlights are shown, as they are in the plan.
fn shown_areas(input: &PlanRequest) -> Result<Vec<&str>, String> {
    if input.show_highlights.len() > 4 {
        return Err("show_highlights has more than 4 areas. Ask for the others later".into());
    }
    let names: Vec<_> = input.areas.iter().map(|a| a.name.trim()).collect();
    let find = |wanted: &String| {
        let is_same = |name: &&&str| name.to_lowercase() == wanted.trim().to_lowercase();
        names.iter().find(is_same).copied().ok_or_else(|| {
            format!(
                "show_highlights: there is no area \"{wanted}\". Use names of: {}",
                names.join(", ")
            )
        })
    };
    input.show_highlights.iter().map(find).collect()
}

fn planned_choices(plan: &PaintPlan, name: &str) -> Result<(Image, String), String> {
    if let Some(area) = plan.not_planned.iter().find(|a| a.name == name) {
        return Err(format!(
            "the highlights of \"{name}\" cannot be shown, because it is not planned: {}",
            area.message
        ));
    }
    let area = plan.areas.iter().find(|a| a.name == name);
    let area = area.ok_or_else(|| format!("\"{name}\" is not planned"))?;
    let mut places = plan.pictures.iter().flat_map(|picture| {
        let outlined = picture.outlined.iter();
        outlined.map(move |o| (picture, o))
    });
    let Some((picture, own)) = places.find(|(_, o)| o.name == name) else {
        return Err(no_outlines(name));
    };
    let relief = picture.model.as_ref().and_then(OfModel::relief);
    let suggestion = area.suggestion.as_ref();
    let suggestion = suggestion.ok_or_else(|| format!("\"{name}\" is not planned"))?;
    let (image, not_visible) = choices_image(
        area,
        suggestion,
        &picture.picture,
        &own.outlines,
        relief.as_ref(),
    )?;
    Ok((image, text::highlights(area, suggestion, &not_visible)))
}

fn no_outlines(area: &str) -> String {
    format!(
        "\"{area}\" has no outlines, so its highlights cannot be shown. Outline it in a picture"
    )
}

fn check_outlines(area: &str, outlines: &[Outline]) -> Result<(), String> {
    if outlines.is_empty() {
        return Err(no_outlines(area));
    }
    Ok(())
}

/// The area with its shadow and with each highlight, and which of them would not show.
fn choices_image(
    area: &AreaPlan,
    suggestion: &highlights::Suggestion,
    picture: &Picture,
    outlines: &[Outline],
    relief: Option<&Relief>,
) -> Result<(Image, Vec<Step>), String> {
    let name = &area.name;
    let known = area.tones().ok_or_else(|| {
        format!("the colour of \"{name}\" is not known, so its highlights cannot be shown")
    })?;
    let choices = Choices::of(known);
    let details = details(
        &picture.reduced(DETAILS_FROM),
        outlines,
        &choices.tones,
        relief,
    );
    let details = details.ok_or_else(|| no_outlines(name))?;
    let suggested = suggestion.steps();
    let jpeg = render::choices_picture(name, &details, &choices, &suggested, &area.chosen())
        .map_err(|e| e.to_string())?;
    Ok(((jpeg, JPEG), choices.not_visible))
}

/// Areas that were outlined from places. Nothing is added if there are none.
fn add_placed(data: &mut Value, placed: &[Placed]) {
    if !placed.is_empty() {
        data["from_places"] = json!(placed);
    }
}

/// Colours that were read from pictures. Nothing is added if there are none.
fn add_points(data: &mut Value, pictures: &[PointPicture]) {
    let points = pictures.iter().flat_map(|picture| {
        let one = |p: &Point| {
            json!({
                "name": p.name, "picture": picture.label, "at": p.at, "hex": screen_hex(p.colour),
            })
        };
        picture.points.iter().map(one)
    });
    let points: Vec<Value> = points.collect();
    if !points.is_empty() {
        data["points"] = json!(points);
    }
}

/// One for each picture that colours were read from.
fn point_pictures(pictures: &[PointPicture]) -> Result<Vec<Image>, String> {
    let draw = |p| Ok((render::point_picture(p).map_err(|e| e.to_string())?, JPEG));
    pictures.iter().map(draw).collect()
}

type Image = (Vec<u8>, &'static str);

/// One for each picture that areas are measured in.
fn area_pictures(plan: &PaintPlan) -> Result<Vec<Image>, String> {
    let draw = |p| Ok((render::area_picture(p).map_err(|e| e.to_string())?, JPEG));
    plan.pictures.iter().map(draw).collect()
}

fn plan_picture(plan: &PaintPlan) -> Result<Image, String> {
    let png = render::to_png(&render::plan_svg(plan)).map_err(|e| e.to_string())?;
    Ok((png, PNG))
}

/// What there is for the steps that nothing owned is close to.
fn far_picture(plan: &PaintPlan) -> Result<Option<Image>, String> {
    let image = render::far_svg(plan).map(|svg| Ok((render::to_png(&svg)?, PNG)));
    let image: Result<_, render::RenderError> = image.transpose();
    image.map_err(|e| e.to_string())
}

/// The highlights that suit an area. Nothing is added for a saved one.
fn planned_data(area: &AreaPlan) -> Value {
    let mut data = area_data(area);
    if let Some(own) = &area.suggestion {
        data["highlights"] = json!({
            "suggested": own.suggested,
            "reason": own.reason,
            "offered": own.offered,
            "chosen": area.is_chosen,
        });
    }
    data
}

fn area_data(area: &AreaPlan) -> Value {
    json!({
        "name": area.name,
        "picture": area.picture,
        "surface": area.surface,
        "material": area.material,
        "share": (area.share * 1000.0).round() / 1000.0,
        "size": area.size,
        "steps": area.steps.iter().zip(0..).map(step_data).collect::<Vec<_>>(),
        "not_visible": area.not_visible,
        "paints": area.paints,
        "warnings": area.warnings,
    })
}

/// With its place in the area.
fn step_data((step, at): (&PlanStep, usize)) -> Value {
    let mut data = result_data(&step.result);
    let aim = step
        .result
        .target
        .lab()
        .filter(|_| step.result.verdict.is_some());
    let own = json!({
        "step": step.step,
        "how": step.step.how(at == 0),
        "source": step.source,
        "optional": step.optional,
        "original_colour": step.original_colour.map(screen_hex),
        "aim": aim.map(screen_hex),
        "less_vivid": step.less_vivid,
        "original_delta_e": step.original_delta_e.map(round),
    });
    if let (Some(data), Value::Object(own)) = (data.as_object_mut(), own) {
        data.remove("name");
        data.extend(own);
    }
    data
}

fn result_data(result: &TargetResult) -> Value {
    let suggestion = |s: &Option<Suggestion>| {
        s.as_ref()
            .map(|s| json!({ "paint": s.paint, "delta_e": round(s.delta_e) }))
    };
    let far = result.target.lab().filter(|_| result.is_far());
    let mut recipes = result.recommended.iter().chain(&result.alternatives);
    let mut best = result.best_in().into_iter();
    let mut next = || {
        let recipe = recipes.next()?;
        let mut data = recipe_data(recipe);
        if let (Some(wanted), Some(best)) = (far, best.next()) {
            data["best_in"] = json!(best);
            data["difference"] = json!(difference(wanted, recipe.predicted).to_string());
        }
        Some(data)
    };
    let recommended = result.recommended.as_ref().and_then(|_| next());
    let alternatives: Vec<_> = std::iter::from_fn(next).collect();
    let mut data = json!({
        "name": result.target.name,
        "verdict": result.verdict,
        "advice": result.advice,
        "confidence": result.confidence,
        "difference": result.difference,
        "recommended": recommended,
        "alternatives": alternatives,
        "suggested": suggestion(&result.suggested),
        "closest": suggestion(&result.closest),
    });
    if let Some(mix) = &result.suggested_mix {
        data["suggested_mix"] = recipe_data(mix);
    }
    if let Some(wanted) = far {
        let closer = result
            .closer
            .iter()
            .map(|recipe| closer_data(wanted, recipe));
        data["closer"] = closer.collect();
    }
    data
}

/// A paint to buy that is closer than what the user owns.
fn closer_data(wanted: Lab, recipe: &Recipe) -> Value {
    let is_mix = recipe.ingredients.len() > 1;
    json!({
        "paint": to_buy(recipe),
        "recipe": is_mix.then(|| recipe_data(recipe)),
        "delta_e": round(recipe.delta_e),
        "difference": difference(wanted, recipe.predicted).to_string(),
    })
}

fn ingredients(list: &[advice::Ingredient]) -> Value {
    let one = |i: &advice::Ingredient| json!({ "paint": i.paint, "drops": i.drops });
    list.iter().map(one).collect()
}

fn recipe_data(recipe: &Recipe) -> Value {
    let ingredients: Vec<_> = recipe
        .ingredients
        .iter()
        .map(|i| json!({ "paint": i.paint, "drops": i.drops, "colour_used": i.paint.colour_used }))
        .collect();
    let mut data = json!({
        "ingredients": ingredients,
        "predicted_hex": screen_hex(recipe.predicted),
        "delta_e": round(recipe.delta_e),
    });
    if recipe.is_measured() {
        data["measured"] = json!(true);
    }
    data
}

fn round(delta_e: f64) -> f64 {
    (delta_e * 100.0).round() / 100.0
}
