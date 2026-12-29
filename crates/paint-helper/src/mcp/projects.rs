//! Tools for saved projects.

use std::path::PathBuf;

use paint_core::{
    mixer::KubelkaMunk,
    plan::{PictureInput, PictureKind, PlanArea, PlanRequest, PlanStep, plan_in},
    project::{OwnRecipe, Project, Shelf, ShelfChange, StepAt, StepRef, View},
    projects::{ProjectStore, ProjectWant, Replace},
    render,
    replan::{AreaChange, Replan, StepChange, replan},
    shelf::ShelfStore,
};
use rmcp::{
    ErrorData, handler::server::wrapper::Parameters, model::CallToolResult, tool, tool_router,
};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

use super::{
    Answer, JPEG, PaintServer, area_data, area_pictures, plan_picture, recipe_data, round,
    shopping_data, step_data,
};
use crate::text::projects as text;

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
    /// The areas exactly as in the plan the user agreed to.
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
    /// Names of areas to remove.
    #[serde(default)]
    remove_areas: Vec<String>,
    /// Only after the user agreed to lose done steps of removed areas.
    #[serde(default)]
    lose_done: bool,
    /// All area names in their new painting order.
    #[serde(default)]
    order: Vec<String>,
    /// true plans all areas with open steps again with the paints that are owned now.
    #[serde(default)]
    use_shelf: bool,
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
struct NoteInput {
    /// Without it, the note is for the whole project.
    #[serde(default)]
    area: Option<String>,
    /// Replaces the note. Empty text removes it.
    text: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct PictureChange {
    label: String,
    #[serde(default)]
    new_label: Option<String>,
    #[serde(default)]
    kind: Option<PictureKind>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PictureViewInput {
    project: String,
    /// Label of the picture.
    picture: String,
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
        description = "Plan a miniature as reference_plan does and save it as a new project with copies of its pictures. Only when the user asks for it or agreed. If an area cannot be planned, nothing is saved.",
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
        description = "Change the plan of a project: correct, add, remove or reorder areas, or update open steps to the current shelf. Send only what changes. Other areas and done steps stay. With preview, nothing is saved.",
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
        description = "Mark steps of a project as done, record the recipe that was used, set notes, rename or finish it, and add, relabel or remove pictures. Everything in one call is saved together. The planned colours stay.",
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
        self.run_project(move |shelf, projects| update(shelf, projects, &input))
            .await
    }

    #[tool(
        description = "Look at a picture of a project by its label.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    async fn project_picture(
        &self,
        Parameters(input): Parameters<PictureViewInput>,
    ) -> Result<CallToolResult, ErrorData> {
        self.run_project(move |_, projects| picture(projects, &input))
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
        description = "Delete a project with its pictures for good. Always ask the user first.",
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
    let request = PlanRequest {
        picture: input.picture,
        pictures: input.pictures,
        areas: input.areas,
    };
    let paints = shelf.paints().map_err(|e| e.to_string())?;
    let pictures = request.open()?;
    let plan = plan_in(&KubelkaMunk, &paints, &request.areas, &pictures)?;
    if !plan.not_planned.is_empty() {
        return Err(text::not_saved(&plan.not_planned));
    }
    let mut project = Project::new(
        &input.name,
        input.note.as_deref(),
        &request.areas,
        &pictures,
        &plan,
    )?;
    let shelf = Shelf::new(&paints);
    for recipe in &input.recipes {
        project.choose_recipe(&KubelkaMunk, &shelf, recipe)?;
    }
    let stored = projects
        .save_new(project, &pictures, replace.as_ref())
        .map_err(|e| e.to_string())?;
    let view = stored.project.view(&KubelkaMunk, &shelf, &[]);
    Ok(Answer::new(
        text::saved(&view, &stored.revision, &pictures.same),
        saved_data(&view, &stored.revision, &pictures.same),
    ))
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
    if !input.next {
        return Ok(Answer {
            text: text::project(&view, &stored.revision),
            data: project_data(&view, &stored.revision),
            images: images(&view)?,
        });
    }
    let text = text::next(&view, &stored.revision);
    match &view.next {
        Some(next) => {
            view.plan = view.plan.only(&next.at.area);
            view.shelf_changes.retain(|(at, _)| *at == next.at);
        }
        None => view.plan.areas.clear(),
    }
    let mut data = project_data(&view, &stored.revision);
    if let Value::Object(fields) = &mut data {
        for whole in ["shopping_list", "take_from_shelf", "alike", "pictures"] {
            fields.remove(whole);
        }
    }
    Ok(Answer {
        text,
        data,
        images: if view.next.is_some() {
            images(&view)?
        } else {
            Vec::new()
        },
    })
}

/// The plan picture first: it shows how far the user is.
fn images(view: &View) -> Result<Vec<super::Image>, String> {
    let mut images = vec![plan_picture(&view.plan)?];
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
        areas: input.areas,
        pictures: input.pictures,
        remove_areas: input.remove_areas,
        lose_done: input.lose_done,
        order: input.order,
        use_shelf: input.use_shelf,
    };
    let new = replan(&KubelkaMunk, &paints, &stored, &change)?;
    let (project, revision) = if input.preview {
        (new.project, stored.revision)
    } else {
        let saved = projects
            .save_change(&stored, new.project, &new.pictures)
            .map_err(|e| e.to_string())?;
        (saved.project, saved.revision)
    };
    let view = project.view(&KubelkaMunk, &Shelf::new(&paints), &new.opened);
    let mut data = project_data(&view, &revision);
    data["saved"] = json!(!input.preview);
    data["changes"] = new.changes.iter().map(change_data).collect();
    data["same_pictures"] = json!(new.pictures.same);
    Ok(Answer {
        text: [
            text::replanned(&new.changes, &new.pictures.same, input.preview),
            text::project(&view, &revision),
        ]
        .join("\n\n"),
        data,
        images: images(&view)?,
    })
}

fn update(
    shelf: &ShelfStore,
    projects: &ProjectStore,
    input: &UpdateInput,
) -> Result<Answer, String> {
    let stored = projects
        .find_revision(&input.project, &input.revision)
        .map_err(|e| e.to_string())?;
    let paints = shelf.paints().map_err(|e| e.to_string())?;
    let shelf = Shelf::new(&paints);
    let mut changed = stored.clone();
    let project = &mut changed.project;
    let mut lines = Vec::new();
    let mut not_owned = Vec::new();
    for label in &input.remove_pictures {
        project.remove_picture(label)?;
        lines.push(format!("Picture {} removed", label.trim()));
    }
    for change in &input.change_pictures {
        project.relabel_picture(&change.label, change.new_label.as_deref(), change.kind)?;
        let label = change.new_label.as_ref().unwrap_or(&change.label);
        lines.push(format!("Picture {} changed to {}", change.label.trim(), {
            let kind = project.find_picture(label)?.kind;
            text::picture_name(label, kind)
        }));
    }
    let mut pictures = changed.pictures(|_| false);
    pictures.add_all(&input.add_pictures)?;
    let project = &mut changed.project;
    let before = project.pictures.len();
    project.add_pictures(&pictures);
    for added in &project.pictures[before..] {
        lines.push(format!(
            "Picture {} added",
            text::picture_name(&added.label, added.kind)
        ));
    }
    lines.extend(pictures.same.iter().map(text::same_picture));
    for recipe in &input.recipes {
        let at = project.choose_recipe(&KubelkaMunk, &shelf, recipe)?;
        lines.push(format!("Recipe saved for {at}: {}", {
            let view = project.view(&KubelkaMunk, &shelf, &[]);
            text::recipe_at(&view, &at)
        }));
    }
    for (steps, done) in [(&input.done, true), (&input.not_done, false)] {
        for step in steps {
            let marked = project.mark(step, done, &shelf)?;
            lines.push(text::marked(&marked, done));
            not_owned.extend(marked.into_iter().filter(|m| !m.not_owned.is_empty()));
        }
    }
    for note in &input.notes {
        project.set_note(note.area.as_deref(), &note.text)?;
        let place = note.area.as_deref().map_or("the project", str::trim);
        let what = if note.text.trim().is_empty() {
            "removed from"
        } else {
            "saved for"
        };
        lines.push(format!("Note {what} {place}"));
    }
    if let Some(name) = &input.rename {
        name.trim().clone_into(&mut project.name);
        lines.push(format!("Renamed to {}", project.name));
    }
    if let Some(finished) = input.finished {
        project.finished = finished;
        lines.push(if finished { "Finished" } else { "Not finished" }.into());
    }
    if lines.is_empty() {
        return Err("nothing to change. Give at least one of done, not_done, recipes, notes, rename, finished, add_pictures, change_pictures and remove_pictures. To change the plan, use project_replan".into());
    }

    let saved = projects
        .save_change(&stored, changed.project, &pictures)
        .map_err(|e| e.to_string())?;
    let view = saved.project.view(&KubelkaMunk, &shelf, &[]);
    let missing = not_owned
        .iter()
        .map(|m| json!({ "area": m.at.area, "step": m.at.step, "paints": m.not_owned }));
    Ok(Answer::new(
        text::updated(&view, &saved.revision, &lines, &not_owned),
        json!({
            "name": view.name,
            "revision": saved.revision,
            "finished": view.finished,
            "changes": lines,
            "progress": view.progress,
            "next": view.next,
            "only_optional": view.only_optional,
            "not_owned": missing.collect::<Vec<_>>(),
            "same_pictures": pictures.same,
        }),
    ))
}

fn picture(projects: &ProjectStore, input: &PictureViewInput) -> Result<Answer, String> {
    let stored = projects.find(&input.project).map_err(|e| e.to_string())?;
    let own = stored.project.find_picture(&input.picture)?;
    let picture = stored.open_picture(own)?;
    let jpeg = render::view_picture(&picture).map_err(|e| e.to_string())?;
    let name = text::picture_name(&own.label, own.kind);
    Ok(Answer {
        text: format!("{}: {name}, added {}", stored.project.name, own.added),
        data: json!({
            "project": stored.project.name,
            "label": own.label,
            "kind": own.kind,
            "added": own.added,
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
            let reasons = w.needed_for.iter().map(
                |(project, at)| json!({ "project": project, "area": at.area, "step": at.step }),
            );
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

fn project_data(view: &View, revision: &str) -> Value {
    let areas = view.plan.areas.iter().map(|area| {
        let mut data = area_data(area);
        data["note"] = json!(area.note);
        data["steps"] = area.steps.iter().map(project_step_data).collect();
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
        "shopping_list": shopping_data(&view.plan.shopping_list),
        "take_from_shelf": view.plan.take_from_shelf,
        "alike": view.plan.alike,
        "pictures": view.pictures,
    })
}

fn project_step_data(step: &PlanStep) -> Value {
    let mut data = step_data(step);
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
    json!({
        "area": at.area, "step": at.step, "change": name, "paints": paints, "delta_e": delta_e,
    })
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
        }))
    };
    json!({
        "area": change.at.area,
        "step": change.at.step,
        "change": change.kind,
        "before": side(&change.before),
        "after": side(&change.after),
        "choice_dropped": change.choice_dropped,
    })
}
