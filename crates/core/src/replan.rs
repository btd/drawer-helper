//! Changes the plan of a project: only the named areas are planned again, and done steps stay.

use std::{borrow::Cow, collections::HashSet};

use schemars::{JsonSchema, Schema, SchemaGenerator};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::{
    advice::{find_paint, predict},
    catalogue::ResolvedPaint,
    colour::{Colour, delta_e},
    effects::Effect,
    message::PictureProblem,
    mixer::PigmentMixer,
    photo::Picture,
    places::{Placed, read_places},
    plan::{
        Labelled, NotPlanned, PictureInput, Pictures, PlanArea, PlanStep, SavedShare, Step,
        check_names, find_surfaces, measure, problems, same_name, solve_areas,
    },
    point::{PointPicture, read_points},
    project::{Declined, Owner, Project, ProjectArea, ProjectStep, Shelf, StepAt, saved_share},
    projects::{OpenedPicture, Stored, lost},
    strokes::LeaveOut,
};

mod effects;
mod leave_out;

pub use effects::{EffectChange, Spots};

/// Opens a picture that is not open yet.
type Open<'a> = &'a dyn Fn(&Labelled) -> Result<Picture, PictureProblem>;

/// A chosen recipe stays while the colour it was chosen for moves less than this.
const SAME_COLOUR: f64 = 0.5;

/// All fields of an area.
const FIELDS: [&str; 11] = [
    "name",
    "picture",
    "outlines",
    "places",
    "colours",
    "paint",
    "surface",
    "material",
    "steps",
    "share",
    "leave_out",
];

/// The fields of an area to change. `null` removes one, and a missing one stays.
#[derive(Clone, Debug, Deserialize)]
#[serde(transparent)]
pub struct AreaChange(Map<String, Value>);

impl JsonSchema for AreaChange {
    fn schema_name() -> Cow<'static, str> {
        "AreaChange".into()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        let mut schema = PlanArea::json_schema(generator);
        schema.insert(
            "description".into(),
            "Only what changes in an area. Missing fields stay, and null removes one. An unknown name adds an area.".into(),
        );
        schema.insert("required".into(), json!(["name"]));
        let fields = schema.get_mut("properties").and_then(Value::as_object_mut);
        for (name, field) in fields.into_iter().flatten() {
            let Some(field) = field.as_object_mut().filter(|_| name != "name") else {
                continue;
            };
            field.remove("default");
            if let Some(Value::String(kind)) = field.get("type") {
                let kind = json!([kind, "null"]);
                field.insert("type".into(), kind);
            } else if let Some(reference) = field.remove("$ref") {
                field.insert(
                    "anyOf".into(),
                    json!([{ "$ref": reference }, { "type": "null" }]),
                );
            }
        }
        let leave_out = leave_out::schema(generator);
        if let Some(fields) = schema.get_mut("properties").and_then(Value::as_object_mut) {
            fields.insert("leave_out".into(), leave_out);
        }
        schema
    }
}

/// A new name for an area. Its recipes, note and progress stay.
#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AreaRename {
    pub name: String,
    pub new_name: String,
}

/// What to change in a plan. Areas are named as before `rename_areas`, except in `order`.
#[derive(Clone, Debug, Default)]
pub struct Replan {
    pub areas: Vec<AreaChange>,
    pub rename_areas: Vec<AreaRename>,
    /// New pictures that the changed areas are measured in.
    pub pictures: Vec<PictureInput>,
    pub remove_areas: Vec<String>,
    /// By area: exactly where its highlights are not painted.
    pub leave_out: Vec<(String, LeaveOut)>,
    pub effects: Vec<EffectChange>,
    pub remove_effects: Vec<Effect>,
    pub lose_done: bool,
    /// All names in their new order, or empty.
    pub order: Vec<String>,
    /// Plan all areas with open steps again.
    pub use_shelf: bool,
    /// Only with `use_shelf`: the recipes stay, and what the shelf would change is remembered as
    /// declined.
    pub keep: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeKind {
    Added,
    Removed,
    Changed,
    /// It is done, so it stays as it was painted.
    Kept,
}

#[derive(Clone, Debug)]
pub struct StepChange {
    pub at: StepAt,
    pub kind: ChangeKind,
    pub before: Option<PlanStep>,
    pub after: Option<PlanStep>,
    /// The user's recipe no longer fits, because the colour is a different one.
    pub choice_dropped: bool,
    /// The user kept the recipe before instead of taking the same change.
    pub declined: bool,
}

/// A changed project that is not saved yet.
#[derive(Clone, Debug)]
pub struct Replanned {
    pub project: Project,
    pub pictures: Pictures,
    /// The pictures as `Project::view` takes them.
    pub opened: Vec<OpenedPicture>,
    /// Former and new names of areas.
    pub renamed: Vec<(String, String)>,
    /// Pictures with places that colours were read from.
    pub points: Vec<PointPicture>,
    /// Areas that were outlined from places.
    pub from_places: Vec<Placed>,
    /// Steps of newly planned and removed areas. Steps that stay the same are left out.
    pub changes: Vec<StepChange>,
}

impl AreaChange {
    fn name(&self) -> Result<&str, String> {
        let name = self.0.get("name").and_then(Value::as_str).map(str::trim);
        name.filter(|n| !n.is_empty())
            .ok_or_else(|| "an area to change has no name".into())
    }

    fn sets(&self, field: &str) -> bool {
        self.0.get(field).is_some_and(|v| !v.is_null())
    }

    /// The input of the area with the changes.
    fn merge(&self, old: Option<&PlanArea>) -> Result<PlanArea, String> {
        let name = self.name()?;
        if let Some(unknown) = self.0.keys().find(|k| !FIELDS.contains(&k.as_str())) {
            return Err(format!(
                "{name}: there is no field {unknown}. Use {}",
                FIELDS.join(", ")
            ));
        }
        let mut merged = match serde_json::to_value(old) {
            Ok(Value::Object(old)) => old,
            _ => Map::new(),
        };
        if self.sets("paint")
            && let Some(Value::Object(colours)) = merged.get_mut("colours")
        {
            colours.remove(Step::Base.name());
        }
        let colours = self.0.get("colours").and_then(Value::as_object);
        let given = |step: &str| colours.is_some_and(|c| c.get(step).is_some_and(|v| !v.is_null()));
        if given(Step::Base.name()) {
            merged.remove("paint");
        }
        if self.sets("places") {
            merged.remove("outlines");
        }
        for (field, value) in &self.0 {
            match (field.as_str(), value) {
                ("name", _) if old.is_some() => {}
                ("leave_out", _) => {}
                (_, Value::Null) => {
                    merged.remove(field);
                }
                ("colours", Value::Object(new)) => {
                    let colours = merged.entry(field.clone()).or_insert_with(|| json!({}));
                    for (step, colour) in new {
                        colours[step] = colour.clone();
                    }
                }
                _ => {
                    merged.insert(field.clone(), value.clone());
                }
            }
        }
        let merged = PlanArea::deserialize(Value::Object(merged));
        let mut merged = merged.map_err(|e| format!("{name}: {e}"))?;
        // Saved colours of steps that are not chosen any more. New ones are a mistake to tell.
        let chosen = merged.steps.clone();
        for step in Step::ALL {
            if chosen.as_ref().is_some_and(|c| !c.contains(&step)) && !given(step.name()) {
                *merged.colours.of_mut(step) = None;
            }
        }
        Ok(merged)
    }
}

impl Replan {
    fn is_empty(&self) -> bool {
        let named = self.areas.is_empty() && self.remove_areas.is_empty();
        let named = named && self.leave_out.is_empty();
        let named = named && self.effects.is_empty() && self.remove_effects.is_empty();
        let lists = named && self.rename_areas.is_empty() && self.order.is_empty();
        lists && !self.use_shelf
    }

    fn check_keep(&self) -> Result<(), String> {
        let only = Self {
            use_shelf: false,
            ..self.clone()
        };
        if self.keep && !self.use_shelf {
            return Err(
                "keep belongs to use_shelf: it keeps the recipes that use_shelf would change"
                    .into(),
            );
        }
        if self.keep && !(only.is_empty() && self.pictures.is_empty()) {
            return Err(
                "keep cannot be used together with other changes. Make them in another call".into(),
            );
        }
        Ok(())
    }
}

/// An area of the changed plan before it is planned.
struct Entry<'a> {
    input: PlanArea,
    old: Option<&'a ProjectArea>,
    again: bool,
    /// Its share must not come from its new picture.
    moved: bool,
    /// The saved share counts.
    keeps_share: bool,
    /// The steps are to be suggested again.
    suggest: bool,
}

/// Works out the changed project. Nothing is saved.
pub fn replan<M: PigmentMixer>(
    mixer: &M,
    paints: &[ResolvedPaint],
    stored: &Stored,
    change: &Replan,
) -> Result<Replanned, String> {
    let project = &stored.project;
    if change.is_empty() {
        return Err(
            "nothing to change. Give areas, rename_areas, remove_areas, effects, remove_effects, order or use_shelf. To only add a picture, use project_update"
                .into(),
        );
    }
    change.check_keep()?;
    let mut pictures = stored.pictures(|_| false);
    pictures.add_all(&change.pictures)?;
    let removed = removed_areas(project, change)?;
    let mut entries = entries(project, change, &pictures, &removed)?;
    let renamed = rename(project, &mut entries, &change.rename_areas)?;
    sort(&mut entries, &change.order)?;
    let mut inputs: Vec<PlanArea> = entries.iter().map(|e| e.input.clone()).collect();
    check_names(&inputs)?;
    let open = |labelled: &Labelled| {
        let saved = project.pictures.iter().find(|p| p.id == labelled.id);
        match (&labelled.picture, saved) {
            (Err(PictureProblem::Skipped), Some(saved)) => stored.open_picture(saved),
            _ => labelled.picture.clone(),
        }
    };
    let mut points = read_points(&mut inputs, &mut pictures, open)?;
    let shape = |labelled: &Labelled| {
        let new = labelled.new_shape()?;
        let saved = project.pictures.iter().find(|p| p.id == labelled.id);
        match saved.filter(|_| new.is_none()) {
            Some(saved) => stored.open_shape(saved),
            None => Ok(new),
        }
    };
    let from_places = read_places(&mut inputs, &mut pictures, open, shape)?;
    for (entry, input) in entries.iter_mut().zip(&inputs) {
        entry.input.clone_from(input);
    }

    let is_used = |label: &str| {
        let mut own = inputs.iter().filter(|i| !i.outlines.is_empty());
        own.any(|i| match &i.picture {
            Some(own) => pictures
                .find(own)
                .is_some_and(|p| pictures.list[p].label == label),
            None => pictures.list.len() == 1,
        })
    };
    let used: Vec<bool> = pictures.list.iter().map(|p| is_used(&p.label)).collect();
    let used_ones = pictures.list.iter_mut().zip(&used).filter(|(_, u)| **u);
    for (labelled, _) in used_ones {
        labelled.picture = open(labelled);
    }

    let saved: Vec<Option<SavedShare>> = entries.iter().map(Entry::saved_share).collect();
    let measured = measure(&inputs, &pictures, &saved)?;
    let mut planned = Vec::new();
    if entries.iter().any(|e| e.again) {
        let wanted = entries.iter().map(|e| e.wanted(paints));
        let wanted: Vec<_> = wanted.collect();
        let found = find_surfaces(&wanted, &pictures, &measured, |labelled| {
            shape(labelled).ok().flatten()
        });
        planned = solve_areas(mixer, paints, &wanted, &pictures, &measured, &found).0;
    }
    let shelf = Shelf::new(paints);
    let mut changes = Vec::new();
    let mut areas = Vec::new();
    let mut failed = Vec::new();
    let mut planned = planned.into_iter();
    for (entry, share) in entries.iter().zip(&measured.shares) {
        let plan = planned.next();
        let mut area = match (entry.old, plan.filter(|_| entry.again)) {
            (_, Some(Ok(plan))) => {
                let mut new = ProjectArea::of(&entry.input, &plan);
                new.leave_out = entry.leave_out();
                entry.mark_optional(paints, &mut new);
                combine(mixer, &shelf, entry.old, new, &mut changes)
            }
            (_, Some(Err(message))) => {
                failed.push(NotPlanned {
                    name: entry.input.name.trim().to_owned(),
                    message,
                });
                continue;
            }
            (Some(old), None) => {
                let mut area = old.clone();
                area.input.name.clone_from(&entry.input.name);
                area.input.material = entry.input.material;
                area
            }
            (None, None) => continue,
        };
        area.share = saved_share(share.value);
        area.share_estimated = share.estimated;
        areas.push(area);
    }
    if !failed.is_empty() {
        return Err(format!("{}\nNothing was changed", problems(&failed)));
    }
    for area in removed {
        changes.extend(area.steps.iter().map(|step| StepChange {
            at: at(area, step.step),
            kind: ChangeKind::Removed,
            before: Some(step.on(area.name(), &shelf)),
            after: None,
            choice_dropped: false,
            declined: false,
        }));
    }

    let mut new = project.clone();
    new.areas = areas;
    new.add_pictures(&pictures);
    leave_out::apply(&mut new, change, &renamed)?;
    if !(new.effects.is_empty() && change.effects.is_empty()) {
        let world = effects::World {
            mixer,
            shelf: &shelf,
            stored,
            renamed: &renamed,
        };
        let more = world.apply(&mut new, change, &mut pictures, &open, &mut changes)?;
        points.extend(more);
        new.add_pictures(&pictures);
    }
    let project = if change.keep {
        keep(project, &new, &changes)?
    } else {
        new
    };
    let opened = project.pictures.iter().map(|own| {
        let place = pictures.list.iter().position(|p| p.id == own.id);
        let state = match place.map(|i| (&pictures.list[i].picture, used[i])) {
            Some((Ok(picture), true)) => Ok(Some(picture.clone())),
            Some((Ok(_), false)) => Ok(None),
            Some((Err(problem), true)) => Err(problem.clone()),
            _ => stored.check_copy(own).map(|()| None),
        };
        (own.label.clone(), state)
    });
    Ok(Replanned {
        opened: opened.collect(),
        project,
        pictures,
        renamed,
        points,
        from_places,
        changes,
    })
}

/// The same project, in which each step remembers what it was offered.
fn keep(project: &Project, offered: &Project, changes: &[StepChange]) -> Result<Project, String> {
    let mut project = project.clone();
    let mut kept = false;
    let changed = changes.iter().filter(|c| c.kind == ChangeKind::Changed);
    for at in changed.map(|c| &c.at) {
        let offer = offered.saved_step(at).and_then(Declined::of);
        if let (Some(own), Some(offer)) = (project.step_mut(at), offer) {
            own.declined = Some(offer);
            kept = true;
        }
    }
    if !kept {
        return Err("nothing to keep: use_shelf would not change a recipe".into());
    }
    Ok(project)
}

fn at(area: &ProjectArea, step: Step) -> StepAt {
    StepAt::area(area.name(), step)
}

fn removed_areas<'a>(
    project: &'a Project,
    change: &Replan,
) -> Result<Vec<&'a ProjectArea>, String> {
    let mut removed: Vec<&ProjectArea> = Vec::new();
    for name in &change.remove_areas {
        let area = &project.areas[project.area(name)?];
        if !removed.iter().any(|r| r.name() == area.name()) {
            removed.push(area);
        }
    }
    let done = removed.iter().flat_map(|area| {
        let done = area.steps.iter().filter(|s| s.done);
        done.map(|s| at(area, s.step))
    });
    let mut done: Vec<_> = done.collect();
    done.extend(effects::removed(project, change)?);
    if !done.is_empty() && !change.lose_done {
        return Err(lost(&done));
    }
    Ok(removed)
}

fn entries<'a>(
    project: &'a Project,
    change: &Replan,
    pictures: &Pictures,
    removed: &[&ProjectArea],
) -> Result<Vec<Entry<'a>>, String> {
    let mut entries: Vec<Entry> = project
        .areas
        .iter()
        .map(|old| Entry {
            input: old.input.clone(),
            old: Some(old),
            again: change.use_shelf && old.steps.iter().any(|s| !s.done),
            moved: false,
            keeps_share: !old.share_estimated,
            suggest: false,
        })
        .collect();
    let mut seen = HashSet::new();
    for area in &change.areas {
        let name = area.name()?;
        if !seen.insert(name.to_lowercase()) {
            return Err(format!(
                "\"{name}\" is in areas twice. Put its changes together"
            ));
        }
        if removed.iter().any(|r| same_name(r.name(), name)) {
            return Err(format!("\"{name}\" is in both areas and remove_areas"));
        }
        let known = entries.iter_mut().find(|e| same_name(&e.input.name, name));
        let Some(entry) = known else {
            entries.push(Entry {
                input: area.merge(None)?,
                old: None,
                again: true,
                moved: false,
                keeps_share: false,
                suggest: true,
            });
            continue;
        };
        let place = |input: &PlanArea| {
            let label = input
                .picture
                .as_deref()
                .filter(|_| !input.outlines.is_empty() || input.places.is_some());
            label.and_then(|l| pictures.find(l))
        };
        let before = place(&entry.input);
        entry.input = area.merge(Some(&entry.input))?;
        let after = place(&entry.input);
        entry.again |= area.needs_plan();
        entry.moved = before.is_some() && after.is_some() && before != after;
        entry.keeps_share &= !area.0.contains_key("share");
        entry.suggest = area.0.contains_key("steps");
        if entry.moved && !area.sets("outlines") && !area.sets("places") {
            return Err(format!(
                "{name}: its outlines belong to the picture \"{}\". Give outlines or places for the new picture too",
                before.map_or("", |p| pictures.list[p].label.as_str())
            ));
        }
    }
    entries.retain(|e| !removed.iter().any(|r| r.name() == e.input.name));
    Ok(entries)
}

/// All names change at once, so two areas can swap theirs.
fn rename(
    project: &Project,
    entries: &mut [Entry<'_>],
    wanted: &[AreaRename],
) -> Result<Vec<(String, String)>, String> {
    let mut renamed: Vec<(usize, String, String)> = Vec::new();
    for AreaRename { name, new_name } in wanted {
        let new = new_name.trim();
        if new.is_empty() {
            return Err(format!("the new name of \"{name}\" is empty"));
        }
        let old = project.areas[project.area(name)?].name();
        let is_it = |e: &Entry| e.old.is_some_and(|o| o.name() == old);
        let Some(index) = entries.iter().position(is_it) else {
            return Err(format!(
                "\"{name}\" is in both rename_areas and remove_areas"
            ));
        };
        if renamed.iter().any(|(i, ..)| *i == index) {
            return Err(format!("\"{name}\" is in rename_areas twice"));
        }
        renamed.push((index, old.to_owned(), new.to_owned()));
    }
    for (index, _, new) in &renamed {
        entries[*index].input.name.clone_from(new);
    }
    Ok(renamed
        .into_iter()
        .map(|(_, old, new)| (old, new))
        .collect())
}

impl Entry<'_> {
    /// The saved area, if it still has the same place and surface and nobody chose its steps. Then
    /// it keeps the steps it has, so that a new paint does not change how it looks.
    fn same_place(&self, paints: &[ResolvedPaint]) -> Option<&ProjectArea> {
        let old = self
            .old
            .filter(|_| !self.suggest && self.input.steps.is_none())?;
        let (new, before) = (&self.input, &old.input);
        let same = new.outlines == before.outlines
            && new.picture == before.picture
            && new.surface == before.surface
            && new.share == before.share;
        // A paint that shines by itself needs other steps than a colour.
        let paint = new.paint.as_ref().map(|p| find_paint(paints, p));
        let is_special = paint.is_some_and(|p| p.is_ok_and(|p| !p.mixable));
        let was_special = old.steps.iter().any(|s| s.paint.is_some());
        (same && is_special == was_special).then_some(old)
    }

    /// The input with all steps that it is to get.
    fn wanted(&self, paints: &[ResolvedPaint]) -> PlanArea {
        let mut input = self.input.clone();
        if let Some(old) = self.same_place(paints) {
            let has = |step: &Step| {
                let given = input.colours.of(*step).is_some();
                given || old.not_visible.contains(step) || old.steps.iter().any(|s| s.step == *step)
            };
            let steps = Step::ALL.into_iter().filter(has).collect();
            input.steps = Some(steps);
        }
        input
    }

    fn mark_optional(&self, paints: &[ResolvedPaint], new: &mut ProjectArea) {
        for old in self.same_place(paints).iter().flat_map(|old| &old.steps) {
            let step = new.steps.iter_mut().find(|s| s.step == old.step);
            step.into_iter().for_each(|s| s.optional = old.optional);
        }
    }

    /// The places belong to the picture of the area.
    fn leave_out(&self) -> LeaveOut {
        let stays = !self.moved && !self.input.outlines.is_empty();
        let old = self.old.filter(|_| stays);
        old.map(|o| o.leave_out.clone()).unwrap_or_default()
    }

    fn saved_share(&self) -> Option<SavedShare> {
        let old = self.old.filter(|_| self.keeps_share)?;
        Some(SavedShare {
            value: old.share,
            keep: self.moved,
        })
    }
}

fn sort(entries: &mut [Entry<'_>], order: &[String]) -> Result<(), String> {
    if order.is_empty() {
        return Ok(());
    }
    let place = |name: &str| order.iter().position(|o| same_name(o, name));
    let all = entries.iter().all(|e| place(&e.input.name).is_some());
    if !all || order.len() != entries.len() {
        let names: Vec<_> = entries.iter().map(|e| e.input.name.trim()).collect();
        return Err(format!(
            "order must have each area once. The areas are: {}",
            names.join(", ")
        ));
    }
    entries.sort_by_key(|e| place(&e.input.name));
    Ok(())
}

/// Puts done steps, chosen recipes and the note of the old area into the newly planned one.
fn combine<M: PigmentMixer>(
    mixer: &M,
    shelf: &Shelf<'_>,
    old: Option<&ProjectArea>,
    mut new: ProjectArea,
    changes: &mut Vec<StepChange>,
) -> ProjectArea {
    let mut planned = std::mem::take(&mut new.steps);
    new.note = old.and_then(|o| o.note.clone());
    let of = Owner::Area(new.name().to_owned());
    for step in Step::ALL {
        let old = old.and_then(|o| o.steps.iter().find(|s| s.step == step));
        let position = planned.iter().position(|s| s.step == step);
        let pair = (old, position.map(|i| planned.remove(i)));
        let after = combine_step(mixer, shelf, &of, pair, false, changes);
        new.steps.extend(after);
    }
    new
}

/// The step as it is from now on, from what it was and how it was planned again. A done one stays
/// unless `lose_done`.
fn combine_step<M: PigmentMixer>(
    mixer: &M,
    shelf: &Shelf<'_>,
    of: &Owner,
    (old, mut after): (Option<&ProjectStep>, Option<ProjectStep>),
    lose_done: bool,
    changes: &mut Vec<StepChange>,
) -> Option<ProjectStep> {
    let step = old.or(after.as_ref())?.step;
    let mut choice_dropped = false;
    let offer = after.as_ref().and_then(Declined::of);
    let declined = old.and_then(|o| o.declined.as_ref()).zip(offer.as_ref());
    let declined = declined.is_some_and(|(declined, offer)| declined.is_same(offer));
    let kind = match (old, &mut after) {
        (None, None) => return None,
        (Some(old), _) if old.done && !lose_done => {
            after = Some(old.clone());
            ChangeKind::Kept
        }
        (None, Some(_)) => ChangeKind::Added,
        (Some(_), None) => ChangeKind::Removed,
        (Some(old), Some(after)) => {
            let taken = old.suggested_by_user && old.bought(shelf).is_none();
            choice_dropped = (old.is_chosen() && !keep_choice(mixer, shelf, old, after))
                || (taken && !keep_paint(shelf, old, after));
            ChangeKind::Changed
        }
    };
    let mut before = old.cloned();
    if let Some(before) = before.as_mut().filter(|b| !b.done) {
        before.use_bought(shelf);
    }
    let stays = before.as_ref().zip(after.as_ref());
    let stays = stays.is_some_and(|(before, after)| before.looks_like(after));
    if kind != ChangeKind::Changed || !stays {
        let show = |step: &ProjectStep| step.on(&of.to_string(), shelf);
        changes.push(StepChange {
            at: StepAt {
                of: of.clone(),
                step,
            },
            kind,
            before: before.as_ref().map(show),
            after: after.as_ref().map(show),
            choice_dropped,
            declined: declined && kind == ChangeKind::Changed,
        });
    }
    after
}

/// Lets the new step wait for the paint that the user took, if it is for the same colour.
fn keep_paint(shelf: &Shelf<'_>, old: &ProjectStep, new: &mut ProjectStep) -> bool {
    let paint = old.suggested.as_ref().map(|s| shelf.find(s));
    let paint = paint.filter(|p| !p.unavailable && new.paint.is_none() && is_same_colour(old, new));
    let paint = paint.filter(|_| old.partner(shelf).is_none_or(|p| p.owned));
    if let Some(paint) = &paint {
        new.wait_for(paint, &old.suggested_mix(shelf), None);
    }
    paint.is_some()
}

fn is_same_colour(old: &ProjectStep, new: &ProjectStep) -> bool {
    let colours = old.original_colour.as_ref();
    let colours = colours.zip(new.original_colour.as_ref());
    colours.is_some_and(|(a, b)| delta_e(a.lab(), b.lab()) < SAME_COLOUR)
}

/// Gives the new step the recipe that the user chose for the old one, if it is for the same colour.
fn keep_choice<M: PigmentMixer>(
    mixer: &M,
    shelf: &Shelf<'_>,
    old: &ProjectStep,
    new: &mut ProjectStep,
) -> bool {
    let same = is_same_colour(old, new);
    let (true, None, Some(aim), Some(recipe)) = (same, &new.paint, &new.aim, &old.recipe) else {
        return false;
    };
    let mut on = recipe.on(shelf);
    if let Some(today) = predict(mixer, &on.ingredients) {
        on.predicted = today;
    }
    on.delta_e = delta_e(Colour::lab(aim), on.predicted);
    new.choose(&on, recipe.from.unwrap_or_default(), shelf);
    true
}

#[cfg(test)]
mod tests {
    use schemars::SchemaGenerator;

    use super::*;

    #[test]
    fn the_schema_of_a_change_has_all_fields_of_an_area() {
        let schema = AreaChange::json_schema(&mut SchemaGenerator::default());
        let fields = schema.get("properties").and_then(Value::as_object).unwrap();
        let mut names: Vec<_> = fields.keys().map(String::as_str).collect();
        let mut known = FIELDS.to_vec();
        names.sort_unstable();
        known.sort_unstable();
        assert_eq!(names, known);
        for (name, field) in fields.iter().filter(|(name, _)| *name != "name") {
            assert!(field.to_string().contains("null"), "{name}: {field}");
        }
    }
}
