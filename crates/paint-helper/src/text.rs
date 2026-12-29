//! Readable answers. The text alone is enough to mix a recipe.

use paint_core::{
    advice::{Advice, Confidence, ListedPaint, Recipe, Report, TargetResult},
    catalogue::{ColourUsed, PaintRef, ResolvedPaint},
    colour::screen_hex,
    shelf::{AddOutcome, Updated},
};

const HOW_TO_ADD: &str = "Add paints with shelf_add, for example {\"paints\": [{\"vendor\": \"Vallejo\", \"code\": \"72.021\"}]}.";

fn used(paint: &ResolvedPaint) -> &'static str {
    match paint.colour_used {
        Some(ColourUsed::Measured) => "measured colour",
        Some(ColourUsed::Chart) => "chart colour",
        None => "no colour value",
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
    if !paint.mixable {
        parts.push("cannot be mixed".into());
    }
    parts.push(format!("chart {}", colour(&paint.chart_colour)));
    if paint.measured_colour.is_some() {
        parts.push(format!(
            "measured {} (used)",
            colour(&paint.measured_colour)
        ));
    }
    format!("{}: {}", paint.label(), parts.join(", "))
}

fn list(paints: &[impl std::borrow::Borrow<ResolvedPaint>]) -> String {
    let lines: Vec<_> = paints
        .iter()
        .map(|p| format!("- {}", describe(p.borrow())))
        .collect();
    lines.join("\n")
}

pub fn search(query: &str, shown: &[&ResolvedPaint], total: usize) -> String {
    if total == 0 {
        return format!(
            "No paint matches \"{query}\". Try fewer words or the article code. A paint that is not in the catalogue can be added with shelf_add and details."
        );
    }
    let mut text = format!("{total} found:\n{}", list(shown));
    if shown.len() < total {
        text += &format!("\n{} more. Raise limit or add words.", total - shown.len());
    }
    text
}

pub fn shelf(owned: &[&ResolvedPaint], mixable: usize) -> String {
    if owned.is_empty() {
        return format!("No paints on the shelf yet. {HOW_TO_ADD}");
    }
    format!(
        "{} paints owned, {mixable} can be mixed:\n{}",
        owned.len(),
        list(owned)
    )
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
                missing.join(", ")
            );
            if !closest.is_empty() {
                text += &format!(" Closest paints:\n{}", list(closest));
            }
            text
        }
    }
}

pub fn updated(updated: &Updated) -> String {
    format!(
        "Before: {}\nAfter: {}",
        describe(&updated.before),
        describe(&updated.after)
    )
}

pub fn notes(report: &Report) -> Vec<String> {
    let mut notes: Vec<_> = report
        .without_colour
        .iter()
        .map(|p| format!("{} left out: no colour value", p.label()))
        .collect();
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
        parts.push("Check a dry swatch under your working light before painting the model.".into());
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
        (Advice::Buy, true) => format!("Stop mixing and buy {suggested}."),
        (Advice::Buy, false) => format!("Nothing to mix it from. Buy {suggested}."),
        (Advice::NotReachable, _) => {
            "Not reachable. Neither your paints nor a paint to buy come near.".into()
        }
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
        lines.push(format!("{}: {}", result.recommended_label(), recipe(r)));
    }
    if let Some(difference) = &result.difference {
        lines.push(format!("The mix is {difference} than the target."));
    }
    for (n, r) in result.alternatives.iter().enumerate() {
        lines.push(format!("Alternative {}: {}", n + 1, recipe(r)));
    }
    if result.verdict.is_some()
        && result.suggested.is_some()
        && result.confidence == Some(Confidence::Estimated)
    {
        lines.push("Based on chart colours. Compare the pot or a swatch before buying.".into());
    }
    lines.join("\n")
}

fn recipe(recipe: &Recipe) -> String {
    let parts: Vec<_> = recipe
        .ingredients
        .iter()
        .map(|i| {
            let unit = if i.drops == 1 { "drop" } else { "drops" };
            format!(
                "{} {unit} {} ({})",
                i.drops,
                i.paint.label(),
                used(&i.paint)
            )
        })
        .collect();
    format!(
        "{} = {}, delta E {:.1}",
        parts.join(" + "),
        screen_hex(recipe.predicted),
        recipe.delta_e
    )
}
