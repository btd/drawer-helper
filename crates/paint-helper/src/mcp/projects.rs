//! Tools for saved projects.

use std::path::PathBuf;

use paint_core::{
    advice::find_paint,
    catalogue::{PaintRef, ResolvedPaint},
    colour::screen_hex,
    edit::{Did, NoteInput, PictureChange, ProjectEdit, compare},
    effects::Effect,
    message::PictureProblem,
    mixer::KubelkaMunk,
    painting::DETAILS_FROM,
    photo::Picture,
    places::read_places,
    plan::{
        AreaPlan, EffectPlan, Labelled, PaintPlan, PictureInput, PlanArea, PlanRequest, PlanStep,
        Source, plan_in,
    },
    point::read_points,
    project::{
        Marked, OwnRecipe, Project, ProjectPicture, Shelf, ShelfChange, StepAt, StepRef, ToBuy,
        View,
    },
    projects::{Needing, NeedingStep, ProjectStore, ProjectWant, Replace, Stored},
    render,
    replacements::{Instead, Way, WayKind, With, replace},
    replan::{AreaChange, AreaRename, EffectChange, Replan, StepChange, replan},
    shelf::ShelfStore,
    weathering::{Layer, Paintwork, amounts, each_alone},
};
use rmcp::{
    ErrorData, handler::server::wrapper::Parameters, model::CallToolResult, tool, tool_router,
};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

use super::{
    Answer, JPEG, PNG, PaintServer, add_placed, add_points, area_data, area_pictures,
    check_outlines, choices_image, far_picture, plan_picture, point_pictures, recipe_data, round,
    shopping_data, step_data,
};
use crate::text::{
    highlights as highlights_text,
    projects::{self as text, Found, Lying},
    with_placed, with_points,
};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SaveInput {
    /// What the user calls it, for example "Knight".
    name: String,
    /// As in reference_plan.
    #[serde(default)]
    picture: Option<PathBuf>,
    /// As in reference_plan.
    #[serde(default)]
    pictures: Vec<PictureInput>,
    /// The areas exactly as in the plan the user agreed to. Without areas, only the pictures are
    /// saved, and areas follow with project_replan.
    #[serde(default)]
    areas: Vec<PlanArea>,
    /// Recipes the user chose instead of the recommended ones.
    #[serde(default)]
    recipes: Vec<OwnRecipe>,
    #[serde(default)]
    note: Option<String>,
    /// Revision of the project with this name, to replace it completely with its notes, progress and
    /// pictures. Ask the user first.
    #[serde(default)]
    replace: Option<String>,
    /// Only with replace, after the user agreed to lose the steps marked as done.
    #[serde(default)]
    lose_done: bool,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OpenInput {
    /// Its name, or a part that only one name has.
    project: String,
    /// true shows only the next step.
    #[serde(default)]
    next: bool,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(extend("required" = ["project", "revision"]))]
pub struct ReplanInput {
    project: String,
    /// The revision from the last result for this project.
    #[serde(default)]
    revision: String,
    /// Only the areas that change, each with only the fields that change.
    #[serde(default)]
    areas: Vec<AreaChange>,
    /// New pictures that these areas are measured in.
    #[serde(default)]
    pictures: Vec<PictureInput>,
    /// New names for areas. Their recipes, notes and progress stay. Everywhere else in this call use
    /// the former names, except in order.
    #[serde(default)]
    rename_areas: Vec<AreaRename>,
    /// Names of areas to remove.
    #[serde(default)]
    remove_areas: Vec<String>,
    /// Effects to add or change, such as mud. Only if the user wants them.
    #[serde(default)]
    effects: Vec<EffectChange>,
    /// Effects to remove.
    #[serde(default)]
    remove_effects: Vec<Effect>,
    /// Only after the user agreed to lose done steps of removed areas and effects.
    #[serde(default)]
    lose_done: bool,
    /// All area names in their new painting order.
    #[serde(default)]
    order: Vec<String>,
    /// true plans all areas with open steps again with the paints that are owned now.
    #[serde(default)]
    use_shelf: bool,
    /// Only with use_shelf: true keeps the recipes as they are, after the user saw what use_shelf
    /// would change and does not want it. Saves only that.
    #[serde(default)]
    keep: bool,
    /// true shows what would change and saves nothing.
    #[serde(default)]
    preview: bool,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(extend("required" = ["project", "revision"]))]
pub struct UpdateInput {
    project: String,
    /// The revision from the last result for this project.
    #[serde(default)]
    revision: String,
    /// Steps that are painted.
    #[serde(default)]
    done: Vec<StepRef>,
    /// Steps that were marked by mistake or are painted again.
    #[serde(default)]
    not_done: Vec<StepRef>,
    /// Recipes the user chose. For a done step, what was used.
    #[serde(default)]
    recipes: Vec<OwnRecipe>,
    /// Paints that the user wants to buy for steps that nothing owned is close to, from closer. The
    /// step waits for the paint, and it is on the shopping list.
    #[serde(default)]
    buy: Vec<ToBuy>,
    /// Does without a paint in all open steps that need it, after the user chose one of the ways
    /// that paint_replacements showed.
    #[serde(default)]
    replace: Option<ReplaceInput>,
    #[serde(default)]
    notes: Vec<NoteInput>,
    /// The new name.
    #[serde(default)]
    rename: Option<String>,
    /// true when the miniature is finished, false to continue with it.
    #[serde(default)]
    finished: Option<bool>,
    #[serde(default)]
    add_pictures: Vec<PictureInput>,
    #[serde(default)]
    change_pictures: Vec<PictureChange>,
    /// Labels.
    #[serde(default)]
    remove_pictures: Vec<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(extend("required" = ["project", "revision"]))]
pub struct UndoInput {
    project: String,
    /// The revision from the last result for this project.
    #[serde(default)]
    revision: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PictureViewInput {
    project: String,
    /// Label of the picture. Without it, the overview: all pictures with areas, painted, and the colours of every area.
    #[serde(default)]
    picture: Option<String>,
    /// Show the areas in it with their planned colours, as if painted, with light and shadow kept. Everything else is
    /// grey like primer.
    #[serde(default)]
    painted: bool,
    /// true leaves the effects out. Alone, for the overview without effects. With picture, that one painted without them.
    #[serde(default)]
    clean: bool,
    /// Small pictures of effects in this picture, to choose from. choices: each effect, as if it was on everything that
    /// it suits. Name of an effect: a little, some and a lot of it. Not with painted, clean or highlights.
    #[serde(default)]
    effects: Option<EffectsView>,
    /// Name of an area. Shows only this area, with a shadow, with layers, with dry brush and with edges, to choose
    /// from. Not with picture or painted.
    #[serde(default)]
    highlights: Option<String>,
}

#[derive(Clone, Copy, Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum EffectsView {
    Choices,
    Glaze,
    Chips,
    Rust,
    Mud,
    Blood,
}

impl EffectsView {
    /// `None` for all of them.
    fn effect(self) -> Option<Effect> {
        Some(match self {
            Self::Choices => return None,
            Self::Glaze => Effect::Glaze,
            Self::Chips => Effect::Chips,
            Self::Rust => Effect::Rust,
            Self::Mud => Effect::Mud,
            Self::Blood => Effect::Blood,
        })
    }
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ShoppingInput {
    /// Names of projects. Without it, all unfinished ones.
    #[serde(default)]
    projects: Vec<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct ReplaceInput {
    /// The paint that the user cannot get.
    paint: PaintRef,
    /// mix: owned paints. same_series: another paint of the same series. other_series: a paint of
    /// the other maker, used pure.
    with: WayKind,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReplacementsInput {
    /// The paint that the user cannot get.
    paint: PaintRef,
    /// Names of projects with steps that need it. Without it, all unfinished ones. [] compares only
    /// with the colour of the paint.
    #[serde(default)]
    projects: Option<Vec<String>>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(extend("required" = ["project", "revision"]))]
pub struct DeleteInput {
    project: String,
    /// The revision from the last result for this project.
    #[serde(default)]
    revision: String,
}

#[tool_router(router = project_router, vis = "pub(super)")]
impl PaintServer {
    #[tool(
        description = "Plan a miniature as reference_plan does and save it as a new project with copies of its pictures. Only when the user asks for it or agreed. If an area cannot be planned, nothing is saved. To start with pictures only and add areas later, leave out areas.",
        annotations(
            destructive_hint = true,
            idempotent_hint = false,
            open_world_hint = false
        )
    )]
    async fn project_save(
        &self,
        Parameters(input): Parameters<SaveInput>,
    ) -> Result<CallToolResult, ErrorData> {
        self.run_project(|shelf, projects| save(shelf, projects, input))
            .await
    }

    #[tool(
        description = "List the saved projects with their progress, unfinished ones first.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    async fn project_list(&self) -> Result<CallToolResult, ErrorData> {
        self.run_project(|_, projects| list(projects)).await
    }

    #[tool(
        description = "Open a saved project: its recipes as they were saved, progress, the next step, what changed on the shelf, what to buy, and its pictures. With next, only the step to paint now. Show the user the pictures.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    async fn project_open(
        &self,
        Parameters(input): Parameters<OpenInput>,
    ) -> Result<CallToolResult, ErrorData> {
        self.run_project(move |shelf, projects| open(shelf, projects, &input))
            .await
    }

    #[tool(
        description = "Change the plan of a project: correct, add, rename, remove or reorder areas, leave out highlights in places, add, change or remove effects (glaze, chipped paint, rust, mud, blood), or update open steps to the current shelf. Effects only if the user asks; do not offer them. After adding one, show the painted picture and name the skipped areas. Send only what changes. Everything else and done steps stay. With preview, nothing is saved.",
        annotations(
            destructive_hint = true,
            idempotent_hint = false,
            open_world_hint = false
        )
    )]
    async fn project_replan(
        &self,
        Parameters(input): Parameters<ReplanInput>,
    ) -> Result<CallToolResult, ErrorData> {
        self.run_project(|shelf, projects| change_plan(shelf, projects, input))
            .await
    }

    #[tool(
        description = "Mark steps of a project as done, record the recipe that was used, let a step wait for a paint to buy, replace a paint that the user cannot get, set notes, rename or finish it, and add, relabel or remove pictures. Everything in one call is saved together. The planned colours stay.",
        annotations(
            destructive_hint = true,
            idempotent_hint = false,
            open_world_hint = false
        )
    )]
    async fn project_update(
        &self,
        Parameters(input): Parameters<UpdateInput>,
    ) -> Result<CallToolResult, ErrorData> {
        self.run_project(move |shelf, projects| update(shelf, projects, input))
            .await
    }

    #[tool(
        description = "Take back the last change of a project, whoever made it: a new plan, a replaced project, marked steps, recipes, notes, pictures or names. Only one change can be taken back. Called again, it brings the change back.",
        annotations(
            destructive_hint = true,
            idempotent_hint = false,
            open_world_hint = false
        )
    )]
    async fn project_undo(
        &self,
        Parameters(input): Parameters<UndoInput>,
    ) -> Result<CallToolResult, ErrorData> {
        self.run_project(move |shelf, projects| undo(shelf, projects, &input))
            .await
    }

    #[tool(
        description = "Look at the colours of a project. Without picture, the overview: every picture with areas side by side, painted in the planned colours, and below them the colours of all steps of each area, so that the user sees the whole scheme at once. Show it after a plan is saved or changed. With picture, only that one by its label, as it is or painted. With highlights, one area with a shadow, with layers, with dry brush and with edges: show it when the user is unsure which of them to choose. With effects, small pictures of each effect or of its amounts: show them when the user is unsure about an effect.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    async fn project_picture(
        &self,
        Parameters(input): Parameters<PictureViewInput>,
    ) -> Result<CallToolResult, ErrorData> {
        self.run_project(move |shelf, projects| picture(shelf, projects, &input))
            .await
    }

    #[tool(
        description = "One shopping list for the open steps of all unfinished projects, or of the named ones.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    async fn project_shopping(
        &self,
        Parameters(input): Parameters<ShoppingInput>,
    ) -> Result<CallToolResult, ErrorData> {
        self.run_project(move |shelf, projects| shopping(shelf, projects, &input))
            .await
    }

    #[tool(
        description = "What to do without a paint that the user cannot get: a mix of owned paints, another paint of the same series, or a pure paint of the other maker. Compares them for all open steps that need the paint. Saves nothing. Show the image and name the own mix first. project_update with replace takes one of them.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    async fn paint_replacements(
        &self,
        Parameters(input): Parameters<ReplacementsInput>,
    ) -> Result<CallToolResult, ErrorData> {
        self.run_project(move |shelf, projects| replacements(shelf, projects, &input))
            .await
    }

    #[tool(
        description = "Delete a project with its pictures for good. project_undo cannot bring it back. Always ask the user first.",
        annotations(
            destructive_hint = true,
            idempotent_hint = false,
            open_world_hint = false
        )
    )]
    async fn project_delete(
        &self,
        Parameters(input): Parameters<DeleteInput>,
    ) -> Result<CallToolResult, ErrorData> {
        self.run_project(move |_, projects| {
            let deleted = projects
                .delete(&input.project, &input.revision)
                .map_err(|e| e.to_string())?;
            Ok(Answer::new(
                text::deleted(&deleted),
                json!({
                    "name": deleted.name,
                    "deleted_pictures": deleted.pictures,
                    "left": deleted.left,
                }),
            ))
        })
        .await
    }
}

impl PaintServer {
    async fn run_project(
        &self,
        work: impl FnOnce(&ShelfStore, &ProjectStore) -> Result<Answer, String> + Send + 'static,
    ) -> Result<CallToolResult, ErrorData> {
        let projects = self.projects.clone();
        self.run(move |shelf| work(shelf, &projects)).await
    }
}

fn save(shelf: &ShelfStore, projects: &ProjectStore, input: SaveInput) -> Result<Answer, String> {
    let replace = input.replace.map(|revision| Replace {
        revision,
        lose_done: input.lose_done,
    });
    projects
        .check_new(&input.name, replace.as_ref())
        .map_err(|e| e.to_string())?;
    let mut request = PlanRequest {
        picture: input.picture,
        pictures: input.pictures,
        areas: input.areas,
        show_highlights: Vec::new(),
    };
    let paints = shelf.paints().map_err(|e| e.to_string())?;
    let mut pictures = request.open()?;
    let points = read_points(&mut request.areas, &mut pictures, |p| p.picture.clone())?;
    let placed = read_places(
        &mut request.areas,
        &mut pictures,
        |p| p.picture.clone(),
        Labelled::new_shape,
    )?;
    let note = input.note.as_deref();
    let mut project = if request.areas.is_empty() {
        Project::without_areas(&input.name, note, &pictures)?
    } else {
        let plan = plan_in(&KubelkaMunk, &paints, &request.areas, &pictures)?;
        if !plan.not_planned.is_empty() {
            return Err(text::not_saved(&plan.not_planned));
        }
        Project::new(&input.name, note, &request.areas, &pictures, &plan)?
    };
    let shelf = Shelf::new(&paints);
    for recipe in &input.recipes {
        project.choose_recipe(&KubelkaMunk, &shelf, recipe)?;
    }
    let stored = projects
        .save_new(project, &pictures, replace.as_ref())
        .map_err(|e| e.to_string())?;
    let view = stored.project.view(&KubelkaMunk, &shelf, &[]);
    let text = text::saved(&view, &stored.revision, &pictures.same, replace.is_some());
    let mut data = saved_data(&view, &stored.revision, &pictures.same);
    add_points(&mut data, &points);
    add_placed(&mut data, &placed);
    Ok(Answer {
        text: with_points(with_placed(text, &placed), &points),
        data,
        images: point_pictures(&points)?,
    })
}

/// Only what is needed to compare the saved recipes with the planned ones: agents move large results
/// out of the conversation.
fn saved_data<S: serde::Serialize>(view: &View, revision: &str, same_pictures: &S) -> Value {
    let step = |step: &PlanStep| {
        let recipe = step.result.recommended.as_ref();
        let paints = recipe
            .into_iter()
            .flat_map(|r| &r.ingredients)
            .map(|i| json!({ "code": i.paint.code, "name": i.paint.name, "drops": i.drops }));
        json!({
            "step": step.step,
            "optional": step.optional,
            "recipe_from": step.recipe_from,
            "recipe": paints.collect::<Vec<_>>(),
            "paint": text::special_paint(step),
        })
    };
    let areas = view.plan.areas.iter().map(|area| {
        json!({ "name": area.name, "steps": area.steps.iter().map(step).collect::<Vec<_>>() })
    });
    json!({
        "name": view.name,
        "revision": revision,
        "progress": view.progress,
        "next": view.next,
        "areas": areas.collect::<Vec<_>>(),
        "shopping_list": shopping_data(&view.plan.shopping_list),
        "same_pictures": same_pictures,
    })
}

fn list(projects: &ProjectStore) -> Result<Answer, String> {
    let listing = projects.list().map_err(|e| e.to_string())?;
    let data = listing.projects.iter().map(|p| {
        let progress = p.project.progress();
        json!({
            "name": p.project.name,
            "finished": p.project.finished,
            "done": progress.done,
            "total": progress.total,
            "areas": p.project.areas.len(),
            "changed": p.project.changed,
            "pictures": p.project.pictures.len(),
        })
    });
    let damaged = listing.damaged.iter();
    let damaged = damaged.map(|d| json!({ "file": d.file, "problem": d.problem }));
    Ok(Answer::new(
        text::list(&listing),
        json!({
            "projects": data.collect::<Vec<_>>(),
            "damaged": damaged.collect::<Vec<_>>(),
        }),
    ))
}

fn open(shelf: &ShelfStore, projects: &ProjectStore, input: &OpenInput) -> Result<Answer, String> {
    let stored = projects.find(&input.project).map_err(|e| e.to_string())?;
    let paints = shelf.paints().map_err(|e| e.to_string())?;
    let shelf = Shelf::new(&paints);
    let pictures = stored.open_pictures();
    let mut view = stored.project.view(&KubelkaMunk, &shelf, &pictures);
    let found = found(&stored.project, &view.plan, |own| stored.picture_size(own));
    if !input.next {
        return Ok(Answer {
            text: text::project(&view, &found, &stored.revision),
            data: project_data(&view, &found, &stored.revision),
            images: images(&view, |own| stored.open_picture(own), &stored.project)?,
        });
    }
    let text = text::next(&view, &stored.revision);
    match &view.next {
        Some(next) => {
            view.plan = view.plan.only(&next.at.of);
            view.shelf_changes.retain(|(at, _)| *at == next.at);
        }
        None => {
            view.plan.areas.clear();
            view.plan.effects.clear();
        }
    }
    let mut data = project_data(&view, &found, &stored.revision);
    if let Value::Object(fields) = &mut data {
        for whole in ["shopping_list", "take_from_shelf", "alike", "pictures"] {
            fields.remove(whole);
        }
    }
    Ok(Answer {
        text,
        data,
        images: if view.next.is_some() {
            plan_images(&view)?
        } else {
            Vec::new()
        },
    })
}

/// What shows the state of a project. Without areas, all its pictures, so that they can be outlined.
fn images(
    view: &View,
    open: impl Fn(&ProjectPicture) -> Result<Picture, PictureProblem>,
    project: &Project,
) -> Result<Vec<super::Image>, String> {
    if !project.areas.is_empty() {
        return plan_images(view);
    }
    let pictures = project.pictures.iter().filter_map(|own| open(own).ok());
    let draw = |p: Picture| Ok((render::view_picture(&p).map_err(|e| e.to_string())?, JPEG));
    pictures.map(draw).collect()
}

/// The plan picture first: it shows how far the user is.
fn plan_images(view: &View) -> Result<Vec<super::Image>, String> {
    let mut images = vec![plan_picture(&view.plan)?];
    images.extend(far_picture(&view.plan)?);
    images.extend(area_pictures(&view.plan)?);
    Ok(images)
}

fn change_plan(
    shelf: &ShelfStore,
    projects: &ProjectStore,
    input: ReplanInput,
) -> Result<Answer, String> {
    let stored = projects
        .find_revision(&input.project, &input.revision)
        .map_err(|e| e.to_string())?;
    let paints = shelf.paints().map_err(|e| e.to_string())?;
    let change = Replan {
        leave_out: Vec::new(),
        areas: input.areas,
        rename_areas: input.rename_areas,
        pictures: input.pictures,
        remove_areas: input.remove_areas,
        effects: input.effects,
        remove_effects: input.remove_effects,
        lose_done: input.lose_done,
        order: input.order,
        use_shelf: input.use_shelf,
        keep: input.keep,
    };
    let new = replan(&KubelkaMunk, &paints, &stored, &change)?;
    let (project, revision) = if input.preview {
        (new.project.clone(), stored.revision.clone())
    } else {
        let saved = projects
            .save_change(&stored, new.project.clone(), &new.pictures)
            .map_err(|e| e.to_string())?;
        (saved.project, saved.revision)
    };
    let view = project.view(&KubelkaMunk, &Shelf::new(&paints), &new.opened);
    let open_picture = |own: &ProjectPicture| {
        let opened = new.pictures.list.iter().find(|p| p.id == own.id);
        let opened = opened.and_then(|p| p.picture.as_ref().ok());
        opened.map_or_else(|| stored.open_picture(own), |p| Ok(p.clone()))
    };
    let found = found(&project, &view.plan, |own| {
        let opened = new.pictures.list.iter().find(|p| p.id == own.id);
        let opened = opened.and_then(|p| p.picture.as_ref().ok());
        opened.map_or_else(
            || stored.picture_size(own),
            |p| Some(p.image().dimensions()),
        )
    });
    let mut data = project_data(&view, &found, &revision);
    data["saved"] = json!(!input.preview);
    data["changes"] = new.changes.iter().map(change_data).collect();
    let renamed = new.renamed.iter();
    let renamed = renamed.map(|(name, new)| json!({ "name": name, "new_name": new }));
    data["renamed"] = renamed.collect();
    data["same_pictures"] = json!(new.pictures.same);
    add_points(&mut data, &new.points);
    add_placed(&mut data, &new.from_places);
    let mut images = images(&view, open_picture, &project)?;
    images.extend(point_pictures(&new.points)?);
    let project = text::project(&view, &found, &revision);
    let text = text::replanned(&new, &project, input.preview, input.keep);
    Ok(Answer {
        text: with_points(with_placed(text, &new.from_places), &new.points),
        data,
        images,
    })
}

fn update(
    shelf: &ShelfStore,
    projects: &ProjectStore,
    input: UpdateInput,
) -> Result<Answer, String> {
    let stored = projects
        .find_revision(&input.project, &input.revision)
        .map_err(|e| e.to_string())?;
    let paints = shelf.paints().map_err(|e| e.to_string())?;
    let shelf = Shelf::new(&paints);
    let replace = input.replace.map(|wanted| {
        let paint = find_paint(&paints, &wanted.paint)?.clone();
        let with = way_for(&stored.project, &paints, &paint, wanted.with)?;
        Ok::<_, String>((paint, with))
    });
    let edit = ProjectEdit {
        replace: replace.transpose()?,
        done: input.done,
        not_done: input.not_done,
        recipes: input.recipes,
        buy: input.buy,
        notes: input.notes,
        rename: input.rename,
        finished: input.finished,
        add_pictures: input.add_pictures,
        add_drawn: Vec::new(),
        change_pictures: input.change_pictures,
        remove_pictures: input.remove_pictures,
    };
    let edited = edit.apply(&KubelkaMunk, &shelf, &stored)?;
    if edited.did.is_empty() {
        return Err("nothing to change. Give at least one of done, not_done, recipes, buy, replace, notes, rename, finished, add_pictures, change_pictures and remove_pictures. To change the plan, use project_replan".into());
    }
    let saved = projects
        .save_change(&stored, edited.project, &edited.pictures)
        .map_err(|e| e.to_string())?;
    let view = saved.project.view(&KubelkaMunk, &shelf, &[]);
    let (text, mut data) = changed(&view, &saved.revision, &edited.did);
    data["same_pictures"] = json!(edited.pictures.same);
    Ok(Answer::new(text, data))
}

fn undo(shelf: &ShelfStore, projects: &ProjectStore, input: &UndoInput) -> Result<Answer, String> {
    let undone = projects
        .undo(&input.project, &input.revision)
        .map_err(|e| e.to_string())?;
    let paints = shelf.paints().map_err(|e| e.to_string())?;
    let shelf = Shelf::new(&paints);
    let did = compare(&undone.before.project, &undone.after.project, &shelf);
    let view = undone.after.project.view(&KubelkaMunk, &shelf, &[]);
    let (text, data) = changed(&view, &undone.after.revision, &did);
    Ok(Answer::new(format!("Taken back. {text}"), data))
}

/// What a saved change did, and what is next.
fn changed(view: &View, revision: &str, did: &[Did]) -> (String, Value) {
    let lines: Vec<String> = did.iter().map(text::did).collect();
    let marked = did.iter().filter_map(|did| match did {
        Did::Marked { steps, .. } => Some(steps),
        _ => None,
    });
    let not_owned: Vec<&Marked> = marked
        .flatten()
        .filter(|m| !m.not_owned.is_empty())
        .collect();
    let missing = not_owned
        .iter()
        .map(|m| with_place(&m.at, json!({ "paints": m.not_owned })));
    let data = json!({
        "name": view.name,
        "revision": revision,
        "finished": view.finished,
        "changes": lines,
        "progress": view.progress,
        "next": view.next,
        "only_optional": view.only_optional,
        "not_owned": missing.collect::<Vec<_>>(),
    });
    (text::updated(view, revision, &lines, &not_owned), data)
}

fn picture(
    shelf: &ShelfStore,
    projects: &ProjectStore,
    input: &PictureViewInput,
) -> Result<Answer, String> {
    let stored = projects.find(&input.project).map_err(|e| e.to_string())?;
    let project = &stored.project;
    if let Some(area) = &input.highlights {
        let others = input.painted || input.clean || input.effects.is_some();
        if input.picture.is_some() || others {
            return Err(
                "give highlights alone, without picture, painted, clean and effects".into(),
            );
        }
        return highlights(shelf, &stored, area);
    }
    if let Some(wanted) = input.effects {
        if input.painted || input.clean {
            return Err("give effects with a picture only, without painted and clean".into());
        }
        return effects(shelf, &stored, input.picture.as_deref(), wanted.effect());
    }
    let Some(label) = &input.picture else {
        return overview(shelf, &stored, input.clean);
    };
    let own = project.find_picture(label)?;
    let picture = stored.open_picture(own)?;
    let name = text::picture_name(&own.label, own.kind);
    let mut text = format!("{}: {name}, added {}", project.name, own.added);
    let mut data = json!({
        "project": project.name,
        "label": own.label,
        "kind": own.kind,
        "added": own.added,
    });
    let jpeg = if input.painted || input.clean {
        let paints = shelf.paints().map_err(|e| e.to_string())?;
        let view = project.view(&KubelkaMunk, &Shelf::new(&paints), &[]);
        let (coats, unknown) = project.coats(&view.plan.areas, &own.label);
        let mut layers = project.layers(&view.plan, &own.label);
        layers.retain(|_| !input.clean);
        let on: Vec<_> = layers.iter().map(|l| l.effect).collect();
        text += &text::painted(coats.len(), &on, &unknown);
        let (names, coats): (Vec<_>, Vec<_>) = coats.into_iter().unzip();
        data["painted"] = json!(names);
        data["effects"] = json!(on);
        data["colour_not_known"] = json!(unknown);
        let relief = stored.relief(own);
        let paintwork = Paintwork {
            coats: &coats,
            layers: &layers,
            relief: relief.as_ref(),
            above: own.above(),
        };
        render::painted_view(&picture, &paintwork)
    } else {
        render::view_picture(&picture)
    };
    Ok(Answer {
        text,
        data,
        images: vec![(jpeg.map_err(|e| e.to_string())?, JPEG)],
    })
}

/// An area with each highlight, to choose from.
fn highlights(shelf: &ShelfStore, stored: &Stored, area: &str) -> Result<Answer, String> {
    let project = &stored.project;
    let area = &project.areas[project.area(area)?];
    let paints = shelf.paints().map_err(|e| e.to_string())?;
    let view = project.view(&KubelkaMunk, &Shelf::new(&paints), &[]);
    let plan = view.plan.areas.iter().find(|p| p.name == area.name());
    let plan = plan.ok_or_else(|| format!("\"{}\" is not planned", area.name()))?;
    check_outlines(area.name(), &area.input.outlines)?;
    let label = area.input.picture.as_deref().unwrap_or_default();
    let own = project.find_picture(label)?;
    let picture = stored.open_picture(own)?;
    let relief = stored.relief(own);
    let suggestion = stored.suggestion(area, own, picture.image().dimensions(), plan.is_special());
    let (image, not_visible) = choices_image(
        plan,
        &suggestion,
        &picture,
        &area.input.outlines,
        relief.as_ref(),
    )?;
    Ok(Answer {
        text: format!(
            "{}: {}",
            project.name,
            highlights_text(plan, &suggestion, &not_visible)
        ),
        data: json!({
            "project": project.name,
            "area": area.name(),
            "in_use": plan.chosen(),
            "suggested": suggestion.suggested,
            "reason": suggestion.reason,
            "not_visible": not_visible,
        }),
        images: vec![image],
    })
}

/// Small pictures of all effects, or of the amounts of one, in a picture of the project.
fn effects(
    shelf: &ShelfStore,
    stored: &Stored,
    label: Option<&str>,
    wanted: Option<Effect>,
) -> Result<Answer, String> {
    let project = &stored.project;
    let outlined: Vec<_> = project.outlined_pictures().collect();
    let own = match (label, outlined.as_slice()) {
        (Some(label), _) => project.find_picture(label)?,
        (None, [only]) => only,
        (None, all) => {
            let labels: Vec<_> = all.iter().map(|p| p.label.as_str()).collect();
            return Err(format!(
                "give the picture to show effects in. Pictures with areas: {}",
                if labels.is_empty() {
                    "none".into()
                } else {
                    labels.join(", ")
                }
            ));
        }
    };
    let paints = shelf.paints().map_err(|e| e.to_string())?;
    let plan = project.view(&KubelkaMunk, &Shelf::new(&paints), &[]).plan;
    let (coats, _) = project.coats(&plan.areas, &own.label);
    if coats.is_empty() {
        return Err(format!(
            "no area in {} has a colour, and an effect needs something to lie on",
            own.label
        ));
    }
    let coats: Vec<_> = coats.into_iter().map(|(_, coat)| coat).collect();
    let relief = stored.relief(own);
    let paintwork = Paintwork {
        coats: &coats,
        layers: &[],
        relief: relief.as_ref(),
        above: own.above(),
    };
    let picture = stored.open_picture(own)?.reduced(DETAILS_FROM);
    let (clean, ground) = (paintwork.clean(&picture), paintwork.ground(&picture));
    let in_use = project.effects.iter().map(|e| (e.effect, e.how_much));
    let in_use: Vec<_> = in_use.collect();
    let mut data = json!({ "project": project.name, "picture": own.label });
    let Some(effect) = wanted else {
        let everywhere = |effect| project.layer_everywhere(&plan, &own.label, effect);
        let layers: Vec<Layer> = Effect::ALL.into_iter().filter_map(everywhere).collect();
        let drawn = each_alone(&clean, &ground, &layers);
        let mut drawn: Vec<_> = layers.iter().map(|l| l.effect).zip(drawn).collect();
        let pictures = Effect::ALL.map(|effect| {
            let at = drawn.iter().position(|(own, _)| *own == effect);
            (effect, at.and_then(|at| drawn.swap_remove(at).1))
        });
        let names: Vec<_> = in_use.iter().map(|(effect, _)| *effect).collect();
        let suits = pictures.iter().filter(|(_, p)| p.is_some());
        let suits: Vec<_> = suits.map(|(effect, _)| *effect).collect();
        data["suits"] = json!(suits);
        data["in_use"] = json!(names);
        let heading = format!("Effects, {}", own.label);
        let jpeg = render::effects_picture(&heading, &pictures, &names);
        return Ok(Answer {
            text: text::effect_choices(&project.name, &own.label, &suits, &names),
            data,
            images: vec![(jpeg.map_err(|e| e.to_string())?, JPEG)],
        });
    };
    let mut here = project.layers(&plan, &own.label).into_iter();
    let layer = here
        .find(|l| l.effect == effect)
        .or_else(|| project.layer_everywhere(&plan, &own.label, effect));
    let pictures = layer.and_then(|layer| amounts(&clean, &ground, &layer));
    let pictures =
        pictures.ok_or_else(|| format!("{} suits nothing in {}", effect.name(), own.label))?;
    let used = in_use.iter().find(|(own, _)| *own == effect);
    let used = used.map(|(_, how_much)| *how_much);
    data["effect"] = json!(effect);
    data["in_use"] = json!(used);
    let heading = format!("{}, {}", effect.title(), own.label);
    let jpeg = render::amounts_picture(&heading, &pictures, used);
    Ok(Answer {
        text: text::effect_amounts(&project.name, &own.label, effect, used),
        data,
        images: vec![(jpeg.map_err(|e| e.to_string())?, JPEG)],
    })
}

/// All pictures with areas, painted, and the colours of every area.
fn overview(shelf: &ShelfStore, stored: &Stored, clean: bool) -> Result<Answer, String> {
    let project = &stored.project;
    if project.areas.is_empty() {
        return Err(format!(
            "{} has no areas yet, so there are no colours to show.",
            project.name
        ));
    }
    let paints = shelf.paints().map_err(|e| e.to_string())?;
    let view = project.view(&KubelkaMunk, &Shelf::new(&paints), &[]);
    let side = render::overview_side(project.outlined_pictures().count());
    let mut pictures = Vec::new();
    let mut shown = Vec::new();
    let mut problems = Vec::new();
    for own in project.outlined_pictures() {
        match stored.open_picture(own) {
            Ok(picture) => {
                let (coats, _) = project.coats(&view.plan.areas, &own.label);
                let (names, coats): (Vec<_>, Vec<_>) = coats.into_iter().unzip();
                let mut layers = project.layers(&view.plan, &own.label);
                layers.retain(|_| !clean);
                let effects: Vec<_> = layers.iter().map(|l| l.effect).collect();
                shown.push(json!({ "label": own.label, "painted": names, "effects": effects }));
                let relief = stored.relief(own);
                let paintwork = Paintwork {
                    coats: &coats,
                    layers: &layers,
                    relief: relief.as_ref(),
                    above: own.above(),
                };
                let painted = paintwork.on(&picture.reduced(side));
                pictures.push((own.label.clone(), painted));
            }
            Err(problem) => problems.push(format!("{}: {problem}", own.label)),
        }
    }
    let areas = project.areas.iter().map(|area| {
        let plan = view.plan.areas.iter().find(|p| p.name == area.name());
        (area.name().to_owned(), plan.and_then(AreaPlan::tones))
    });
    let areas: Vec<_> = areas.collect();
    let unknown = areas.iter().filter(|(_, tones)| tones.is_none());
    let unknown: Vec<_> = unknown.map(|(name, _)| name.clone()).collect();
    let labels: Vec<_> = pictures.iter().map(|(label, _)| label.as_str()).collect();
    let text = text::overview(&project.name, areas.len(), &labels, &unknown, &problems);
    let jpeg = render::overview(&pictures, &areas).map_err(|e| e.to_string())?;
    Ok(Answer {
        text,
        data: json!({
            "project": project.name,
            "pictures": shown,
            "areas": areas.iter().map(|(name, _)| name).collect::<Vec<_>>(),
            "colour_not_known": unknown,
            "not_shown": problems,
        }),
        images: vec![(jpeg, JPEG)],
    })
}

fn shopping(
    shelf: &ShelfStore,
    projects: &ProjectStore,
    input: &ShoppingInput,
) -> Result<Answer, String> {
    let paints = shelf.paints().map_err(|e| e.to_string())?;
    let list = projects
        .shopping(&input.projects, &paints)
        .map_err(|e| e.to_string())?;
    let listed = |wants: &[ProjectWant]| -> Vec<Value> {
        let want = |w: &ProjectWant| {
            let reasons = w
                .needed_for
                .iter()
                .map(|(project, at)| with_place(at, json!({ "project": project })));
            json!({ "paint": w.paint, "for": reasons.collect::<Vec<_>>() })
        };
        wants.iter().map(want).collect()
    };
    let not_read = list.not_read.iter();
    let not_read = not_read.map(|d| json!({ "file": d.file, "problem": d.problem }));
    Ok(Answer::new(
        text::shopping(&list),
        json!({
            "needed": listed(&list.needed),
            "optional": listed(&list.optional),
            "not_read": not_read.collect::<Vec<_>>(),
        }),
    ))
}

/// What to take instead of a paint in a project. The error names the ways that there are.
fn way_for(
    project: &Project,
    paints: &[ResolvedPaint],
    paint: &ResolvedPaint,
    kind: WayKind,
) -> Result<With, String> {
    let needing = project.needing(paint);
    if needing.is_empty() {
        return Err(format!("no open step needs {}", paint.label()));
    }
    let wanted: Vec<_> = needing.into_iter().map(|(_, wanted)| wanted).collect();
    let found = replace(&KubelkaMunk, paints, paint, &wanted);
    let way = found.way(kind).map(Way::taken);
    way.ok_or_else(|| text::no_such_way(&found, kind))
}

fn replacements(
    shelf: &ShelfStore,
    projects: &ProjectStore,
    input: &ReplacementsInput,
) -> Result<Answer, String> {
    let paints = shelf.paints().map_err(|e| e.to_string())?;
    let paint = find_paint(&paints, &input.paint)?;
    let needing = match &input.projects {
        Some(names) if names.is_empty() => Needing::default(),
        names => {
            let names = names.as_deref().unwrap_or_default();
            projects.needing(names, paint).map_err(|e| e.to_string())?
        }
    };
    let wanted: Vec<_> = needing.steps.iter().map(|s| s.wanted).collect();
    let found = replace(&KubelkaMunk, &paints, paint, &wanted);
    let place = |step: &NeedingStep, data| {
        let mut data = with_place(&step.at, data);
        data["project"] = json!(step.project);
        data
    };
    // The steps do not count for a paint that is used as it is.
    let compared = if paint.mixable {
        needing.steps.as_slice()
    } else {
        &[]
    };
    let names = compared.iter().map(|s| format!("{} {}", s.project, s.at));
    let svg = render::replacement_svg(&found, &names.collect::<Vec<_>>());
    let image = svg.map(|svg| render::to_png(&svg).map(|png| (png, PNG)));
    let image = image.transpose().map_err(|e| e.to_string())?;
    let way_data = |way: &Way| {
        let mut data = json!({ "way": way.kind });
        match &way.instead {
            Instead::Paint(paint) => {
                data["paint"] = json!(paint);
                if !way.mixed.is_empty() {
                    let all = way.mixed.iter();
                    let all = all.map(|(index, r)| place(&compared[*index], recipe_data(r)));
                    data["recipes"] = all.collect();
                }
            }
            Instead::Mix(recipes) if compared.is_empty() => {
                data["recipes"] = recipes.iter().map(recipe_data).collect();
            }
            Instead::Mix(recipes) => {
                let all = compared.iter().zip(recipes);
                data["recipes"] = all.map(|(s, r)| place(s, recipe_data(r))).collect();
            }
        }
        if let Some(furthest) = &way.furthest {
            data["difference"] = json!(furthest.difference());
            data["delta_e"] = json!(round(furthest.delta_e));
            let step = compared.get(furthest.index);
            data["furthest"] = json!(step.map(|s| place(s, json!({}))));
        }
        data
    };
    let steps = needing.steps.iter();
    let steps = steps.map(|s| place(s, json!({ "wanted": screen_hex(s.wanted.colour) })));
    let revisions = needing.projects.iter();
    let revisions = revisions.map(|p| json!({ "project": p.name, "revision": p.revision }));
    let not_read = needing.not_read.iter();
    let not_read = not_read.map(|d| json!({ "file": d.file, "problem": d.problem }));
    Ok(Answer {
        data: json!({
            "paint": paint,
            "steps": steps.collect::<Vec<_>>(),
            "ways": found.ways.iter().map(way_data).collect::<Vec<_>>(),
            "far_mix": found.far_mix.as_ref().map(way_data),
            "revisions": revisions.collect::<Vec<_>>(),
            "not_read": not_read.collect::<Vec<_>>(),
        }),
        text: text::replacements(&found, &needing, compared),
        images: image.into_iter().collect(),
    })
}

/// Where effects and highlights of a project are.
fn found(
    project: &Project,
    plan: &PaintPlan,
    size: impl Fn(&ProjectPicture) -> Option<(u32, u32)>,
) -> Found {
    let effects = project.effects.iter().map(|own| {
        let places = own.places.iter();
        Lying {
            effect: own.effect,
            lies: project.lies(plan, own, &size),
            places: places
                .map(|p| (p.picture.clone(), p.strokes.len()))
                .collect(),
        }
    });
    let highlights = project.areas.iter().map(|area| {
        let own = project.in_places(area, &size);
        (area.name().to_owned(), own)
    });
    Found {
        effects: effects.collect(),
        highlights: highlights.collect(),
    }
}

fn effect_data(plan: &EffectPlan, found: &[Lying]) -> Value {
    let steps = plan.steps.iter().zip(0..).map(|(step, at)| {
        let mut data = project_step_data((step, at));
        data["how"] = json!(plan.how(step.step));
        if step.source == Source::Usual && text::special_paint(step).is_none() {
            data["usual_colour"] = json!(step.original_colour.map(screen_hex));
            data["usual_delta_e"] = json!(step.original_delta_e.map(round));
        }
        data
    });
    let steps: Vec<_> = steps.collect();
    let mut data = json!({ "effect": plan.effect, "how_much": plan.how_much, "steps": steps });
    if let Some(own) = found.iter().find(|f| f.effect == plan.effect) {
        let skipped = own.lies.skipped.iter().map(|(area, reason)| {
            let message = reason.sentence(plan.effect, area);
            json!({ "area": area, "reason": reason, "message": message })
        });
        let places = own.places.iter();
        let places = places.map(|(picture, n)| json!({ "picture": picture, "strokes": n }));
        data["shows_on"] = json!(own.lies.on);
        data["skipped"] = skipped.collect();
        data["places"] = places.collect();
        data["notes"] = json!(text::effect_notes(plan, &own.lies));
    }
    data
}

fn project_data(view: &View, found: &Found, revision: &str) -> Value {
    let effects = view
        .plan
        .effects
        .iter()
        .map(|plan| effect_data(plan, &found.effects));
    let areas = view.plan.areas.iter().map(|area| {
        let mut data = area_data(area);
        data["note"] = json!(area.note);
        let own = found.highlights.iter().find(|(name, _)| *name == area.name);
        let steps = area.steps.iter().zip(0..).map(|(step, at)| {
            let mut data = project_step_data((step, at));
            let spread = own.and_then(|(_, own)| own.iter().find(|(s, _)| *s == step.step));
            if let Some((_, spread)) = spread {
                data["painted"] = json!(spread);
            }
            data
        });
        data["steps"] = steps.collect();
        data
    });
    let changes = view.shelf_changes.iter();
    let changes = changes.map(|(at, change)| shelf_change_data(at, change));
    json!({
        "name": view.name,
        "revision": revision,
        "finished": view.finished,
        "note": view.note,
        "progress": view.progress,
        "next": view.next,
        "only_optional": view.only_optional,
        "shelf_changes": changes.collect::<Vec<_>>(),
        "areas": areas.collect::<Vec<_>>(),
        "effects": effects.collect::<Vec<_>>(),
        "shopping_list": shopping_data(&view.plan.shopping_list),
        "take_from_shelf": view.plan.take_from_shelf,
        "alike": view.plan.alike,
        "pictures": view.pictures,
    })
}

fn project_step_data((step, at): (&PlanStep, usize)) -> Value {
    let mut data = step_data((step, at));
    data["done"] = json!(step.done);
    data["recipe_from"] = json!(step.recipe_from);
    data
}

fn shelf_change_data(at: &StepAt, change: &ShelfChange) -> Value {
    let (name, paints, delta_e) = match change {
        ShelfChange::PaintMissing(paints) => ("paint_missing", json!(paints), None),
        ShelfChange::PaintBought(paint) => ("paint_bought", json!([paint]), None),
        ShelfChange::ColourMoved(by) => ("colour_moved", json!([]), Some(round(*by))),
    };
    with_place(
        at,
        json!({ "change": name, "paints": paints, "delta_e": delta_e }),
    )
}

fn change_data(change: &StepChange) -> Value {
    let side = |step: &Option<PlanStep>| {
        let step = step.as_ref()?;
        let suggested = step.result.suggested.as_ref();
        Some(json!({
            "advice": step.result.advice,
            "paint": text::special_paint(step),
            "recommended": step.result.recommended.as_ref().map(recipe_data),
            "suggested": suggested.map(|s| &s.paint),
            "suggested_mix": step.result.suggested_mix.as_ref().map(recipe_data),
        }))
    };
    with_place(
        &change.at,
        json!({
            "change": change.kind,
            "before": side(&change.before),
            "after": side(&change.after),
            "choice_dropped": change.choice_dropped,
            "declined": change.declined,
        }),
    )
}

/// Adds the step, and its area or effect.
fn with_place(at: &StepAt, mut data: Value) -> Value {
    if let (Some(data), Value::Object(place)) = (data.as_object_mut(), json!(at)) {
        data.extend(place);
    }
    data
}
