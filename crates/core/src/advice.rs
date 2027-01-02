//! Answers a request: recipes for each target, whether to mix or buy, and one shopping list.

use std::{
    cmp::{Ordering, Reverse},
    collections::HashMap,
};

use serde::{Deserialize, Serialize};

use crate::{
    catalogue::{ColourUsed, Lookup, PaintRef, ResolvedPaint, Series, look_up},
    colour::{Lab, delta_e, describe_difference},
    compromise::add_closer,
    learning::measured,
    look::Look,
    mixer::PigmentMixer,
    replacements::other_series,
    shelf::no_match,
    solver::{self, Mixable, NEAR_LIMIT, THIRD_PAINT_MARGIN, Verdict},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Advice {
    Mix,
    UsableMix,
    Buy,
    NotReachable,
    UseOwned,
    Discontinued,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Confidence {
    Measured,
    Estimated,
}

/// What the user wants to reach.
#[derive(Clone, Debug)]
pub enum Wanted {
    Colour(Lab),
    Paint(Box<ResolvedPaint>),
}

#[derive(Clone, Debug)]
pub struct Target {
    pub name: String,
    pub wanted: Wanted,
    /// A paint that only optional targets need is optional to buy.
    pub optional: bool,
    /// A paint to buy is compared with this colour, if it differs from the wanted one.
    pub buy_for: Option<Lab>,
}

impl Target {
    pub fn new(name: impl Into<String>, wanted: Wanted) -> Self {
        Self {
            name: name.into(),
            wanted,
            optional: false,
            buy_for: None,
        }
    }

    pub fn lab(&self) -> Option<Lab> {
        match &self.wanted {
            Wanted::Colour(lab) => Some(*lab),
            Wanted::Paint(paint) => paint.lab(),
        }
    }

    fn unmixable(&self) -> Option<&ResolvedPaint> {
        match &self.wanted {
            Wanted::Paint(paint) if !paint.mixable => Some(paint),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Ingredient {
    pub paint: ResolvedPaint,
    pub drops: u8,
}

/// Such as "2 drops Magic Blue + 1 drop Dead White".
pub fn in_drops(ingredients: &[Ingredient]) -> String {
    let part = |i: &Ingredient| drops_of(i.drops.into(), &i.paint.name);
    let parts: Vec<_> = ingredients.iter().map(part).collect();
    parts.join(" + ")
}

/// The drops of one paint of a mix.
pub fn drops_of(drops: f64, paint: &str) -> String {
    let unit = if drops == 1.0 { "drop" } else { "drops" };
    format!("{drops} {unit} {paint}")
}

#[derive(Clone, Debug)]
pub struct Recipe {
    pub ingredients: Vec<Ingredient>,
    pub predicted: Lab,
    pub delta_e: f64,
}

impl Recipe {
    /// A mix has only a colour. A paint alone looks as it does in its pot.
    pub fn look(&self) -> Look {
        match self.ingredients.as_slice() {
            [alone] => alone.paint.look,
            _ => Look::Flat,
        }
    }

    /// Whether exactly this mix was painted and measured.
    pub fn is_measured(&self) -> bool {
        is_measured(&self.ingredients)
    }
}

/// Whether exactly these drops were painted and measured.
pub fn is_measured(ingredients: &[Ingredient]) -> bool {
    let parts = ingredients.iter();
    measured(parts.map(|i| (i.paint.learned.as_deref(), i.drops))).is_some()
}

/// The colour of these drops with the colours the paints have now. `None` if one has no colour.
pub fn predict<M: PigmentMixer>(mixer: &M, ingredients: &[Ingredient]) -> Option<Lab> {
    let pigment = |i: &Ingredient| {
        Some((
            mixer.pigment(i.paint.lab()?, i.paint.learned.as_ref()),
            i.drops,
        ))
    };
    let pigments: Vec<_> = ingredients.iter().map(pigment).collect::<Option<_>>()?;
    let parts: Vec<_> = pigments.iter().map(|(p, drops)| (p, *drops)).collect();
    (!parts.is_empty()).then(|| mixer.mix(&parts))
}

/// The one paint that is meant. The error says what to do.
pub fn find_paint<'a>(
    paints: &'a [ResolvedPaint],
    wanted: &PaintRef,
) -> Result<&'a ResolvedPaint, String> {
    match look_up(paints, wanted) {
        Lookup::One(paint) if paint.mixable && paint.colour().is_none() => Err(format!(
            "{} has no colour value. Give a colour instead, for example {{\"colour\": \"#2F6F73\"}}, or set its measured_colour with shelf_update",
            paint.label()
        )),
        Lookup::One(paint) => Ok(paint),
        other => Err(no_match(wanted, &other).to_string()),
    }
}

/// A paint to buy, and how far it is from the target.
#[derive(Clone, Debug)]
pub struct Suggestion {
    pub paint: ResolvedPaint,
    pub delta_e: f64,
}

#[derive(Clone, Debug)]
pub struct TargetResult {
    pub target: Target,
    /// Missing for a paint that cannot be mixed.
    pub verdict: Option<Verdict>,
    pub advice: Advice,
    /// Missing when no colour was compared.
    pub confidence: Option<Confidence>,
    pub difference: Option<String>,
    pub recommended: Option<Recipe>,
    pub alternatives: Vec<Recipe>,
    pub suggested: Option<Suggestion>,
    /// The closest paint, when the shopping list uses another one instead.
    pub closest: Option<Suggestion>,
    /// The drops in which the suggested paint is to be used with an owned one. Missing if pure.
    pub suggested_mix: Option<Recipe>,
    /// Paints to buy that are closer than all recipes, pure or with one owned paint, if nothing
    /// owned is near.
    pub closer: Vec<Recipe>,
}

impl TargetResult {
    /// What to call `recommended` in text and images.
    /// Which of `closer` is a match or was taken by the user.
    pub fn taken(&self) -> Option<usize> {
        let taken = self.suggested.as_ref().map(|s| &s.paint)?;
        let is_taken = |r: &Recipe| {
            let mut all = r.ingredients.iter().filter(|i| !i.paint.owned);
            all.any(|i| i.paint.is_same(&taken.vendor, &taken.code))
        };
        self.closer.iter().position(is_taken)
    }

    /// The series of a recipe, if the recipes of this answer are from more than one.
    pub fn series_to_name(&self, recipe: &Recipe) -> Option<Series> {
        let series = |r: &Recipe| r.ingredients.first()?.paint.series();
        let own = series(recipe);
        let mut all = self.recommended.iter().chain(&self.alternatives);
        all.any(|r| series(r) != own).then_some(own).flatten()
    }
}

#[derive(Clone, Debug)]
pub struct ListedPaint {
    pub paint: ResolvedPaint,
    /// Names of the targets it is for.
    pub targets: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub struct ShoppingList {
    pub needed: Vec<ListedPaint>,
    pub optional: Vec<ListedPaint>,
}

#[derive(Clone, Debug)]
pub struct Report {
    pub shopping_list: ShoppingList,
    pub results: Vec<TargetResult>,
    /// Owned paints that could be mixed if they had a colour value.
    pub without_colour: Vec<ResolvedPaint>,
    /// Owned paints that cannot be mixed.
    pub not_mixable: Vec<ResolvedPaint>,
    /// How many paints the recipes could use.
    pub mixable_count: usize,
}

pub fn answer<M: PigmentMixer>(
    mixer: &M,
    paints: &[ResolvedPaint],
    targets: Vec<Target>,
) -> Report {
    let owned = || paints.iter().filter(|p| p.owned);
    let stock = Stock::new(paints);
    let to_mix: Vec<Lab> = targets
        .iter()
        .filter(|t| t.unmixable().is_none())
        .filter_map(Target::lab)
        .collect();
    let mut choices = solver::choices(mixer, &stock.mixables(), &to_mix).into_iter();

    let mut results: Vec<TargetResult> = targets
        .into_iter()
        .map(|target| match (target.unmixable().cloned(), target.lab()) {
            (None, Some(lab)) => {
                let choice = choices.next().flatten();
                mixed_result(target, lab, choice, &stock)
            }
            (paint, _) => unmixable_result(target, paint),
        })
        .collect();
    let shopping_list = shopping_list(&mut results, &stock);
    add_closer(mixer, &stock, &mut results);
    for result in &mut results {
        result.confidence = confidence(result);
    }
    Report {
        shopping_list,
        results,
        without_colour: without_colour(paints),
        not_mixable: owned().filter(|p| !p.mixable).cloned().collect(),
        mixable_count: stock.usable.len(),
    }
}

/// The paints that recipes can use and those that can be bought.
pub(crate) struct Stock<'a> {
    pub usable: Vec<(&'a ResolvedPaint, Lab)>,
    /// The series that the user paints with.
    pub own: Series,
    /// Of the own series.
    for_sale: Vec<Candidate<'a>>,
    /// Of the other maker.
    for_sale_of_other: Vec<Candidate<'a>>,
}

impl<'a> Stock<'a> {
    pub fn new(paints: &'a [ResolvedPaint]) -> Self {
        let mixable = paints.iter().filter(|p| p.mixable && p.in_use);
        let with_colour = mixable.filter_map(|p| Some((p, p.lab()?)));
        let (usable, others): (Vec<_>, Vec<_>) = with_colour.partition(|(p, _)| p.owned);
        let own = series_to_buy(paints);
        let for_sale = |series: &Series| {
            let of_series = |p: &ResolvedPaint| p.series().as_ref() == Some(series);
            let here = others
                .iter()
                .filter(|(p, _)| p.can_be_bought() && of_series(p));
            here.map(|(paint, lab)| Candidate { paint, lab: *lab })
                .collect()
        };
        Self {
            usable,
            for_sale: for_sale(&own),
            for_sale_of_other: for_sale(&other_series(&own.vendor)),
            own,
        }
    }

    pub fn for_sale(&self) -> impl Iterator<Item = (&'a ResolvedPaint, Lab)> {
        self.for_sale.iter().map(|c| (c.paint, c.lab))
    }

    pub fn for_sale_of_other(&self) -> impl Iterator<Item = (&'a ResolvedPaint, Lab)> {
        self.for_sale_of_other.iter().map(|c| (c.paint, c.lab))
    }

    /// The usable paints for the solver. A paint without a range is a series of its own.
    pub fn mixables(&self) -> Vec<Mixable> {
        let first_of_series = |index: usize| {
            let (paint, _) = self.usable[index];
            let before = self.usable[..index].iter();
            before.take_while(|(p, _)| !p.mixes_with(paint)).count()
        };
        let all = self.usable.iter().enumerate();
        all.map(|(index, (paint, colour))| Mixable {
            colour: *colour,
            learned: paint.learned.clone(),
            series: first_of_series(index),
        })
        .collect()
    }

    pub fn recipe(&self, recipe: solver::Recipe) -> Recipe {
        let ingredient = |(index, drops): &(usize, u8)| Ingredient {
            paint: self.usable[*index].0.clone(),
            drops: *drops,
        };
        Recipe {
            ingredients: recipe.ingredients.iter().map(ingredient).collect(),
            predicted: recipe.predicted,
            delta_e: recipe.delta_e,
        }
    }
}

/// The series that the user paints with: the one with the most owned paints that can be mixed.
pub fn series_to_buy(paints: &[ResolvedPaint]) -> Series {
    let usual = || Series {
        vendor: "Vallejo".into(),
        range: "Game Color".into(),
    };
    let mut counts: Vec<(Series, usize)> = Vec::new();
    let owned = paints.iter().filter(|p| p.owned && p.mixable);
    for series in owned.filter_map(ResolvedPaint::series) {
        match counts.iter_mut().find(|(s, _)| *s == series) {
            Some((_, count)) => *count += 1,
            None => counts.push((series, 1)),
        }
    }
    let most = counts.into_iter().min_by_key(|(series, count)| {
        let is_other = *series != usual();
        (Reverse(*count), is_other, series.to_string())
    });
    most.map_or_else(usual, |(series, _)| series)
}

pub(crate) fn without_colour(paints: &[ResolvedPaint]) -> Vec<ResolvedPaint> {
    let missing = |p: &&ResolvedPaint| p.owned && p.mixable && p.colour().is_none();
    paints.iter().filter(missing).cloned().collect()
}

#[derive(Clone, Copy)]
struct Candidate<'a> {
    paint: &'a ResolvedPaint,
    lab: Lab,
}

impl Candidate<'_> {
    fn suggest(&self, target: Lab) -> Suggestion {
        Suggestion {
            paint: self.paint.clone(),
            delta_e: delta_e(target, self.lab),
        }
    }
}

pub(crate) fn unmixable_result(target: Target, paint: Option<ResolvedPaint>) -> TargetResult {
    let advice = match &paint {
        Some(p) if p.owned => Advice::UseOwned,
        Some(p) if p.discontinued => Advice::Discontinued,
        _ => Advice::Buy,
    };
    TargetResult {
        target,
        verdict: None,
        advice,
        confidence: None,
        difference: None,
        recommended: None,
        alternatives: Vec::new(),
        suggested: paint
            .filter(|_| advice == Advice::Buy)
            .map(|paint| Suggestion {
                paint,
                delta_e: 0.0,
            }),
        closest: None,
        suggested_mix: None,
        closer: Vec::new(),
    }
}

pub(crate) fn mixed_result(
    target: Target,
    lab: Lab,
    choice: Option<solver::Choice>,
    stock: &Stock<'_>,
) -> TargetResult {
    let (recommended, alternatives) = match choice {
        Some(c) => (
            Some(stock.recipe(c.recommended)),
            c.alternatives
                .into_iter()
                .map(|r| stock.recipe(r))
                .collect(),
        ),
        None => (None, Vec::new()),
    };
    let mix_error = recommended.as_ref().map_or(f64::INFINITY, |r| r.delta_e);
    let verdict = Verdict::of(mix_error);
    let (buy_for, distance) = bought_for(&target, recommended.as_ref()).unwrap_or((lab, mix_error));
    let better = stock
        .for_sale
        .iter()
        .map(|c| c.suggest(buy_for))
        .min_by(|a, b| a.delta_e.total_cmp(&b.delta_e))
        .filter(|s| distance - s.delta_e >= THIRD_PAINT_MARGIN && s.delta_e <= NEAR_LIMIT);
    let (advice, suggested) = match verdict {
        Verdict::Close => (Advice::Mix, better.filter(|_| target.buy_for.is_some())),
        Verdict::Near => (Advice::UsableMix, better),
        Verdict::OutOfReach => match better {
            Some(paint) => (Advice::Buy, Some(paint)),
            None => (Advice::NotReachable, None),
        },
    };
    TargetResult {
        target,
        verdict: Some(verdict),
        advice,
        confidence: None,
        difference: recommended
            .as_ref()
            .filter(|_| verdict != Verdict::Close)
            .map(|r| describe_difference(lab, r.predicted)),
        recommended,
        alternatives,
        suggested,
        closest: None,
        suggested_mix: None,
        closer: Vec::new(),
    }
}

/// The colour that a paint is bought for, and how far the recipe is from it.
fn bought_for(target: &Target, recipe: Option<&Recipe>) -> Option<(Lab, f64)> {
    let lab = target.buy_for.or(target.lab())?;
    let distance = recipe.map_or(f64::INFINITY, |r| match target.buy_for {
        Some(_) => delta_e(lab, r.predicted),
        None => r.delta_e,
    });
    Some((lab, distance))
}

pub(crate) fn confidence(result: &TargetResult) -> Option<Confidence> {
    result.verdict?;
    let recipes = result.recommended.iter().chain(&result.alternatives);
    let mut paints: Vec<&ResolvedPaint> = recipes
        .flat_map(|r| r.ingredients.iter().map(|i| &i.paint))
        .chain(result.suggested.iter().map(|s| &s.paint))
        .collect();
    if let Wanted::Paint(paint) = &result.target.wanted {
        paints.push(paint);
    }
    if paints.is_empty() {
        return None;
    }
    let by_hand =
        |p: &ResolvedPaint| p.measured_colour.is_some() && p.colour_used != Some(ColourUsed::Photo);
    Some(if paints.into_iter().all(by_hand) {
        Confidence::Measured
    } else {
        Confidence::Estimated
    })
}

/// A target that a bought paint should cover, with the error of each paint that can.
struct Gap {
    /// Index in the results.
    result: usize,
    /// Errors by candidate index. Only paints good enough for this target.
    errors: Vec<Option<f64>>,
}

/// Collects the paints to buy, and points each result at the paint that is on the list.
pub(crate) fn shopping_list(results: &mut [TargetResult], stock: &Stock<'_>) -> ShoppingList {
    let for_sale = &stock.for_sale;
    let must_buy = |r: &TargetResult| r.advice == Advice::Buy && !r.target.optional;
    let gaps: Vec<Gap> = results
        .iter()
        .enumerate()
        .filter_map(|(index, result)| {
            let (lab, mix_error) = bought_for(&result.target, result.recommended.as_ref())?;
            result.verdict?;
            let closest = result.suggested.as_ref()?.delta_e;
            let limit = NEAR_LIMIT
                .min(closest + THIRD_PAINT_MARGIN)
                .min(mix_error - THIRD_PAINT_MARGIN);
            let errors = for_sale
                .iter()
                .map(|c| Some(delta_e(lab, c.lab)).filter(|error| *error <= limit))
                .collect();
            Some(Gap {
                result: index,
                errors,
            })
        })
        .collect();
    let (needed, optional): (Vec<_>, Vec<_>) =
        gaps.into_iter().partition(|g| must_buy(&results[g.result]));

    let bought = fewest_paints(&needed.iter().map(|g| g.errors.clone()).collect::<Vec<_>>());
    let mut list = ShoppingList::default();
    for gap in needed.iter().chain(&optional) {
        let covering = bought
            .iter()
            .filter_map(|c| Some((*c, gap.errors[*c]?)))
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((candidate, error)) = covering {
            use_paint(&mut results[gap.result], for_sale[candidate].paint, error);
        }
    }
    for result in results {
        let Some(suggested) = &result.suggested else {
            continue;
        };
        let is_needed = must_buy(result)
            || bought
                .iter()
                .any(|c| same(for_sale[*c].paint, &suggested.paint));
        let group = if is_needed {
            &mut list.needed
        } else {
            &mut list.optional
        };
        match group.iter_mut().find(|l| same(&l.paint, &suggested.paint)) {
            Some(listed) => listed.targets.push(result.target.name.clone()),
            None => group.push(ListedPaint {
                paint: suggested.paint.clone(),
                targets: vec![result.target.name.clone()],
            }),
        }
    }
    list
}

fn use_paint(result: &mut TargetResult, paint: &ResolvedPaint, delta_e: f64) {
    if let Some(current) = &result.suggested
        && !same(&current.paint, paint)
    {
        result.closest = result.suggested.replace(Suggestion {
            paint: paint.clone(),
            delta_e,
        });
    }
}

fn same(a: &ResolvedPaint, b: &ResolvedPaint) -> bool {
    a.vendor == b.vendor && a.code == b.code
}

/// The smallest set of candidates that covers every target. Among equal sets, the lowest total
/// error wins, then the candidates that come first.
///
/// `errors[target][candidate]` is empty when the candidate does not cover the target. Every target
/// has at least one candidate.
fn fewest_paints(errors: &[Vec<Option<f64>>]) -> Vec<usize> {
    let candidates = errors.first().map_or(0, Vec::len);
    // A candidate is useless if another covers the same targets at least as well.
    let no_better = |a: usize, b: usize| {
        errors.iter().all(|row| match (row[a], row[b]) {
            (Some(own), Some(other)) => other <= own,
            (Some(_), None) => false,
            (None, _) => true,
        })
    };
    let useful: Vec<usize> = (0..candidates)
        .filter(|c| errors.iter().any(|row| row[*c].is_some()))
        .filter(|a| {
            !(0..candidates).any(|b| *a != b && no_better(*a, b) && (!no_better(b, *a) || b < *a))
        })
        .collect();

    let mut chosen = Vec::new();
    let mut open: Vec<usize> = (0..errors.len()).collect();
    // Targets that share no candidate can be solved on their own, which keeps the search small.
    while let Some(first) = open.pop() {
        let mut group = vec![first];
        let mut next = 0;
        while next < group.len() {
            let current = group[next];
            let linked = |t: &usize| {
                useful
                    .iter()
                    .any(|c| errors[current][*c].is_some() && errors[*t][*c].is_some())
            };
            let (joined, rest) = open.iter().partition(|t| linked(t));
            group.extend::<Vec<usize>>(joined);
            open = rest;
            next += 1;
        }
        let mut cover = Cover::new(group.iter().map(|t| &errors[*t]).collect(), &useful);
        chosen.extend(cover.solve());
    }
    chosen.sort_unstable();
    chosen
}

/// Finds the best set for targets that are linked through shared candidates.
struct Cover {
    /// For each target, the candidates that cover it, closest first.
    rows: Vec<Vec<(usize, f64)>>,
    /// Covered targets from which this many more paints are known not to be enough.
    too_few: HashMap<Vec<bool>, usize>,
    best: Option<(f64, Vec<usize>)>,
    steps: u32,
}

impl Cover {
    /// Limits the comparison of equally small sets, so an unusual request cannot hang the tool.
    const MAX_STEPS: u32 = 200_000;

    fn new(errors: Vec<&Vec<Option<f64>>>, useful: &[usize]) -> Self {
        let rows = errors
            .into_iter()
            .map(|row| {
                let mut row: Vec<_> = useful.iter().filter_map(|c| Some((*c, row[*c]?))).collect();
                row.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
                row
            })
            .collect();
        Self {
            rows,
            too_few: HashMap::new(),
            best: None,
            steps: 0,
        }
    }

    fn solve(&mut self) -> Vec<usize> {
        let open = vec![false; self.rows.len()];
        let size = (1..self.rows.len()).find(|size| self.enough(&open, *size));
        self.steps = 0;
        self.compare(&open, size.unwrap_or(self.rows.len()), &mut Vec::new());
        self.best.take().map_or_else(Vec::new, |(_, set)| set)
    }

    fn error(row: &[(usize, f64)], candidate: usize) -> Option<f64> {
        row.iter()
            .find(|(c, _)| *c == candidate)
            .map(|(_, error)| *error)
    }

    /// The uncovered target with the fewest candidates.
    fn hardest(&self, covered: &[bool]) -> Option<usize> {
        (0..covered.len())
            .filter(|t| !covered[*t])
            .min_by_key(|t| self.rows[*t].len())
    }

    fn with(&self, covered: &[bool], candidate: usize) -> Vec<bool> {
        let covers = |row: &[(usize, f64)]| Self::error(row, candidate).is_some();
        covered
            .iter()
            .zip(&self.rows)
            .map(|(done, row)| *done || covers(row))
            .collect()
    }

    /// Uncovered targets that share no candidate each need their own paint.
    fn at_least(&self, covered: &[bool]) -> usize {
        let mut separate: Vec<usize> = Vec::new();
        for target in (0..covered.len()).filter(|t| !covered[*t]) {
            let shares = |other: &usize| {
                self.rows[*other]
                    .iter()
                    .any(|(c, _)| Self::error(&self.rows[target], *c).is_some())
            };
            if !separate.iter().any(shares) {
                separate.push(target);
            }
        }
        separate.len()
    }

    /// Whether `left` more paints can cover all remaining targets.
    fn enough(&mut self, covered: &[bool], left: usize) -> bool {
        let Some(target) = self.hardest(covered) else {
            return true;
        };
        if self
            .too_few
            .get(covered)
            .is_some_and(|known| left <= *known)
        {
            return false;
        }
        self.steps += 1;
        let possible = self.steps < Self::MAX_STEPS
            && self.at_least(covered) <= left
            && (0..self.rows[target].len()).any(|i| {
                let covered = self.with(covered, self.rows[target][i].0);
                self.enough(&covered, left - 1)
            });
        if !possible {
            self.too_few.insert(covered.to_vec(), left);
        }
        possible
    }

    /// Compares the sets of `left` more paints by total error, then by candidate order.
    fn compare(&mut self, covered: &[bool], left: usize, set: &mut Vec<usize>) {
        self.steps += 1;
        if self.best.is_some() && self.steps > Self::MAX_STEPS {
            return;
        }
        let closest = |row: &Vec<(usize, f64)>| {
            row.iter()
                .find(|(c, _)| set.contains(c))
                .map_or(f64::INFINITY, |(_, error)| *error)
        };
        let Some(target) = self.hardest(covered) else {
            let total: f64 = self.rows.iter().map(closest).sum();
            let mut sorted = set.clone();
            sorted.sort_unstable();
            let wins = self.best.as_ref().is_none_or(|(error, codes)| {
                total.total_cmp(error).then_with(|| sorted.cmp(codes)) == Ordering::Less
            });
            if wins {
                self.best = Some((total, sorted));
            }
            return;
        };
        let possible: f64 = self.rows.iter().map(|row| row[0].1).sum();
        if self
            .best
            .as_ref()
            .is_some_and(|(error, _)| possible > *error)
        {
            return;
        }
        for i in 0..self.rows[target].len() {
            let candidate = self.rows[target][i].0;
            let covered = self.with(covered, candidate);
            if self.enough(&covered, left - 1) {
                set.push(candidate);
                self.compare(&covered, left - 1, set);
                set.pop();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fewest_paints;

    /// Checks the pruned search against every possible set of paints.
    #[test]
    fn finds_the_same_sets_as_trying_every_set() {
        const PAINTS: usize = 9;
        let mut seed: u32 = 3;
        let mut random = |below: u32| {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (seed >> 16) % below
        };
        for round in 0..300 {
            let mut errors: Vec<Vec<Option<f64>>> = Vec::new();
            for _ in 0..1 + round % 8 {
                let mut row: Vec<_> = (0..PAINTS)
                    .map(|_| (random(3) == 0).then(|| f64::from(random(50)) / 16.0))
                    .collect();
                row[random(PAINTS as u32) as usize] = Some(1.0);
                errors.push(row);
            }
            let score = |set: &[usize]| {
                let closest = |row: &Vec<Option<f64>>| {
                    set.iter()
                        .filter_map(|c| row[*c])
                        .fold(f64::INFINITY, f64::min)
                };
                (set.len(), errors.iter().map(closest).sum::<f64>())
            };
            let best = (1_u32..1 << PAINTS)
                .map(|bits| {
                    (0..PAINTS)
                        .filter(|c| bits >> c & 1 == 1)
                        .collect::<Vec<_>>()
                })
                .map(|set| score(&set))
                .filter(|(_, total)| total.is_finite())
                .min_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)))
                .unwrap();
            assert_eq!(score(&fewest_paints(&errors)), best, "{errors:?}");
        }
    }
}
