//! MCP tools. Reads requests, calls the core and formats its answers.

use std::path::PathBuf;

use base64::{Engine, prelude::BASE64_STANDARD};
use paint_core::{
    advice::{self, Recipe, Report, Suggestion, Target, TargetResult, Wanted},
    catalogue::{Lookup, PaintRef, ProductType, ResolvedPaint, built_in, look_up, search},
    colour::{Colour, screen_hex},
    mixer::KubelkaMunk,
    render,
    shelf::{Details, NewPaint, PaintChange, ShelfStore, no_match_message},
};
use rmcp::{
    ErrorData, ServerHandler,
    handler::server::wrapper::Parameters,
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

/// Give exactly one of colour or paint.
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
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PaintSearchInput {
    /// Any words from vendor, article code, name or range, for example "game color blue".
    query: String,
    /// Most paints to return. Default 20.
    #[serde(default)]
    limit: Option<usize>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ShelfAddInput {
    paints: Vec<AddInput>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct AddInput {
    /// For example "Vallejo".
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
    #[serde(default)]
    #[schemars(with = "Option<ProductType>")]
    product_type: Option<String>,
    /// The colour the vendor states.
    #[serde(default)]
    #[schemars(with = "Option<Colour>")]
    chart_colour: Option<Value>,
}

impl DetailsInput {
    fn read(self) -> Result<Details, String> {
        let product_type = match self.product_type {
            None => None,
            Some(text) => Some(ProductType::parse(&text).ok_or_else(|| {
                let known = ProductType::ALL.map(ProductType::name).join(", ");
                format!("unknown product type \"{text}\". Use one of: {known}")
            })?),
        };
        Ok(Details {
            name: self.name,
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
    /// Corrections. Only the given fields change.
    #[serde(default)]
    details: Option<DetailsInput>,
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

/// Text, structured data and PNG images of a successful answer.
struct Answer {
    text: String,
    data: Value,
    images: Vec<Vec<u8>>,
}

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
}

impl PaintServer {
    pub fn new(data_dir: PathBuf) -> Self {
        Self {
            store: ShelfStore::new(data_dir, built_in()),
        }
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
                content.extend(
                    answer
                        .images
                        .iter()
                        .map(|png| ContentBlock::image(BASE64_STANDARD.encode(png), "image/png")),
                );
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
        description = "Find how to mix target colours using only paints the user owns, and whether buying a paint makes more sense. Returns recipes in whole drops, the advice and comparison images.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    async fn recipe_find(
        &self,
        Parameters(input): Parameters<RecipeFindInput>,
    ) -> Result<CallToolResult, ErrorData> {
        self.run(move |store| recipe_find(store, input)).await
    }

    #[tool(
        description = "Find paints in the catalogue and on the shelf by vendor, name or article code.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    async fn paint_search(
        &self,
        Parameters(input): Parameters<PaintSearchInput>,
    ) -> Result<CallToolResult, ErrorData> {
        self.run(move |store| {
            let paints = store.paints().map_err(|e| e.to_string())?;
            let found = search(&paints, &input.query);
            let shown = &found[..found.len().min(input.limit.unwrap_or(20))];
            Ok(Answer::new(
                text::search(&input.query, shown, found.len()),
                json!({ "paints": shown, "total": found.len() }),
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
        description = "Change a paint's details, measured colour or whether the user owns it.",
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
            Ok(Answer::new(
                text::shelf(&owned, mixable),
                json!({ "paints": owned, "mixable_count": mixable }),
            ))
        })
        .await
    }
}

#[tool_handler]
impl ServerHandler for PaintServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("paint-helper", env!("CARGO_PKG_VERSION")))
            .with_instructions(
                "Keeps the user's miniature paints and finds mixing recipes from them. The shelf is \
                 the only reliable list of what the user owns, so do not rely on memory for it. Show \
                 the user the returned images.",
            )
    }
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

fn recipe_find(store: &ShelfStore, input: RecipeFindInput) -> Result<Answer, String> {
    if input.targets.is_empty() {
        return Err("no targets given. Example: {\"targets\": [{\"colour\": \"#2F6F73\"}]}".into());
    }
    let several = input.targets.len() > 1;
    let paints = store.paints().map_err(|e| e.to_string())?;
    let mut targets = Vec::new();
    let mut errors = Vec::new();
    for (index, target) in input.targets.into_iter().enumerate() {
        let name = target.name.clone().filter(|n| !n.trim().is_empty());
        match read_target(target, &paints) {
            Ok((wanted, label)) => targets.push(Target {
                name: name.unwrap_or(label),
                wanted,
            }),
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
    let images: Result<Vec<_>, _> = images.iter().map(|svg| render::to_png(svg)).collect();
    Ok(Answer {
        text: text::report(&report, &errors, &notes, several),
        data: report_data(&report, &errors, &notes, several),
        images: images.map_err(|e| e.to_string())?,
    })
}

/// The wanted colour, and a label for a target without a name.
fn read_target(target: TargetInput, paints: &[ResolvedPaint]) -> Result<(Wanted, String), String> {
    match (target.colour, target.paint) {
        (Some(value), None) => {
            let lab = Colour::parse(&value).map_err(|e| e.to_string())?.lab();
            Ok((Wanted::Colour(lab), screen_hex(lab)))
        }
        (None, Some(wanted)) => match look_up(paints, &wanted) {
            Lookup::One(paint) if paint.mixable && paint.colour().is_none() => Err(format!(
                "{} has no colour value. Give a colour instead, for example {{\"colour\": \"#2F6F73\"}}, or set its measured_colour with shelf_update",
                paint.label()
            )),
            Lookup::One(paint) => Ok((Wanted::Paint(paint.clone()), paint.label())),
            other => Err(no_match_message(&wanted, &other)),
        },
        _ => {
            Err("give exactly one of colour or paint, for example {\"colour\": \"#2F6F73\"}".into())
        }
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
        let listed = |paints: &[advice::ListedPaint]| -> Vec<Value> {
            paints
                .iter()
                .map(|l| json!({ "paint": l.paint, "for": l.targets }))
                .collect()
        };
        data["shopping_list"] = json!({
            "needed": listed(&report.shopping_list.needed),
            "optional": listed(&report.shopping_list.optional),
        });
    }
    data
}

fn result_data(result: &TargetResult) -> Value {
    let suggestion = |s: &Option<Suggestion>| {
        s.as_ref()
            .map(|s| json!({ "paint": s.paint, "delta_e": round(s.delta_e) }))
    };
    json!({
        "name": result.target.name,
        "verdict": result.verdict,
        "advice": result.advice,
        "confidence": result.confidence,
        "difference": result.difference,
        "recommended": result.recommended.as_ref().map(recipe_data),
        "alternatives": result.alternatives.iter().map(recipe_data).collect::<Vec<_>>(),
        "suggested": suggestion(&result.suggested),
        "closest": suggestion(&result.closest),
    })
}

fn recipe_data(recipe: &Recipe) -> Value {
    let ingredients: Vec<_> = recipe
        .ingredients
        .iter()
        .map(|i| json!({ "paint": i.paint, "drops": i.drops, "colour_used": i.paint.colour_used }))
        .collect();
    json!({
        "ingredients": ingredients,
        "predicted_hex": screen_hex(recipe.predicted),
        "delta_e": round(recipe.delta_e),
    })
}

fn round(delta_e: f64) -> f64 {
    (delta_e * 100.0).round() / 100.0
}
