//! One step of an area, while its recipe or colour is chosen.

use std::sync::Arc;

use paint_core::{
    advice::{Advice, Recipe},
    catalogue::{PaintRef, ResolvedPaint},
    edit::ProjectEdit,
    effects::Effect,
    plan::{PlanStep, RecipeFrom, Source, Step},
    project::{OwnRecipe, ProjectPicture, StepAt, StepRef, ToBuy},
    projects::{DataError, Stored},
    replan::{EffectChange, Replan},
};
use serde_json::{Value, json};

use super::{Choosing, FileProblem, MixProblem, Mixing, Part, ingredients, parts_of};
use crate::work::{Change, ProjectChange, Touched};

#[derive(Clone, Debug)]
pub enum StepProblem {
    Data(Arc<DataError>),
    File(FileProblem),
    /// This paint cannot be mixed, so it can only be used for a whole area.
    OnlyWholeArea(String),
    NoColour(String),
}

#[derive(Debug)]
pub struct StepView {
    pub at: StepAt,
    /// Another colour is being chosen.
    pub choosing: Option<Choosing>,
    pub problem: Option<StepProblem>,
    /// Number of the change that gives it another recipe or colour.
    pub saving: Option<u64>,
    pub mixing: Option<Mixing>,
}

impl StepView {
    pub fn new(at: StepAt) -> Self {
        Self {
            at,
            choosing: None,
            problem: None,
            saving: None,
            mixing: None,
        }
    }

    /// Nothing was saved. What the user entered stays.
    pub fn refused(&mut self, error: Arc<DataError>) {
        self.saving = None;
        match &mut self.mixing {
            Some(mixing) => mixing.problem = Some(MixProblem::Data(error)),
            None => self.problem = Some(StepProblem::Data(error)),
        }
    }
}

/// Only a paint that is not owned helps, and the user did not choose a recipe instead.
pub fn waits_for_paint(step: &PlanStep) -> bool {
    step.result.advice == Advice::Buy && step.recipe_from == RecipeFrom::Tool
}

/// The paints to buy that come closer to the colour of a step, or `None` if that is no question.
pub fn closer_paints(step: &PlanStep) -> Option<&[Recipe]> {
    let is_open = step.result.is_far() && !step.less_vivid && !step.done;
    is_open.then_some(&step.result.closer)
}

/// Whether the step is painted with this mix already. Not if it waits for a paint, because then
/// using the mix is a decision.
pub fn is_in_use(step: &PlanStep, parts: &[Part]) -> bool {
    let lowest = |parts: &[Part]| {
        let divisor = parts.iter().fold(0, |a, p| common_divisor(a, p.drops));
        let part = |p: &Part| {
            let paint = (p.paint.vendor.clone(), p.paint.code.clone());
            (paint, p.drops / divisor.max(1))
        };
        let mut parts: Vec<_> = parts.iter().map(part).collect();
        parts.sort();
        parts
    };
    let used = step.result.recommended.as_ref().map(parts_of);
    !waits_for_paint(step) && used.is_some_and(|used| lowest(&used) == lowest(parts))
}

fn common_divisor(a: u8, b: u8) -> u8 {
    if b == 0 { a } else { common_divisor(b, a % b) }
}

/// Gives the step this recipe.
pub fn recipe_change(now: &Arc<Stored>, at: &StepAt, parts: &[Part]) -> ProjectChange {
    let edit = ProjectEdit {
        recipes: vec![OwnRecipe {
            at: at.clone(),
            ingredients: ingredients(parts),
        }],
        ..Default::default()
    };
    ProjectChange {
        seen: now.clone(),
        touches: vec![Touched::Step(at.clone())],
        change: Change::Edit(Box::new(edit)),
    }
}

/// Lets the step wait for a paint to buy, pure or in a mix. `None` if all of it is owned.
pub fn buy_change(now: &Arc<Stored>, at: &StepAt, closer: &Recipe) -> Option<ProjectChange> {
    let edit = ProjectEdit {
        buy: vec![ToBuy::offered(at.clone(), closer)?],
        ..Default::default()
    };
    Some(ProjectChange {
        seen: now.clone(),
        touches: vec![Touched::Step(at.clone())],
        change: Change::Edit(Box::new(edit)),
    })
}

pub fn colour_at(picture: &ProjectPicture, at: [f64; 2]) -> Value {
    json!({ "picture": picture.label, "at": at })
}

/// The colour of a paint for one step. Fails for a paint that cannot give one.
pub fn colour_of(paint: &ResolvedPaint) -> Result<Value, StepProblem> {
    if !paint.mixable {
        return Err(StepProblem::OnlyWholeArea(paint.label()));
    }
    let colour = paint.colour().map(|colour| json!(colour));
    colour.ok_or_else(|| StepProblem::NoColour(paint.label()))
}

/// Gives the step another colour. The colours of the other steps stay, also where they were worked
/// out from the base or a step before them. `None` if the step is gone.
pub fn colour_change(now: &Arc<Stored>, at: &StepAt, colour: Value) -> Option<ProjectChange> {
    let name = at.of.area()?;
    let mut areas = now.project.areas.iter();
    let area = areas.find(|a| a.name() == name)?;
    area.steps.iter().find(|s| s.step == at.step)?;
    let input = &area.input;
    let mut colours = input.colours.clone();
    *colours.of_mut(at.step) = Some(colour);
    let is_measured = colours.base.is_none() && input.paint.is_none();
    let base_is_paint = input.paint.is_some() && at.step != Step::Base;
    for step in &area.steps {
        // Those in the picture stay by themselves, and a paint already is the colour of the base.
        let stays = is_measured && step.source == Source::Measured;
        if stays || (base_is_paint && step.step == Step::Base) {
            continue;
        }
        if let Some(own) = &step.original_colour {
            colours.of_mut(step.step).get_or_insert_with(|| json!(own));
        }
    }
    let mut fields = json!({ "name": area.name(), "colours": colours });
    if input.paint.is_some() && !base_is_paint {
        fields["paint"] = Value::Null;
    }
    let plan = Replan {
        areas: vec![serde_json::from_value(fields).expect("an object")],
        ..Default::default()
    };
    Some(ProjectChange {
        seen: now.clone(),
        touches: vec![Touched::Area(name.to_owned()), Touched::Step(at.clone())],
        change: Change::Paint {
            plan: Box::new(plan),
            repainted: vec![StepRef::area(name, Some(at.step))],
            recipes: Vec::new(),
        },
    })
}

/// Another colour for a step of an effect.
#[derive(Clone, Debug)]
pub enum StepColour {
    Given(Value),
    /// Used as it is if it cannot be mixed.
    Paint(PaintRef),
}

/// Gives a step of an effect another colour. Its other step stays.
pub fn effect_colour_change(
    now: &Arc<Stored>,
    effect: Effect,
    at: &StepAt,
    colour: StepColour,
) -> ProjectChange {
    let mut change = EffectChange::new(effect);
    match colour {
        StepColour::Given(colour) => {
            change.colours.insert(at.step, colour);
        }
        StepColour::Paint(paint) => {
            change.paints.insert(at.step, Some(paint));
        }
    }
    let plan = Replan {
        effects: vec![change],
        ..Default::default()
    };
    ProjectChange {
        seen: now.clone(),
        touches: vec![Touched::Effect(effect), Touched::Step(at.clone())],
        change: Change::Paint {
            plan: Box::new(plan),
            repainted: vec![StepRef {
                of: at.of.clone(),
                step: Some(at.step),
            }],
            recipes: Vec::new(),
        },
    }
}

#[cfg(test)]
mod tests {
    use paint_core::{
        catalogue::built_in,
        plan::Pictures,
        project::{Project, ProjectArea},
        projects::ProjectStore,
        shelf::Shelf,
    };

    use super::*;

    const STEPS: [&str; 3] = ["shadow", "base", "highlight"];

    /// An area whose steps have the colours 20, 40 and 60, from dark to light.
    fn stored(input: Value) -> Arc<Stored> {
        let steps = STEPS.iter().zip([20, 40, 60]).map(|(step, light)| {
            json!({
                "step": step, "done": false, "optional": false, "source": "measured",
                "original_colour": { "lab": [light, 0, 0] }, "aim": { "lab": [light, 0, 0] },
                "advice": "buy",
            })
        });
        let area: ProjectArea = serde_json::from_value(json!({
            "input": input, "steps": steps.collect::<Vec<_>>(), "share": 0.2,
            "share_estimated": false, "size": "normal", "several_colours": false,
        }))
        .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let project = Project::without_areas("Knight", None, &Pictures::default()).unwrap();
        let store = ProjectStore::new(dir.path());
        let mut stored = store.save_new(project, &Pictures::default(), None).unwrap();
        stored.project.areas = vec![area];
        Arc::new(stored)
    }

    fn at(step: Step) -> StepAt {
        StepAt::area("cloak", step)
    }

    fn light(value: i32) -> Value {
        json!({ "lab": [value as f64, 0.0, 0.0] })
    }

    /// The change of the area as text.
    fn change(stored: &Arc<Stored>, step: Step) -> String {
        let change = colour_change(stored, &at(step), json!("#123456")).unwrap();
        assert_eq!(
            change.touches,
            [Touched::Area("cloak".into()), Touched::Step(at(step))]
        );
        match change.change {
            Change::Paint { plan, .. } => format!("{:?}", plan.areas),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn another_colour_is_only_for_its_step() {
        // The others are still measured in the picture.
        let measured = stored(json!({ "name": "cloak" }));
        let text = change(&measured, Step::Highlight);
        assert!(text.contains("#123456") && !text.contains("lab"), "{text}");
        // A given base would change the others too, so they are given as well.
        let text = change(&measured, Step::Base);
        assert_eq!(text.matches("lab").count(), 2, "{text}");
        assert!(!text.contains("paint"), "{text}");
        // A paint of the base stays while another step changes.
        let painted = stored(json!({ "name": "cloak", "paint": { "code": "72.021" } }));
        let text = change(&painted, Step::Shadow);
        assert_eq!(text.matches("lab").count(), 1, "{text}");
        assert!(!text.contains("paint"), "{text}");
        let text = change(&painted, Step::Base);
        assert_eq!(text.matches("lab").count(), 2, "{text}");
        assert!(text.contains("\"paint\": Null"), "{text}");
        // One that was worked out from the step before it stays too.
        let mut worked_out = Arc::unwrap_or_clone(measured.clone());
        worked_out.project.areas[0].steps[2].source = Source::WorkedOut;
        let text = change(&Arc::new(worked_out), Step::Shadow);
        assert_eq!(text.matches("lab").count(), 1, "{text}");
        // What was given before stays as it was given.
        let given =
            json!({ "name": "cloak", "colours": { "base": light(41), "shadow": light(21) } });
        let text = change(&stored(given), Step::Highlight);
        assert!(text.contains("41.0") && text.contains("21.0"), "{text}");

        let gone = StepAt::area("cape", Step::Base);
        assert!(colour_change(&measured, &gone, light(1)).is_none());
    }

    #[test]
    fn a_paint_that_cannot_be_mixed_gives_no_colour() {
        let paints = Shelf::default().resolve(built_in());
        let of = |code: &str| {
            let paint = paints.iter().find(|p| p.is_same("Vallejo", code));
            colour_of(paint.unwrap())
        };
        assert!(of("72.021").is_ok());
        assert!(matches!(of("72.056"), Err(StepProblem::OnlyWholeArea(_))));
    }

    #[test]
    fn an_own_recipe_belongs_to_its_step() {
        let parts = [Part {
            paint: crate::work::PaintId {
                vendor: "Vallejo".into(),
                code: "72.021".into(),
            },
            drops: 2,
        }];
        let now = stored(json!({ "name": "cloak" }));
        let change = recipe_change(&now, &at(Step::Base), &parts);
        assert_eq!(change.touches, [Touched::Step(at(Step::Base))]);
        let Change::Edit(edit) = change.change else {
            panic!("not an edit");
        };
        assert_eq!(edit.recipes[0].ingredients[0].drops, 2.0);
    }

    #[test]
    fn a_refusal_is_told_where_the_user_is() {
        let error = || Arc::new(DataError::Changed { file: "x".into() });
        let mut view = StepView::new(at(Step::Base));
        view.saving = Some(1);
        view.refused(error());
        assert!(view.saving.is_none());
        assert!(matches!(view.problem, Some(StepProblem::Data(_))));
        let mut view = StepView::new(at(Step::Base));
        view.mixing = Some(Mixing::default());
        view.refused(error());
        assert!(view.problem.is_none());
        let problem = &view.mixing.unwrap().problem;
        assert!(matches!(problem, Some(MixProblem::Data(_))));
    }
}
