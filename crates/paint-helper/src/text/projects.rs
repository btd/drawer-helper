//! Texts about saved projects.

use paint_core::{
    advice::{Advice, Wanted},
    catalogue::ResolvedPaint,
    edit::Did,
    effects::{Effect, HowMuch},
    plan::{
        EffectPlan, NotPlanned, PictureKind, PlanStep, RecipeFrom, SamePicture, Source, Step,
        step_names,
    },
    project::{Marked, Next, Owner, Progress, ShelfChange, StepAt, View},
    projects::{Deleted, Listing, Needing, NeedingStep, ProjectShopping, ProjectWant},
    replacements::{Instead, Replacement, Way, WayKind},
    replan::{ChangeKind, Replanned, StepChange},
    shows::{Lies, Spread},
};

use super::{
    DRY_SWATCH, areas, count, describe, ingredients, plan_notes, plan_step, recipe, take_from_shelf,
};

/// Where effects and highlights of a project are.
pub struct Found {
    pub effects: Vec<Lying>,
    /// Highlights that are not painted everywhere, by area.
    pub highlights: Vec<(String, Vec<(Step, Spread)>)>,
}

/// Where an effect of a project lies.
pub struct Lying {
    pub effect: Effect,
    pub lies: Lies,
    /// Pictures with their number of strokes.
    pub places: Vec<(String, usize)>,
}

const HOW_TO_START: &str = "No projects yet. Plan a miniature from a picture with reference_plan. If the user likes the plan, save it with project_save.";

const HOW_TO_ADD_AREAS: &str = "Look at its pictures, outline the parts of the miniature with the user, and add them with project_replan.";
const HOW_TO_UNDO: &str = "To take this back, use project_undo with this revision.";

fn revision_line(revision: &str) -> String {
    format!("Revision: {revision}")
}

fn progress(progress: Progress, finished: bool, areas: usize) -> String {
    let mut text = match areas {
        0 => "no areas yet".to_owned(),
        _ => format!("{} of {} steps done", progress.done, progress.total),
    };
    if progress.optional_done > 0 {
        text += &format!(", and {}", count(progress.optional_done, "optional step"));
    }
    if finished {
        text += ", finished";
    }
    text
}

fn labels(paints: &[ResolvedPaint]) -> String {
    let labels: Vec<_> = paints.iter().map(ResolvedPaint::label).collect();
    labels.join(", ")
}

fn step_list(steps: &[StepAt]) -> String {
    let steps: Vec<_> = steps.iter().map(ToString::to_string).collect();
    steps.join(", ")
}

/// The paint of a step that is used as it is.
pub fn special_paint(step: &PlanStep) -> Option<&ResolvedPaint> {
    match &step.result.target.wanted {
        Wanted::Paint(paint) if !paint.mixable => Some(paint),
        _ => None,
    }
}

/// What the step is painted with, in one line.
fn painted_with(step: &PlanStep) -> String {
    if let Some(paint) = special_paint(step) {
        return format!("{} as it is", paint.label());
    }
    if let Some(mix) = &step.result.suggested_mix {
        return format!("{} (to buy)", ingredients(&mix.ingredients));
    }
    let bought = step.result.suggested.as_ref();
    match (&step.result.recommended, bought) {
        (_, Some(s)) if step.result.advice == Advice::Buy => {
            format!("{} (to buy)", s.paint.label())
        }
        (Some(r), _) => recipe(r),
        (None, _) => "nothing that comes near".into(),
    }
}

pub fn not_saved(problems: &[NotPlanned]) -> String {
    let problems = problems
        .iter()
        .map(|n| format!("{}: {}", n.name, n.message));
    let problems: Vec<_> = problems.collect();
    format!("{}\nNothing was saved", problems.join("\n"))
}

pub fn same_picture(same: &SamePicture) -> String {
    format!(
        "Picture {} is the same file as {}, so it is kept once under that label",
        same.label, same.kept_as
    )
}

pub fn saved(view: &View, revision: &str, same: &[SamePicture], replaced: bool) -> String {
    let steps = view.plan.areas.iter().map(|a| a.steps.len()).sum();
    let list = &view.plan.shopping_list;
    let paints = |paints: &[paint_core::advice::ListedPaint]| {
        let labels: Vec<_> = paints.iter().map(|l| l.paint.label()).collect();
        labels.join(", ")
    };
    let mut lines = vec![format!("Saved as {}", view.name)];
    let pictures = count(view.pictures.len(), "picture");
    if view.plan.areas.is_empty() {
        lines.push(format!("{pictures}, no areas yet. {HOW_TO_ADD_AREAS}"));
    } else {
        let areas = count(view.plan.areas.len(), "area");
        lines.push(format!("{areas}, {}, {pictures}", count(steps, "step")));
        lines.push(match list.needed.as_slice() {
            [] => "Nothing needs to be bought".into(),
            needed => format!("Still to buy: {}", paints(needed)),
        });
    }
    if !list.optional.is_empty() {
        lines.push(format!("Optional to buy: {}", paints(&list.optional)));
    }
    lines.extend(same.iter().map(same_picture));
    lines.push(revision_line(revision));
    lines.extend(replaced.then(|| HOW_TO_UNDO.to_owned()));
    lines.join("\n")
}

pub fn list(listing: &Listing) -> String {
    let mut parts = Vec::new();
    if listing.projects.is_empty() {
        parts.push(HOW_TO_START.to_owned());
    } else {
        let line = |p: &paint_core::projects::Stored| {
            let project = &p.project;
            let day = project.changed.split('T').next().unwrap_or_default();
            format!(
                "\n- {}: {}, {}, changed {day}",
                project.name,
                progress(project.progress(), project.finished, project.areas.len()),
                count(project.pictures.len(), "picture"),
            )
        };
        let lines: String = listing.projects.iter().map(line).collect();
        parts.push(format!(
            "{}:{lines}",
            count(listing.projects.len(), "project")
        ));
    }
    parts.extend(damaged(&listing.damaged));
    parts.join("\n\n")
}

fn damaged(damaged: &[paint_core::projects::Damaged]) -> Option<String> {
    let line = |d: &paint_core::projects::Damaged| format!("\n- {}: {}", d.file, d.problem);
    let lines: String = damaged.iter().map(line).collect();
    (!damaged.is_empty()).then(|| format!("Cannot be read, and left as they are:{lines}"))
}

fn shelf_change(view: &View, at: &StepAt, change: &ShelfChange) -> String {
    match change {
        ShelfChange::PaintMissing(paints) => {
            format!("{at}: not owned any more: {}", labels(paints))
        }
        ShelfChange::PaintBought(paint) => {
            let step = view.plan.step(at);
            let used = step.is_some_and(|s| s.result.advice == Advice::UseOwned);
            let what = if used {
                "so it is used"
            } else {
                "but the saved recipe stays"
            };
            format!("{at}: you own {} now, {what}", paint.label())
        }
        ShelfChange::ColourMoved(by) => {
            format!(
                "{at}: with what is known about the paints now, its recipe comes out delta E {by:.1} away from the saved colour"
            )
        }
    }
}

fn shelf_changes(view: &View) -> Option<String> {
    let changes = view.shelf_changes.iter();
    let lines: Vec<_> = changes.map(|(at, c)| shelf_change(view, at, c)).collect();
    (!lines.is_empty()).then(|| {
        format!(
            "Changed on the shelf since saving:\n- {}\nThe saved recipes are the same. project_replan with use_shelf and preview shows an update.",
            lines.join("\n- ")
        )
    })
}

/// The next step in one line, or what else can be done.
fn what_is_next(view: &View) -> String {
    match &view.next {
        _ if view.plan.areas.is_empty() => HOW_TO_ADD_AREAS.into(),
        Some(next) => format!("Next: {}", next.at),
        None if !view.only_optional.is_empty() => format!(
            "Only optional steps are open: {}",
            step_list(&view.only_optional)
        ),
        None if view.finished => "All steps are done.".into(),
        None => "All steps are done. If the miniature is finished, mark the project with project_update and finished true.".into(),
    }
}

fn next_step(view: &View, next: &Next) -> String {
    let mut lines = vec![what_is_next(view)];
    if !next.optional_before.is_empty() {
        lines.push(format!(
            "Optional before it: {}",
            step_names(&next.optional_before)
        ));
    }
    let effect = view
        .plan
        .effects
        .iter()
        .find(|e| next.at.of == Owner::Effect(e.effect));
    lines.extend(view.plan.step(&next.at).map(|step| match effect {
        Some(effect) => effect_step(effect, step),
        None => plan_step(step),
    }));
    lines.extend(next.then.as_ref().map(|then| format!("Then: {then}")));
    lines.join("\n")
}

fn state(view: &View) -> String {
    progress(view.progress, view.finished, view.plan.areas.len())
}

fn heading(view: &View, revision: &str) -> String {
    let mut lines = vec![
        format!("{}: {}", view.name, state(view)),
        revision_line(revision),
    ];
    lines.extend(view.note.iter().map(|note| format!("Note: {note}")));
    lines.join("\n")
}

fn effect_step(plan: &EffectPlan, step: &PlanStep) -> String {
    let mut lines = plan_step(step);
    if step.source == Source::Usual
        && let Some(error) = step.original_delta_e
    {
        lines += &format!("\n  Delta E to the usual colour is {error:.1}");
    }
    lines + "\n  How: " + plan.how(step.step)
}

/// What the user should know about an effect.
pub fn effect_notes(plan: &EffectPlan, lies: &Lies) -> Vec<String> {
    let mut notes = Vec::new();
    if lies.hardly_differs {
        notes.push("It hardly differs from the colour below.".to_owned());
    }
    if plan.effect == Effect::Blood && !plan.has_gloss {
        notes.push("It dries matt, because no gloss varnish is owned.".into());
    }
    let has_metal = plan.steps.iter().any(|s| s.step == Step::Metal);
    if plan.effect == Effect::Chips && lies.on_metal && !has_metal {
        notes.push("Without bare metal, because no metallic paint of that colour is owned.".into());
    }
    notes
}

fn effect(plan: &EffectPlan, found: &[Lying]) -> String {
    let how_much = plan.how_much.title().to_lowercase();
    let mut lines = vec![format!("{} (effect, {how_much})", plan.effect.title())];
    if let Some(own) = found.iter().find(|f| f.effect == plan.effect) {
        let pictures = own.places.iter();
        let pictures = pictures.map(|(label, n)| format!("{label} ({})", count(*n, "stroke")));
        let on = match own.lies.on.as_slice() {
            [] => "nothing".to_owned(),
            on => on.join(", "),
        };
        lines.push(format!(
            "Shows on {on}, in {}",
            pictures.collect::<Vec<_>>().join(", ")
        ));
        let skipped = own.lies.skipped.iter();
        let skipped = skipped.map(|(area, reason)| reason.sentence(plan.effect, area));
        let skipped: Vec<_> = skipped.collect();
        if !skipped.is_empty() {
            lines.push(format!("Left out: {}", skipped.join("; ")));
        }
    }
    lines.extend(plan.steps.iter().map(|step| effect_step(plan, step)));
    if let Some(own) = found.iter().find(|f| f.effect == plan.effect) {
        let notes = effect_notes(plan, &own.lies);
        lines.extend(notes.iter().map(|note| format!("Note: {note}")));
    }
    lines.join("\n")
}

fn effect_names(effects: &[Effect]) -> String {
    let names: Vec<_> = effects.iter().map(|e| e.name()).collect();
    names.join(", ")
}

pub fn effect_choices(project: &str, label: &str, suits: &[Effect], used: &[Effect]) -> String {
    let mut text = match suits {
        [] => format!("{project}: no effect suits anything in {label}."),
        suits => format!(
            "{project}: each effect alone in {label}, as if it was on everything that it suits: {}.",
            effect_names(suits)
        ),
    };
    let nowhere: Vec<_> = Effect::ALL
        .into_iter()
        .filter(|e| !suits.contains(e))
        .collect();
    if !suits.is_empty() && !nowhere.is_empty() {
        text += &format!(" Suits nothing here: {}.", effect_names(&nowhere));
    }
    if !used.is_empty() {
        text += &format!(" In use: {}.", effect_names(used));
    }
    text
}

pub fn effect_amounts(project: &str, label: &str, effect: Effect, used: Option<HowMuch>) -> String {
    let used = used.map_or_else(
        || "Not in the project yet".to_owned(),
        |used| format!("In use: {}", used.name()),
    );
    format!(
        "{project}: {} in {label}, a little, some and a lot of it. {used}.",
        effect.name()
    )
}

/// `found` is where its effects lie.
pub fn project(view: &View, found: &Found, revision: &str) -> String {
    let mut parts = vec![heading(view, revision)];
    if view.plan.areas.is_empty() {
        parts.push(what_is_next(view));
        parts.extend(pictures(view));
        return parts.join("\n\n");
    }
    parts.extend(shelf_changes(view));
    parts.push(match &view.next {
        Some(next) => next_step(view, next),
        None => what_is_next(view),
    });
    parts.extend(areas(&view.plan));
    parts.extend(
        view.plan
            .effects
            .iter()
            .map(|plan| effect(plan, &found.effects)),
    );
    let list = &view.plan.shopping_list;
    parts.push(super::shopping(&list.needed, &list.optional));
    parts.push(take_from_shelf(&view.plan));
    parts.extend(pictures(view));
    let mut notes = plan_notes(&view.plan);
    for (area, steps) in &found.highlights {
        let steps = steps.iter();
        notes
            .extend(steps.map(|(step, spread)| format!("{area}: {}", spread_note(*step, *spread))));
    }
    if !notes.is_empty() {
        parts.push(format!("Notes:\n- {}", notes.join("\n- ")));
    }
    parts.push(DRY_SWATCH.into());
    parts.join("\n\n")
}

fn spread_note(step: Step, spread: Spread) -> String {
    let name = step.name();
    match spread {
        Spread::Nowhere => format!(
            "{name} shows nowhere, because leave_out covers the whole area. Give leave_out null for it, or take the step away"
        ),
        _ => format!("{name} is painted only in places"),
    }
}

pub fn next(view: &View, revision: &str) -> String {
    let mut parts = vec![heading(view, revision)];
    let Some(next) = &view.next else {
        parts.push(what_is_next(view));
        return parts.join("\n\n");
    };
    let own = view.shelf_changes.iter().filter(|(at, _)| *at == next.at);
    let own: Vec<_> = own.map(|(at, c)| shelf_change(view, at, c)).collect();
    if !own.is_empty() {
        parts.push(format!("Changed on the shelf: {}", own.join("; ")));
    }
    parts.push(next_step(view, next));
    let mut areas = view.plan.areas.iter();
    let area = areas.find(|a| next.at.of.is_area(&a.name));
    if let Some(note) = area.and_then(|a| a.note.as_ref()) {
        parts.push(format!("Note for {}: {note}", next.at.of));
    }
    let picture = area.and_then(|a| a.picture.as_ref());
    let problem = view
        .pictures
        .iter()
        .find(|p| Some(&p.label) == picture)
        .and_then(|p| p.problem.as_ref());
    parts.extend(problem.map(|p| format!("Its picture cannot be shown: {p}")));
    parts.join("\n\n")
}

fn kind_name(kind: PictureKind) -> &'static str {
    match kind {
        PictureKind::Reference => "reference picture",
        PictureKind::OwnModel => "photo of the user's model",
        PictureKind::Progress => "progress photo",
    }
}

/// What the overview of a project shows.
pub fn overview(
    project: &str,
    areas: usize,
    pictures: &[&str],
    unknown: &[String],
    problems: &[String],
) -> String {
    let colours = match areas {
        1 => "the colours of its 1 area".to_owned(),
        _ => format!("the colours of all {areas} areas together"),
    };
    let place = match pictures {
        [] => ", not in a picture".to_owned(),
        _ => format!(", painted in: {}", pictures.join(", ")),
    };
    let mut text = format!("{project}: {colours}{place}. Screen colours are approximate.");
    if !unknown.is_empty() {
        text += &format!(" The colour is not known: {}.", unknown.join(", "));
    }
    if !problems.is_empty() {
        text += &format!(" Not shown: {}.", problems.join("; "));
    }
    text
}

/// What is painted in a picture, after its name.
pub fn painted(count: usize, effects: &[Effect], unknown: &[String]) -> String {
    let mut text = match count {
        0 => ", with nothing to paint in it: no area here has a colour".to_owned(),
        1 => ", with 1 area in its planned colours".to_owned(),
        _ => format!(", with {count} areas in their planned colours"),
    };
    if !effects.is_empty() {
        text += &format!(", and {}", effect_names(effects));
    }
    text += ". Screen colours are approximate.";
    if !unknown.is_empty() {
        text += &format!(
            " Not painted, because the colour is not known: {}.",
            unknown.join(", ")
        );
    }
    text
}

/// For example `day 1 (progress photo)`.
pub fn picture_name(label: &str, kind: PictureKind) -> String {
    format!("{} ({})", label.trim(), kind_name(kind))
}

fn pictures(view: &View) -> Option<String> {
    let kinds = [
        PictureKind::Reference,
        PictureKind::OwnModel,
        PictureKind::Progress,
    ];
    let line = |kind: PictureKind| {
        let own = view.pictures.iter().filter(|p| p.kind == kind);
        let labels: Vec<_> = own.map(|p| p.label.as_str()).collect();
        let number = match (kind, labels.len()) {
            (_, 0) => return None,
            (PictureKind::OwnModel, n) if n > 1 => format!("{n} photos of the user's model"),
            (kind, n) => count(n, kind_name(kind)),
        };
        Some(format!("- {number}: {}", labels.join(", ")))
    };
    let mut lines: Vec<_> = kinds.into_iter().filter_map(line).collect();
    lines.extend(view.pictures.iter().filter_map(|p| {
        let model = p.model.as_ref()?;
        let hidden = match model.hidden.as_slice() {
            [] => String::new(),
            hidden => format!(", without {}", hidden.join(", ")),
        };
        let side = model.side.name();
        Some(format!(
            "- {} is the {side} of the 3D model in {}{hidden}",
            p.label, model.folder
        ))
    }));
    let problems = view.pictures.iter();
    lines.extend(problems.filter_map(|p| {
        let problem = p.problem.as_ref()?;
        Some(format!("- {} cannot be shown: {problem}", p.label))
    }));
    (!lines.is_empty()).then(|| format!("Pictures:\n{}", lines.join("\n")))
}

/// `project` is the text about the changed project.
pub fn replanned(new: &Replanned, project: &str, preview: bool, keep: bool) -> String {
    let mut parts = vec![changes(new, preview, keep), project.to_owned()];
    parts.extend((!preview).then(|| HOW_TO_UNDO.to_owned()));
    parts.join("\n\n")
}

fn changes(new: &Replanned, preview: bool, keep: bool) -> String {
    let changes = &new.changes;
    let title = if preview {
        "Preview, nothing is saved yet."
    } else {
        "Saved."
    };
    let line = |change: &StepChange| {
        let at = &change.at;
        let side = |step: &Option<PlanStep>| step.as_ref().map(painted_with).unwrap_or_default();
        let (before, after) = (side(&change.before), side(&change.after));
        let mut line = match change.kind {
            ChangeKind::Added => format!("- {at} added: {after}"),
            ChangeKind::Removed => format!("- {at} removed. It was: {before}"),
            ChangeKind::Kept => format!("- {at} stays, because it is done"),
            ChangeKind::Changed => format!("- {at}\n  before: {before}\n  now: {after}"),
        };
        if change.choice_dropped {
            line +=
                "\n  The recipe the user chose is dropped, because the colour is a different one";
        }
        line
    };
    let mut lines = vec![title.to_owned()];
    let renamed = new.renamed.iter();
    lines.extend(renamed.map(|(name, new)| format!("{name} is called {new} now.")));
    let (declined, others): (Vec<_>, Vec<_>) = changes.iter().partition(|c| c.declined);
    if keep {
        lines.push("The recipes stay as they are, instead of these changes:".into());
        lines.extend(changes.iter().map(line));
    } else {
        lines.push(if others.iter().all(|c| c.kind == ChangeKind::Kept) {
            "No recipe changes.".into()
        } else {
            "Changes:".into()
        });
        lines.extend(others.into_iter().map(line));
        if !declined.is_empty() {
            let what = if preview { "would change" } else { "changed" };
            lines.push(format!(
                "Also {what}, although the user kept the recipe instead of the same change before:"
            ));
            lines.extend(declined.into_iter().map(line));
        }
    }
    lines.extend(new.pictures.same.iter().map(same_picture));
    lines.join("\n")
}

/// One thing that a change did, without a full stop.
pub fn did(did: &Did) -> String {
    match did {
        Did::PictureRemoved(label) => format!("Picture {label} removed"),
        Did::PictureChanged {
            former,
            label,
            kind,
        } => format!("Picture {former} changed to {}", picture_name(label, *kind)),
        Did::PictureAdded { label, kind } => {
            format!("Picture {} added", picture_name(label, *kind))
        }
        Did::SamePicture(same) => same_picture(same),
        Did::Recipe { at, step } => format!("Recipe saved for {at}: {}", painted_with(step)),
        Did::Kept { at, kept: true } => format!("Recipe of {at} kept instead of a new one"),
        Did::Kept { at, kept: false } => format!("Recipe of {at} no longer marked as kept"),
        Did::Marked { steps, done } => marked(steps, *done),
        Did::Note { area, removed } => {
            let place = area.as_deref().unwrap_or("the project");
            let what = if *removed {
                "removed from"
            } else {
                "saved for"
            };
            format!("Note {what} {place}")
        }
        Did::Renamed(name) => format!("Renamed to {name}"),
        Did::Finished(true) => "Finished".into(),
        Did::Finished(false) => "Not finished".into(),
        Did::AreaAdded(name) => format!("Area {name} added"),
        Did::AreaRemoved(name) => format!("Area {name} removed"),
        Did::AreaChanged(name) => format!("Area {name} changed"),
        Did::AreaRenamed { former, name } => format!("Area {former} renamed to {name}"),
        Did::EffectAdded(effect) => format!("Effect {} added", effect.name()),
        Did::EffectRemoved(effect) => format!("Effect {} removed", effect.name()),
        Did::EffectChanged(effect) => format!("Effect {} changed", effect.name()),
        Did::OrderChanged => "Order of the areas changed".into(),
    }
}

fn marked(marked: &[Marked], done: bool) -> String {
    let steps: Vec<_> = marked.iter().map(|m| m.at.clone()).collect();
    let what = if done { "Done" } else { "Not done" };
    format!("{what}: {}", step_list(&steps))
}

pub fn updated(view: &View, revision: &str, changes: &[String], not_owned: &[&Marked]) -> String {
    let mut lines = vec![format!("{}: {}", view.name, changes.join(". "))];
    lines.extend(not_owned.iter().map(|m| {
        format!(
            "{} uses paints that are not on the shelf: {}. If the user has them, add them with shelf_add",
            m.at,
            labels(&m.not_owned)
        )
    }));
    lines.push(format!("{}. {}", state(view), what_is_next(view)));
    lines.push(revision_line(revision));
    lines.push(HOW_TO_UNDO.into());
    lines.join("\n")
}

pub fn shopping(list: &ProjectShopping) -> String {
    let mut parts = Vec::new();
    let line = |want: &ProjectWant| {
        let mut projects: Vec<(&str, Vec<String>)> = Vec::new();
        for (project, at) in &want.needed_for {
            match projects.iter_mut().find(|(name, _)| name == project) {
                Some((_, steps)) => steps.push(at.to_string()),
                None => projects.push((project, vec![at.to_string()])),
            }
        }
        let reasons = projects.iter();
        let reasons: Vec<_> = reasons
            .map(|(name, steps)| format!("{name} ({})", steps.join(", ")))
            .collect();
        let gone = if want.paint.unavailable {
            ", which the user cannot get"
        } else {
            ""
        };
        format!(
            "\n- {}{gone} for {}",
            want.paint.label(),
            reasons.join(", ")
        )
    };
    let lines = |wants: &[ProjectWant]| match wants {
        [] => "\n- none".to_owned(),
        wants => wants.iter().map(line).collect(),
    };
    parts.push(if list.projects == 0 && list.not_read.is_empty() {
        "No unfinished projects, so nothing to buy. project_list shows all projects.".into()
    } else if list.needed.is_empty() && list.optional.is_empty() {
        format!(
            "Nothing needs to be bought for {}.",
            count(list.projects, "project")
        )
    } else {
        format!(
            "Shopping list for {} (not owned)\nNeeded:{}\nOptional:{}",
            count(list.projects, "project"),
            lines(&list.needed),
            lines(&list.optional)
        )
    });
    parts.extend(damaged(&list.not_read));
    parts.join("\n\n")
}

/// The ways to do without a paint. `compared` are the steps whose colours count.
pub fn replacements(found: &Replacement, needing: &Needing, compared: &[NeedingStep]) -> String {
    let paint = &found.paint;
    let name = |s: &NeedingStep| format!("{} {}", s.project, s.at);
    let mut lines = vec![format!("Without {}", describe(paint))];
    if paint.owned {
        lines.push("It is on the shelf, so nothing has to be replaced.".into());
    }
    if needing.steps.is_empty() {
        lines.push("No open step needs it, so this compares with its own colour.".into());
    } else {
        let steps: Vec<_> = needing.steps.iter().map(name).collect();
        let number = count(steps.len(), "open step");
        lines.push(format!("{number} without it: {}", steps.join(", ")));
    }
    let way = |way: &Way| {
        let what = match &way.instead {
            Instead::Paint(paint) => {
                let owned = if paint.owned { "owned" } else { "not owned" };
                format!("{}, {owned}", paint.label())
            }
            Instead::Mix(recipes) if compared.is_empty() => {
                let recipes: Vec<_> = recipes.iter().map(recipe).collect();
                recipes.join("; ")
            }
            Instead::Mix(recipes) => {
                let all = compared.iter().zip(recipes);
                let all = all.map(|(s, r)| format!("\n  - {}: {}", name(s), recipe(r)));
                all.collect()
            }
        };
        let Some(furthest) = &way.furthest else {
            return format!("{what}. Same type and name, without a colour to compare");
        };
        let step = compared.get(furthest.index).filter(|_| compared.len() > 1);
        let step = step.map_or_else(String::new, |s| format!(", most in {}", name(s)));
        let difference = furthest.difference().map_or_else(
            || "Looks the same".into(),
            |d| format!("The result is {d}{step}"),
        );
        let end = if what.starts_with('\n') { "\n  " } else { ". " };
        let mixed = way.mixed.iter().map(|(index, mix)| {
            let step = name(&compared[*index]);
            format!("\n  - {step} is mixed from owned paints: {}", recipe(mix))
        });
        let mixed: String = mixed.collect();
        format!(
            "{what}{end}{difference}, delta E {:.1}{mixed}",
            furthest.delta_e
        )
    };
    if found.ways.is_empty() {
        lines.push("Nothing comes near it.".into());
    }
    lines.extend(found.ways.iter().map(|own| {
        let title = own.title(paint);
        format!("- {title} ({}): {}", own.kind.name(), way(own))
    }));
    let far = found.far_mix.as_ref();
    lines.extend(far.map(|own| format!("The best own mix is too far away: {}", way(own))));
    if !found.ways.is_empty() && !needing.steps.is_empty() {
        lines.push("To take one, use project_update with replace for each project:".into());
        let projects = needing.projects.iter();
        lines.extend(projects.map(|p| format!("- {}, revision {}", p.name, p.revision)));
    }
    lines.extend(damaged(&needing.not_read));
    lines.join("\n")
}

pub fn no_such_way(found: &Replacement, wanted: WayKind) -> String {
    let ways: Vec<_> = found.ways.iter().map(|w| w.kind.name()).collect();
    let others = if ways.is_empty() {
        "No other way comes near it either".into()
    } else {
        format!("There is: {}", ways.join(", "))
    };
    let paint = found.paint.label();
    format!("nothing of {} comes near {paint}. {others}", wanted.name())
}

pub fn deleted(deleted: &Deleted) -> String {
    let mut text = format!(
        "Deleted {} with {}.",
        deleted.name,
        count(deleted.pictures, "picture")
    );
    if !deleted.left.is_empty() {
        text += &format!(
            " These files were not put there by the program, so they are still there:\n- {}",
            deleted.left.join("\n- ")
        );
    }
    text
}

/// What to call the recipe of a step.
pub(super) fn recipe_label(step: &PlanStep) -> String {
    let result = &step.result;
    match step.recipe_from {
        RecipeFrom::Tool => result.labels().swap_remove(0),
        RecipeFrom::Alternative if result.best_in().first().is_some_and(|b| !b.is_empty()) => {
            format!("Chosen, {}", result.labels()[0].to_lowercase())
        }
        RecipeFrom::Alternative => "Chosen".into(),
        RecipeFrom::Own => "Your recipe".into(),
    }
}
