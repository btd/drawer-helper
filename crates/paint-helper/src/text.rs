//! Readable answers. The text alone is enough to mix a recipe.

pub mod models;
pub mod projects;

use std::{collections::HashSet, path::Path};

use paint_core::{
    advice::{
        Advice, Confidence, Ingredient, ListedPaint, Recipe, Report, TargetResult, Wanted,
        drops_of, in_drops, is_measured,
    },
    catalogue::{ColourUsed, PaintRef, ProductType, ResolvedPaint},
    colour::{Difference, delta_e, difference, screen_hex},
    highlights::{Reason, Suggestion},
    learning::{Fit, Learned, Strength},
    measure::{Measurement, Outcome, Tile, TileWarning},
    mix::{Compared, Mix},
    places::Placed,
    plan::{AreaPlan, PaintPlan, PlanStep, PlanWarning, Size, Source, Step, Surface, step_names},
    point::PointPicture,
    projects::{ProjectMix, ProjectWant},
    sheet::{
        SwatchSheet,
        found::{BoxState, FoundBox},
    },
    shelf::{AddOutcome, Change, Updated},
    solver::NEAR_LIMIT,
    swatches::{MixReading, PaintId, PaintReadings, Photo, RemovedReadings, Restored, SavedPhoto},
};

const DRY_SWATCH: &str = "Check a dry swatch under your working light before painting the model.";
const HOW_TO_ADD: &str = "Add paints with shelf_add, for example {\"paints\": [{\"vendor\": \"Vallejo\", \"code\": \"72.021\"}]}.";

fn join(values: &[impl ToString], between: &str) -> String {
    let texts: Vec<_> = values.iter().map(ToString::to_string).collect();
    texts.join(between)
}

fn used(paint: &ResolvedPaint) -> &'static str {
    match paint.colour_used {
        Some(ColourUsed::Measured) => "measured colour",
        Some(ColourUsed::Photo) if paint.rough => "rough colour",
        Some(ColourUsed::Photo) => "photo colour",
        Some(ColourUsed::Estimated) => "estimated colour",
        Some(ColourUsed::Chart) => "chart colour",
        None => "no colour value",
    }
}

fn catalogue(paint: &ResolvedPaint) -> &'static str {
    match paint.estimated_colour {
        Some(_) => "estimated",
        None => "chart",
    }
}

fn describe(paint: &ResolvedPaint) -> String {
    let colour = |c: &Option<_>| match c {
        Some(c) => serde_json::to_string(c)
            .unwrap_or_default()
            .replace('"', ""),
        None => "none".into(),
    };
    let mut parts = vec![paint.product_type.name().to_owned()];
    parts.extend(paint.range.clone());
    parts.push(if paint.owned { "owned" } else { "not owned" }.into());
    if paint.discontinued {
        parts.push("discontinued".into());
    }
    if paint.unavailable {
        parts.push("the user cannot get it".into());
    }
    if !paint.in_use {
        parts.push("of a type the user does not use".into());
    }
    if !paint.mixable {
        parts.push("cannot be mixed".into());
    }
    if let Some(estimated) = &paint.estimated_colour {
        let mut estimate = format!("estimated {}", screen_hex(estimated.lab()));
        if let Some(from) = &paint.estimated_from {
            estimate += &format!(" from {from}");
        }
        if paint.colour_used == Some(ColourUsed::Estimated) {
            estimate += " (used)";
        }
        parts.push(estimate);
    }
    parts.push(format!("chart {}", colour(&paint.chart_colour)));
    if paint.colour_used == Some(ColourUsed::Photo) {
        parts.push(format!(
            "{} {} from {} (used)",
            used(paint),
            hex(paint),
            count(paint.photos, "photo")
        ));
    } else if paint.measured_colour.is_some() {
        parts.push(format!(
            "measured {} (used)",
            colour(&paint.measured_colour)
        ));
    }
    format!("{}: {}", paint.label(), parts.join(", "))
}

fn hex(paint: &ResolvedPaint) -> String {
    paint.lab().map_or("no colour".into(), screen_hex)
}

fn count(number: usize, thing: &str) -> String {
    let end = match (number, thing.ends_with('x')) {
        (1, _) => "",
        (_, true) => "es",
        (_, false) => "s",
    };
    format!("{number} {thing}{end}")
}

fn list(paints: &[impl std::borrow::Borrow<ResolvedPaint>]) -> String {
    let lines: Vec<_> = paints
        .iter()
        .map(|p| format!("- {}", describe(p.borrow())))
        .collect();
    lines.join("\n")
}

fn names(kinds: &[ProductType]) -> String {
    let names: Vec<_> = kinds.iter().map(|k| k.name()).collect();
    names.join(", ")
}

pub fn kinds(kinds: &[(ProductType, bool, usize)]) -> String {
    let lines = kinds.iter().map(|(kind, used, owned)| {
        let used = if *used { "used" } else { "not used" };
        format!("- {}: {used}, {owned} owned", kind.name())
    });
    let lines: Vec<_> = lines.collect();
    format!("Types of paint:\n{}", lines.join("\n"))
}

pub fn search(query: &str, shown: &[&ResolvedPaint], total: usize, left_out: usize) -> String {
    let more = format!(
        "{left_out} more of types that the user does not use. all_kinds shows them, shelf_kinds changes what is used."
    );
    if total == 0 && left_out > 0 {
        return format!("No paint that the user would use matches \"{query}\". {more}");
    }
    if total == 0 {
        return format!(
            "No paint matches \"{query}\". Try fewer words or the article code. A paint that is not in the catalogue can be added with shelf_add and details."
        );
    }
    let mut text = format!("{total} found:\n{}", list(shown));
    if shown.len() < total {
        text += &format!("\n{} more. Raise limit or add words.", total - shown.len());
    }
    if left_out > 0 {
        text += &format!("\n{more}");
    }
    text
}

pub fn shelf(
    owned: &[&ResolvedPaint],
    mixable: usize,
    unavailable: &[&ResolvedPaint],
    off: &[ProductType],
) -> String {
    let mut text = if owned.is_empty() {
        format!("No paints on the shelf yet. {HOW_TO_ADD}")
    } else {
        format!(
            "{} paints owned, {mixable} can be mixed:\n{}",
            owned.len(),
            list(owned)
        )
    };
    if !unavailable.is_empty() {
        text += &format!(
            "\nNot owned, and the user cannot get them:\n{}",
            list(unavailable)
        );
    }
    if !off.is_empty() {
        text += &format!("\nTypes the user does not use: {}", names(off));
    }
    text
}

pub fn added(wanted: &PaintRef, outcome: &AddOutcome) -> String {
    match outcome {
        AddOutcome::Added { paint } => format!("Added: {}", describe(paint)),
        AddOutcome::AlreadyOwned { paint } => format!("Already owned: {}", describe(paint)),
        AddOutcome::Ambiguous { matches } => format!(
            "Not added: \"{wanted}\" matches {} paints. Give the code of one:\n{}",
            matches.len(),
            list(matches)
        ),
        AddOutcome::Unknown { missing, closest } if missing.is_empty() => format!(
            "Not added: \"{wanted}\" does not fit together. The code belongs to:\n{}",
            list(closest)
        ),
        AddOutcome::Unknown { missing, closest } => {
            let mut text = format!(
                "Not added: \"{wanted}\" is not in the catalogue. To add it anyway, also give: {}.",
                join(missing, ", ")
            );
            if !closest.is_empty() {
                text += &format!(" Closest paints:\n{}", list(closest));
            }
            text
        }
    }
}

pub fn updated(updated: &Updated) -> String {
    let mut text = format!(
        "Before: {}\nAfter: {}",
        describe(&updated.before),
        describe(&updated.after)
    );
    if updated.also_changed > 0 {
        text += &format!(
            "\n{} changed, because this one is a reference in their photos.",
            count(updated.also_changed, "other paint")
        );
    }
    text
}

fn left_out(without_colour: &[ResolvedPaint]) -> Vec<String> {
    let note = |p: &ResolvedPaint| format!("{} left out: no colour value", p.label());
    without_colour.iter().map(note).collect()
}

pub fn notes(report: &Report) -> Vec<String> {
    let mut notes = left_out(&report.without_colour);
    let needs_mixing = report.results.iter().any(|r| r.verdict.is_some());
    if report.mixable_count == 0 && needs_mixing && !report.not_mixable.is_empty() {
        let mut types: Vec<_> = report
            .not_mixable
            .iter()
            .map(|p| p.product_type.name())
            .collect();
        types.sort_unstable();
        types.dedup();
        notes.push(format!(
            "No owned paint can be mixed. Left out product types: {}",
            types.join(", ")
        ));
    }
    notes
}

/// Names the areas that were outlined from places.
pub fn with_placed(text: String, placed: &[Placed]) -> String {
    if placed.is_empty() {
        return text;
    }
    let line = |own: &Placed| {
        format!(
            "- {} in {}: {} with {}",
            own.name,
            own.picture,
            count(own.outlines, "outline"),
            count(own.corners, "corner"),
        )
    };
    let lines: Vec<String> = placed.iter().map(line).collect();
    format!(
        "{text}\n\nOutlined from places. Look at the picture to see whether each fits:\n{}",
        lines.join("\n")
    )
}

/// Adds the colours that were read from pictures.
pub fn with_points(text: String, pictures: &[PointPicture]) -> String {
    let lines = pictures.iter().flat_map(|picture| {
        picture.points.iter().map(|point| {
            let [x, y] = point.at;
            let hex = screen_hex(point.colour);
            format!("- {}: {hex} at [{x}, {y}] of {}", point.name, picture.label)
        })
    });
    let lines: Vec<String> = lines.collect();
    if lines.is_empty() {
        return text;
    }
    format!(
        "{text}\n\nColours read from pictures, marked in the last image of each picture:\n{}",
        lines.join("\n")
    )
}

/// What the images of highlights to choose from show.
pub fn with_highlights(text: String, areas: &[String]) -> String {
    if areas.is_empty() {
        return text;
    }
    format!(
        "{text}\n\nThe last {}:\n- {}",
        match areas.len() {
            1 => "image shows highlights to choose from".to_owned(),
            n => format!("{n} images show highlights to choose from"),
        },
        areas.join("\n- ")
    )
}

/// An area with each highlight.
pub fn highlights(area: &AreaPlan, suggestion: &Suggestion, not_visible: &[Step]) -> String {
    let in_use = match area.chosen().as_slice() {
        [] => "none in use".to_owned(),
        steps => format!("in use: {}", step_names(steps)),
    };
    let mut text = format!(
        "{} with a shadow, with layers, with dry brush and with edges, {in_use}. {}.",
        area.name,
        why(suggestion)
    );
    if !not_visible.is_empty() {
        text += &format!(
            " Will not show on this colour: {}.",
            step_names(not_visible)
        );
    }
    text + " They can be combined."
}

pub fn report(
    report: &Report,
    errors: &[(String, String)],
    notes: &[String],
    several: bool,
) -> String {
    let mut parts = Vec::new();
    let needs_mixing = report.results.iter().any(|r| r.verdict.is_some());
    if report.mixable_count == 0
        && report.not_mixable.is_empty()
        && report.without_colour.is_empty()
        && needs_mixing
    {
        parts.push(format!("No paints on the shelf yet. {HOW_TO_ADD}"));
    }
    if several {
        parts.push(shopping(
            &report.shopping_list.needed,
            &report.shopping_list.optional,
        ));
    }
    parts.extend(report.results.iter().map(target));
    if !errors.is_empty() {
        let lines: Vec<_> = errors
            .iter()
            .map(|(name, e)| format!("- {name}: {e}"))
            .collect();
        parts.push(format!("Not answered:\n{}", lines.join("\n")));
    }
    if !notes.is_empty() {
        parts.push(format!("Notes:\n- {}", notes.join("\n- ")));
    }
    if report.results.iter().any(|r| r.recommended.is_some()) {
        parts.push(DRY_SWATCH.into());
    }
    parts.join("\n\n")
}

fn shopping(needed: &[ListedPaint], optional: &[ListedPaint]) -> String {
    if needed.is_empty() && optional.is_empty() {
        return "Shopping list: nothing needs to be bought.".into();
    }
    let lines = |paints: &[ListedPaint]| {
        if paints.is_empty() {
            return "\n- none".to_owned();
        }
        paints
            .iter()
            .map(|l| format!("\n- {} for {}", l.paint.label(), l.targets.join(", ")))
            .collect()
    };
    format!(
        "Shopping list (not owned)\nNeeded:{}\nOptional:{}",
        lines(needed),
        lines(optional)
    )
}

fn target(result: &TargetResult) -> String {
    let suggested = result
        .suggested
        .as_ref()
        .map(|s| format!("{} (not owned, delta E {:.1})", s.paint.label(), s.delta_e))
        .unwrap_or_default();
    let advice = match (result.advice, result.recommended.is_some()) {
        (Advice::Buy | Advice::NotReachable, true) if result.is_far() => not_close(result),
        (Advice::Mix, _) => "Mix it. The match is close.".into(),
        (Advice::UsableMix, _) if result.suggested.is_some() => {
            format!("The mix is usable. Closer, if you want to buy: {suggested}.")
        }
        (Advice::UsableMix, _) => "The mix is usable. No paint to buy is clearly closer.".into(),
        (Advice::Buy, _) if result.verdict.is_none() => format!(
            "It cannot be mixed. Buy {} (not owned).",
            result
                .suggested
                .as_ref()
                .map(|s| s.paint.label())
                .unwrap_or_default()
        ),
        (Advice::Buy, _) => format!("Nothing to mix it from. Buy {suggested}."),
        (Advice::NotReachable, _) => not_close(result),
        (Advice::UseOwned, _) => "It cannot be mixed, but you own it. Use it as it is.".into(),
        (Advice::Discontinued, _) => {
            "It cannot be mixed, you do not own it, and it is discontinued.".into()
        }
    };
    let mut lines = vec![format!("{}: {advice}", result.target.name)];
    if let Some(closest) = &result.closest {
        lines.push(format!(
            "The closest is {} (not owned, delta E {:.1}), but the paint above also covers other targets.",
            closest.paint.label(),
            closest.delta_e
        ));
    }
    if let Some(r) = &result.recommended {
        let label = result.labels().swap_remove(0);
        lines.push(offered(result, &label, r));
    }
    if let Some(difference) = result.difference.as_ref().filter(|_| !result.is_far()) {
        lines.push(format!("The mix is {difference} than the target."));
    }
    lines.extend(alternatives(result));
    if result.verdict.is_some()
        && result.suggested.is_some()
        && result.confidence == Some(Confidence::Estimated)
    {
        lines.push(
            "Based on chart or photo colours. Compare the pot or a swatch before buying.".into(),
        );
    }
    lines.join("\n")
}

/// For a colour that no owned recipe is near: what to buy, if anything gets closer.
fn not_close(result: &TargetResult) -> String {
    let paint = |recipe: &Recipe| match recipe.ingredients.as_slice() {
        [only] => format!("{} ({}, not owned)", only.paint.label(), used(&only.paint)),
        all => ingredients(all),
    };
    let taken = result.taken().filter(|_| result.advice == Advice::Buy);
    let mut text = "Nothing owned is close".to_owned();
    if let Some(taken) = taken.map(|index| &result.closer[index]) {
        let is_match = taken.ingredients.len() == 1 && taken.delta_e <= NEAR_LIMIT;
        let how = if is_match {
            "Buy a match:"
        } else {
            "Waits for"
        };
        text += &format!(". {how} {}", paint(taken));
    } else if result.closer.is_empty() {
        return text + ", and no paint to buy gets closer.";
    }
    let others = result.closer.iter().enumerate();
    let others = others.filter(|(index, _)| Some(*index) != taken);
    let others: Vec<_> = others.map(|(_, recipe)| paint(recipe)).collect();
    if !others.is_empty() {
        text += &format!(". Closer, but no match: {}", others.join(" or "));
    }
    text + "."
}

fn offered(result: &TargetResult, label: &str, offered: &Recipe) -> String {
    let series = result.series_to_name(offered);
    let series = series.map_or_else(String::new, |s| format!(", {s}"));
    let far = result.target.lab().filter(|_| result.is_far());
    let far = far.map(|wanted| format!(", {} than wanted", difference(wanted, offered.predicted)));
    let far = far.unwrap_or_default();
    format!("{label}{series}: {}{far}", recipe(offered))
}

fn alternatives(result: &TargetResult) -> impl Iterator<Item = String> {
    let all = result
        .alternatives
        .iter()
        .zip(result.labels().into_iter().skip(1));
    all.map(|(r, label)| offered(result, &label, r))
}

fn recipe(recipe: &Recipe) -> String {
    format!(
        "{} = {}{}, delta E {:.1}",
        ingredients(&recipe.ingredients),
        screen_hex(recipe.predicted),
        measured_mark(&recipe.ingredients),
        recipe.delta_e
    )
}

fn measured_mark(ingredients: &[Ingredient]) -> &'static str {
    match is_measured(ingredients) {
        true => " (measured mix)",
        false => "",
    }
}

fn ingredients(ingredients: &[Ingredient]) -> String {
    let parts: Vec<_> = ingredients
        .iter()
        .map(|i| {
            let owned = if i.paint.owned { "" } else { ", not owned" };
            let paint = format!("{} ({}{owned})", i.paint.label(), used(&i.paint));
            drops_of(i.drops.into(), &paint)
        })
        .collect();
    parts.join(" + ")
}

pub fn mix(mix: &Mix, wanted: Option<&str>) -> String {
    let compared = |compared: &Option<Compared>| {
        let Some(c) = compared else {
            return String::new();
        };
        let how = match &c.difference {
            None => "close".into(),
            Some(difference) => format!("{difference} than wanted"),
        };
        format!(", delta E {:.1}, {how}", c.delta_e)
    };
    let mut lines = Vec::new();
    if let Some((name, colour)) = wanted.zip(mix.wanted) {
        let hex = screen_hex(colour);
        lines.push(if name == hex {
            format!("Wanted: {hex}")
        } else {
            format!("Wanted: {name}, {hex}")
        });
    }
    lines.push(format!(
        "{} = {}{}{}",
        ingredients(&mix.ingredients),
        screen_hex(mix.predicted),
        measured_mark(&mix.ingredients),
        compared(&mix.compared)
    ));
    if let Some(fewer) = mix.with_fewer_drops() {
        lines.push(format!(
            "The same mix with fewer drops: {}",
            ingredients(&fewer)
        ));
    }
    if mix.one_more.is_empty() {
        lines.push("A mix has at most 6 drops, so no drop can be added.".into());
    } else {
        lines.push("With one more drop of:".into());
    }
    lines.extend(mix.one_more.iter().map(|more| {
        format!(
            "- {}: {}{}",
            more.paint.label(),
            screen_hex(more.predicted),
            compared(&more.compared)
        )
    }));
    lines.push(DRY_SWATCH.into());
    lines.join("\n")
}

// Plans

pub fn plan(plan: &PaintPlan) -> String {
    let mut parts = Vec::new();
    if plan.mixable_count == 0 {
        parts.push(format!(
            "No paints on the shelf that can be mixed. {HOW_TO_ADD}"
        ));
    }
    parts.push(shopping(
        &plan.shopping_list.needed,
        &plan.shopping_list.optional,
    ));
    parts.push(take_from_shelf(plan));
    parts.extend(areas(plan));
    let same = plan.same_pictures.iter().map(projects::same_picture);
    let notes: Vec<_> = plan_notes(plan).into_iter().chain(same).collect();
    if !notes.is_empty() {
        parts.push(format!("Notes:\n- {}", notes.join("\n- ")));
    }
    parts.push(DRY_SWATCH.into());
    parts.join("\n\n")
}

fn plan_notes(plan: &PaintPlan) -> Vec<String> {
    let mut notes: Vec<String> = plan
        .alike
        .iter()
        .map(|names| {
            format!(
                "Hard to tell apart, because their base colours are almost equally light: {}",
                names.join(", ")
            )
        })
        .collect();
    let not_planned = plan.not_planned.iter();
    notes.extend(not_planned.map(|n| format!("Not planned: {}, {}", n.name, n.message)));
    let mut steps = plan.areas.iter().flat_map(|a| &a.steps);
    if steps.any(|s| s.source == Source::Measured) {
        notes.push(
            "The light in the picture is part of the measured colours. They are a starting point, not a target to match exactly".into(),
        );
    }
    if measured_in(plan).len() > 1 {
        notes.push(
            "The pictures can have different light, so contrast between areas from different pictures is less certain".into(),
        );
    }
    notes.extend(left_out(&plan.without_colour));
    notes
}

fn take_from_shelf(plan: &PaintPlan) -> String {
    let labels = |paints: &[ResolvedPaint]| {
        let labels: Vec<_> = paints.iter().map(ResolvedPaint::label).collect();
        labels.join(", ")
    };
    let take = &plan.take_from_shelf;
    let mut text = match take.needed.len() {
        0 => "Take from the shelf: nothing".to_owned(),
        number => format!(
            "Take from the shelf ({}): {}",
            count(number, "paint"),
            labels(&take.needed)
        ),
    };
    if !take.optional.is_empty() {
        text += &format!(
            "\nOnly for optional steps ({}): {}",
            count(take.optional.len(), "paint"),
            labels(&take.optional)
        );
    }
    text
}

/// Names the picture of each area only if there are several.
fn areas(plan: &PaintPlan) -> impl Iterator<Item = String> {
    let several = measured_in(plan).len() > 1;
    plan.areas.iter().map(move |a| area(a, several))
}

fn measured_in(plan: &PaintPlan) -> HashSet<&str> {
    let pictures = plan.areas.iter().filter_map(|a| a.picture.as_deref());
    pictures.collect()
}

/// Which highlights it has and why.
fn highlight_names(steps: &[Step]) -> String {
    if steps.is_empty() {
        return "one colour".to_owned();
    }
    let names = steps.iter().map(|step| match step {
        Step::DryBrush => "dry brush",
        Step::Edges => "edges",
        _ => "layers",
    });
    names.collect::<Vec<_>>().join(", ")
}

fn because(suggestion: &Suggestion) -> &'static str {
    match suggestion.reason {
        Reason::SpecialPaint => "because the paint shines by itself",
        Reason::Small => "because it is small",
        Reason::Textured => "because it is textured",
        Reason::HardEdges => "because it has hard edges",
        Reason::Flat => "because it is flat",
        Reason::Round => "because it is round and smooth",
        Reason::NotKnown => "because its surface is not known",
    }
}

fn why(suggestion: &Suggestion) -> String {
    let suggested = highlight_names(&suggestion.suggested);
    format!("Suggested: {suggested}, {}", because(suggestion))
}

fn suggestion(area: &AreaPlan, suggestion: &Suggestion) -> String {
    if area.is_chosen {
        let own = highlight_names(&area.highlights());
        return format!("Highlights: {own}, as chosen. {}", why(suggestion));
    }
    let suggested = highlight_names(&suggestion.suggested);
    format!("Highlights: {suggested}, suggested {}", because(suggestion))
}

fn area(area: &AreaPlan, name_picture: bool) -> String {
    let mut planned_as = vec![format!("{:.0}% of the miniature", area.share * 100.0)];
    if area.size == Size::Small {
        planned_as.push("small".into());
    }
    match area.surface {
        Some(Surface::Textured) => planned_as.push("textured".into()),
        Some(Surface::Flat) => planned_as.push("flat".into()),
        Some(Surface::Round) => planned_as.push("round".into()),
        Some(Surface::HardEdges) => planned_as.push("hard edges".into()),
        None => {}
    }
    planned_as.extend(area.material.map(|m| m.name().to_owned()));
    let picture = area.picture.iter().filter(|_| name_picture);
    planned_as.extend(picture.map(|p| format!("picture: {p}")));
    let mut lines = vec![format!("{} ({})", area.name, planned_as.join(", "))];
    lines.extend(area.suggestion.iter().map(|s| suggestion(area, s)));
    lines.extend(area.steps.iter().map(plan_step));
    lines.extend(area.warnings.iter().map(|warning| {
        match warning {
        PlanWarning::SeveralColours => {
            "Note: this area has clearly different colours. Split it if they are separate parts."
                .into()
        }
        PlanWarning::StepsAlike(steps) => format!(
            "Note: {} look almost the same in your paints.",
            step_names(steps)
        ),
        PlanWarning::StepsLeftOut(steps) => format!(
            "Note: {} left out. It would not show on this colour.",
            step_names(steps)
        ),
        PlanWarning::ShareEstimated => {
            "Note: its share of the miniature is a guess, because it is not outlined.".into()
        }
    }
    }));
    lines.extend(area.note.iter().map(|note| format!("Your note: {note}")));
    lines.join("\n")
}

fn plan_step(step: &PlanStep) -> String {
    let result = &step.result;
    let mut title = step.step.title().to_owned();
    if step.optional {
        title += " (optional)";
    }
    if step.done {
        title += " (done)";
    }
    if let Wanted::Paint(paint) = &result.target.wanted
        && !paint.mixable
    {
        let advice = match result.advice {
            Advice::UseOwned => "use it as it is",
            Advice::Discontinued => "not owned and discontinued, choose another paint",
            _ => "not owned, buy it",
        };
        return format!("- {title}: {}, {advice}", paint.label());
    }

    let original = step.original_colour.map(screen_hex).unwrap_or_default();
    let source = match step.source {
        Source::Measured => "in the picture",
        Source::Given => "as you gave it",
        Source::Usual => "usual for the effect",
        Source::WorkedOut => "worked out from the base",
    };
    let mut lines = vec![format!("- {title}: {original} {source}")];
    if step.less_vivid {
        let aim = result.target.lab().map(screen_hex).unwrap_or_default();
        lines.push(format!(
            "Your paints do not reach it, so this aims for {aim}, less vivid with the same hue"
        ));
    }
    if result.is_far() && !step.done {
        lines.push(not_close(result).trim_end_matches('.').into());
        if result.advice == Advice::Buy && step.optional {
            lines.push("It is optional to buy, because the step is optional".into());
        }
    }
    if let Some(r) = &result.recommended {
        lines.push(offered(result, &projects::recipe_label(step), r));
        if let Some(error) = step.original_delta_e.filter(|_| step.less_vivid) {
            lines.push(format!("Delta E to {original} is {error:.1}"));
        }
    }
    if step.done {
        return lines.join("\n  ");
    }
    let suggested = result
        .suggested
        .as_ref()
        .map(|s| format!("{} (not owned, delta E {:.1})", s.paint.label(), s.delta_e));
    match (result.advice, suggested) {
        (Advice::Buy | Advice::NotReachable, _) if result.is_far() => {}
        (Advice::Buy, Some(paint)) if step.optional => {
            lines.push(format!("Optional to buy, for this optional step: {paint}"));
        }
        (Advice::Buy, Some(paint)) => {
            lines.push(format!("Chosen to buy: {paint}. Until then, the mix works"));
        }
        (_, Some(paint)) => lines.push(format!("Optional to buy, closer to {original}: {paint}")),
        _ => {}
    }
    lines.extend(alternatives(result));
    lines.join("\n  ")
}

// Swatches

pub fn sheet(sheet: &SwatchSheet, file: &Path) -> String {
    let names = |paints: &[&ResolvedPaint]| {
        let names: Vec<_> = paints.iter().map(|p| p.label()).collect();
        names.join(", ")
    };
    let mut on_it = Vec::new();
    if !sheet.paints.is_empty() {
        let paints: Vec<_> = sheet.paints.iter().collect();
        on_it.push(format!(
            "{}: {}",
            count(paints.len(), "paint"),
            names(&paints)
        ));
    }
    if !sheet.mixes.is_empty() {
        let mixes: Vec<_> = sheet.mixes.iter().map(|m| in_drops(m)).collect();
        let many = if mixes.len() == 1 { "mix" } else { "mixes" };
        on_it.push(format!("{} {many}: {}", mixes.len(), mixes.join("; ")));
    }
    let mut more = String::new();
    if !sheet.added.is_empty() {
        let is_added = |p: &&ResolvedPaint| sheet.added.contains(&PaintId::of(p));
        let added: Vec<_> = sheet.paints.iter().filter(is_added).collect();
        more += &format!(
            " Added because nobody measured them and a mix needs them: {}.",
            names(&added)
        );
    }
    let missing = sheet.not_measured();
    if !missing.is_empty() {
        more += &format!(
            " Paints of the mixes that nobody measured and that have no box: {}. With them, a mix says more.",
            names(&missing)
        );
    }
    if !sheet.mixes.is_empty() {
        more += " Each mix needs exactly the drops below its box, well mixed and not thinned.";
    }
    format!(
        "Saved as {}, {}. {}.{more}\n\nThe user prints it on A4, and paints each box so that no paper shows through. \
         The four boxes in the corners are for the primer {}, which shows the light: at least one is needed. \
         When all is dry, one photo of each whole page in even light is enough for swatch_measure.",
        file.display(),
        count(sheet.pages(), "page"),
        on_it.join(". "),
        sheet.primer.label(),
    )
}

fn tile(tile: &Tile) -> String {
    let mut parts = Vec::new();
    if let (Some(mix), Some(colour)) = (&tile.mix, tile.colour)
        && let (Some(expected), Some(delta_e)) = (mix.expected, mix.delta_e)
    {
        parts.push(format!(
            "expected {}, measured {}, delta E {delta_e:.1}. {}",
            screen_hex(expected),
            screen_hex(colour),
            than_expected(tile.difference())
        ));
        if mix.fit == Some(Fit::Alone) {
            parts.push("No strength of these paints explains this colour. Check the paints and the drops with the user. If it is saved, only this recipe uses it".into());
        }
        if !mix.not_measured.is_empty() {
            let paints: Vec<_> = mix.not_measured.iter().map(ResolvedPaint::label).collect();
            parts.push(format!(
                "not measured alone yet: {}. A swatch makes this more exact",
                paints.join(", ")
            ));
        }
    } else if let Some(colour) = tile.colour {
        parts.push(format!("measured {}", screen_hex(colour)));
    }
    if let Some(paint) = &tile.paint
        && tile.colour.is_some()
    {
        parts.push(match (paint.catalogue_colour(), tile.catalogue_delta_e) {
            (Some(known), Some(delta_e)) => {
                let hex = screen_hex(known.lab());
                format!("{} {hex}, delta E {delta_e:.1}", catalogue(paint))
            }
            _ => "no chart colour".into(),
        });
    }
    for warning in &tile.warnings {
        parts.push(match warning {
            TileWarning::Uneven => "uneven: thin or streaky coat, glare or shadow".into(),
            TileWarning::SpecialFinish => {
                "one colour cannot show its shine or see-through look".into()
            }
        });
    }
    parts.extend(tile.message.as_ref().map(ToString::to_string));
    let name = tile.name();
    if parts.is_empty() {
        return format!("- {name}");
    }
    format!("- {name}: {}", parts.join("; "))
}

/// Such as "Darker and bluer than expected".
fn than_expected(difference: Option<Difference>) -> String {
    let Some(difference) = difference else {
        return "As expected".into();
    };
    let text = format!("{difference} than expected");
    text[..1].to_uppercase() + &text[1..]
}

fn tiles<'a>(title: &str, tiles: impl Iterator<Item = &'a Tile>) -> Option<String> {
    let lines: Vec<_> = tiles.map(tile).collect();
    (!lines.is_empty()).then(|| format!("{title} ({}):\n{}", lines.len(), lines.join("\n")))
}

pub fn measured(measurement: &Measurement) -> String {
    let mut names: Vec<_> = measurement
        .references
        .iter()
        .map(|r| r.name.as_str())
        .collect();
    names.dedup();
    let mut parts = vec![format!(
        "Reference: {} ({}).",
        names.join(", "),
        count(measurement.references.len(), "area")
    )];
    if measurement.revision.is_some() {
        parts.push(format!(
            "{} was saved before. Saving it again replaces everything saved from it.",
            measurement.picture.file
        ));
    }
    parts.extend(tiles("Ready to save", measurement.with(Outcome::Measured)));
    parts.extend(tiles("Unsure", measurement.with(Outcome::Unsure)));
    parts.extend(tiles(
        "Not measured",
        measurement.with(Outcome::NotMeasured),
    ));
    if let Some(sheet) = &measurement.sheet {
        let names = |state| {
            let boxes = sheet.with(state).map(FoundBox::name);
            boxes.collect::<Vec<_>>().join(", ")
        };
        let (unsure, empty) = (names(BoxState::Unsure), names(BoxState::Empty));
        if !unsure.is_empty() {
            parts.push(format!(
                "Looks empty, but may be painted. Ask the user, and measure again with painted for: {unsure}"
            ));
        }
        if !empty.is_empty() {
            parts.push(format!("Not painted: {empty}"));
        }
    }
    if !measurement.warnings.is_empty() {
        parts.push(format!(
            "Warnings:\n- {}",
            join(&measurement.warnings, "\n- ")
        ));
    }
    parts.push(
        "Colours from a photo are approximate. More photos improve them. Nothing is saved yet."
            .into(),
    );
    parts.join("\n\n")
}

fn moved(change: &Change) -> f64 {
    match (change.before.lab(), change.after.lab()) {
        (Some(before), Some(after)) => delta_e(before, after),
        (None, None) => 0.0,
        _ => f64::INFINITY,
    }
}

fn step(change: &Change) -> String {
    let how_far = moved(change);
    let distance = if how_far.is_finite() {
        format!(", delta E {how_far:.1}")
    } else {
        String::new()
    };
    format!(
        "- {}: {} ({}) → {} ({}, {}){distance}",
        change.after.label(),
        hex(&change.before),
        used(&change.before),
        hex(&change.after),
        used(&change.after),
        count(change.after.photos, "photo"),
    )
}

pub fn photo_saved(saved: &SavedPhoto, readings: &[PaintReadings]) -> String {
    const SHOWN: usize = 3;
    let paints = count(saved.saved.len(), "paint");
    let mut parts = vec![format!("{paints} updated from {}.", saved.file)];
    if !saved.mixes.is_empty() {
        let lines: Vec<_> = saved.mixes.iter().map(tile).collect();
        parts.push(format!("Saved mixes:\n{}", lines.join("\n")));
    }
    if !saved.learned.is_empty() {
        let learned = saved.learned.iter().map(|c| c.after.label());
        let learned: Vec<_> = learned.collect();
        parts.push(format!(
            "More is known now about how strong these are in mixes: {}. Recipes with them use it.",
            learned.join(", ")
        ));
    }
    let mut largest: Vec<_> = saved.saved.iter().filter(|c| moved(c) > 0.0).collect();
    largest.sort_by(|a, b| moved(b).total_cmp(&moved(a)));
    if !largest.is_empty() {
        let lines: Vec<_> = largest.iter().take(SHOWN).map(|c| step(c)).collect();
        parts.push(format!("Largest changes:\n{}", lines.join("\n")));
    }
    let by_hand: Vec<_> = saved
        .saved
        .iter()
        .filter(|c| c.after.colour_used == Some(ColourUsed::Measured))
        .map(|c| c.after.label())
        .collect();
    if !by_hand.is_empty() {
        parts.push(format!(
            "Saved, but a colour given by hand is still used for: {}. Remove it with shelf_update and measured_colour null to use the photos.",
            by_hand.join(", ")
        ));
    }
    let odd: Vec<_> = readings
        .iter()
        .filter(|p| p.readings.iter().any(|r| r.odd && r.photo == saved.id))
        .map(|p| p.paint.label())
        .collect();
    let not_used: Vec<_> = readings
        .iter()
        .filter(|p| {
            let mut own = p.readings.iter().filter(|r| r.photo == saved.id);
            own.any(|r| r.rough && !r.used)
        })
        .map(|p| p.paint.label())
        .collect();
    if !not_used.is_empty() {
        parts.push(format!(
            "Saved, but not used for: {}. The reference in {} is only estimated, and there are better readings.",
            not_used.join(", "),
            saved.file
        ));
    }
    if !odd.is_empty() {
        parts.push(format!(
            "The reading from {} is far from the other photos for: {}. Check the tile, and correct or remove it if it is wrong.",
            saved.file,
            odd.join(", ")
        ));
    }
    if !saved.removed.is_empty() {
        parts.push(format!(
            "No longer in this photo:\n{}",
            list(&saved.removed)
        ));
    }
    if saved.also_changed > 0 {
        parts.push(format!(
            "{} changed, because a paint in this photo is a reference in their photos.",
            count(saved.also_changed, "other paint")
        ));
    }
    parts.extend(tiles("Not saved", saved.not_saved.iter()));
    parts.push(match saved.before {
        Some(_) => "To take it back, send before to swatch_save with the photo.".into(),
        None => "To take it back, use swatch_remove with the photo.".into(),
    });
    parts.join("\n\n")
}

pub fn removed(result: &RemovedReadings) -> String {
    let mut parts = vec!["Removed.".into()];
    parts.extend(changes(&result.changed, &result.learned));
    parts.push("To take it back, send removed to swatch_restore.".into());
    parts.join("\n\n")
}

/// Paints with another colour, and those that count differently in mixes.
fn changes(changed: &[Change], learned: &[Change]) -> Vec<String> {
    let mut parts = Vec::new();
    if !changed.is_empty() {
        let lines: Vec<_> = changed.iter().map(step).collect();
        let paints = count(changed.len(), "paint");
        parts.push(format!("{paints} changed:\n{}", lines.join("\n")));
    }
    if !learned.is_empty() {
        let names: Vec<_> = learned.iter().map(|c| c.after.label()).collect();
        parts.push(format!(
            "Count differently in mixes now: {}.",
            names.join(", ")
        ));
    }
    parts
}

pub fn restored(result: &Restored) -> String {
    let mut parts = vec!["Put back.".into()];
    parts.extend(changes(&result.changed, &result.learned));
    if !result.not_restored.is_empty() {
        parts.push(format!(
            "Left as they are, because the photo has another reading of them now or uses them as reference:\n{}",
            list(&result.not_restored)
        ));
    }
    if !result.mixes_not_restored.is_empty() {
        parts.push(format!(
            "Left out, because the photo has another reading of the same mix now: {}.",
            count(result.mixes_not_restored.len(), "mix")
        ));
    }
    parts.join("\n\n")
}

fn paint_readings(readings: &PaintReadings, in_detail: bool) -> String {
    let paint = &readings.paint;
    let mut line = format!("- {}: ", paint.label());
    line += &match readings.colour {
        Some(colour) if readings.readings.iter().any(|r| r.used && r.rough) => {
            format!("rough colour {}", screen_hex(colour))
        }
        Some(colour) => format!("photo colour {}", screen_hex(colour)),
        None => "no usable reading".into(),
    };
    if paint.colour_used == Some(ColourUsed::Measured) {
        line += &format!(", but {} given by hand is used", hex(paint));
    }
    if let Some(known) = paint.catalogue_colour() {
        line += &format!(", {} {}", catalogue(paint), screen_hex(known.lab()));
    }
    line += &format!(", {}", count(paint.photos, "photo"));
    if let Some(spread) = readings.spread
        && paint.photos > 1
    {
        line += &format!(", readings up to delta E {spread:.1} apart from it");
    }
    for r in &readings.readings {
        if !in_detail && !r.odd && r.message.is_none() {
            continue;
        }
        let what = match (r.colour, &r.message) {
            (Some(colour), _) => screen_hex(colour),
            (None, Some(problem)) => format!("left out: {problem}"),
            (None, None) => "left out".into(),
        };
        let note = match (r.odd, r.rough, r.used) {
            (_, true, false) if r.colour.is_some() => {
                ", not used: rough, and there is a better reading"
            }
            (true, true, _) => ", rough, far from the others",
            (true, false, _) => ", far from the others",
            (false, true, true) => ", rough",
            _ => "",
        };
        line += &format!("\n  - {} ({}): {what}{note}", r.file, r.added);
    }
    line
}

/// The few paints for which a swatch makes the plans better.
pub fn worth_a_swatch(worth: &[ProjectWant]) -> String {
    let paints = worth.iter().map(|w| {
        let steps = count(w.needed_for.len(), "step");
        format!(
            "{} ({steps} in {})",
            w.paint.label(),
            w.projects().join(", ")
        )
    });
    let paints: Vec<_> = paints.collect();
    format!("Worth a swatch for the projects: {}.", paints.join(", "))
}

pub fn project_mixes(mixes: &[ProjectMix], proposed: Option<usize>) -> String {
    let lines = mixes.iter().enumerate().map(|(at, mix)| {
        let steps = count(mix.needed_for.len(), "step");
        let note = match (mix.measured, proposed == Some(at)) {
            (true, _) => ", measured",
            (_, true) => ", worth measuring first",
            _ => "",
        };
        format!(
            "- {} ({steps} in {}{note})",
            in_drops(&mix.ingredients),
            mix.projects().join(", ")
        )
    });
    let lines: Vec<_> = lines.collect();
    format!("Mixes of the projects:\n{}", lines.join("\n"))
}

pub fn readings(
    readings: &[PaintReadings],
    mixes: &[MixReading],
    photos: &[&Photo],
    asked: Option<&ResolvedPaint>,
    in_detail: bool,
) -> String {
    const HOW_TO_START: &str = "Paint swatches, let them dry, and take a photo in even light together with something neutral grey, white or black whose colour is known, such as a grey primer. Then measure it with swatch_measure.";
    match asked {
        Some(paint) if readings.is_empty() && mixes.is_empty() => {
            return format!("No readings yet.\n- {}\n{HOW_TO_START}", describe(paint));
        }
        None if photos.is_empty() => return format!("No readings yet. {HOW_TO_START}"),
        _ => {}
    }
    let mut parts = Vec::new();
    if !readings.is_empty() {
        let paints = readings.iter().map(|r| paint_readings(r, in_detail));
        parts.push(format!(
            "{} with readings:\n{}",
            count(readings.len(), "paint"),
            paints.collect::<Vec<_>>().join("\n")
        ));
    }
    parts.extend(asked.and_then(|paint| {
        let learned = paint.learned.as_ref()?;
        strength(paint, learned)
    }));
    if !mixes.is_empty() {
        let lines: Vec<_> = mixes.iter().map(mix_reading).collect();
        parts.push(format!("Measured mixes:\n{}", lines.join("\n")));
    }
    let photos: Vec<_> = photos
        .iter()
        .map(|p| {
            let mut has = Vec::new();
            if !p.readings.is_empty() {
                has.push(count(p.readings.len(), "reading"));
            }
            if !p.mixes.is_empty() {
                has.push(count(p.mixes.len(), "mix"));
            }
            format!(
                "- {} ({}, id {}): {}",
                p.file,
                p.added,
                &p.id[..12],
                has.join(", ")
            )
        })
        .collect();
    parts.push(format!("Photos:\n{}", photos.join("\n")));
    parts.join("\n\n")
}

/// Such as "Stronger in mixes than expected: a drop of Magic Blue counts as 1.6 drops."
fn strength(paint: &ResolvedPaint, learned: &Learned) -> Option<String> {
    let word = match learned.in_words()? {
        Strength::Stronger => "Stronger in mixes than expected",
        Strength::Weaker => "Weaker in mixes than expected",
        Strength::AsExpected => return Some("As expected in mixes.".into()),
    };
    let drops = learned.strength;
    Some(format!(
        "{word}: a drop of {} counts as {drops:.1} drops.",
        paint.name
    ))
}

fn mix_reading(mix: &MixReading) -> String {
    let mut parts = Vec::new();
    if let Some(colour) = mix.colour {
        let measured = format!("measured {}", screen_hex(colour));
        parts.push(match (mix.expected, mix.delta_e()) {
            (Some(expected), Some(delta_e)) => format!(
                "expected {}, {measured}, delta E {delta_e:.1}. {}",
                screen_hex(expected),
                than_expected(mix.difference())
            ),
            _ => format!("{measured}. Its paints cannot be mixed now, so it is not used"),
        });
    }
    if let Some(problem) = &mix.message {
        parts.push(format!("left out: {problem}"));
    }
    parts.extend(match mix.fit {
        Some(Fit::Alone) => {
            Some("no strength of its paints explains it, so it counts only for this recipe".into())
        }
        Some(Fit::Apart) => Some("does not fit the other mixes, check the drops".into()),
        Some(Fit::Fits) | None => None,
    });
    if mix.rough {
        parts.push(match mix.used {
            true => "rough".into(),
            false => "not used: rough, and there is a better reading".into(),
        });
    }
    let name = in_drops(&mix.ingredients);
    format!(
        "- {name} ({}, {}): {}",
        mix.file,
        mix.added,
        parts.join("; ")
    )
}
