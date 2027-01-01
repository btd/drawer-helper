//! Plans the paints of a miniature: the steps of each area, a recipe for each, and what to buy.

use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

use crate::{
    advice::{
        self, Advice, Recipe, ShoppingList, Stock, Target, TargetResult, Wanted, confidence,
        find_paint, mixed_result, unmixable_result,
    },
    catalogue::{PaintRef, ResolvedPaint},
    colour::{Colour, Lab, delta_e},
    compromise::{add_closer, settle},
    effects::{Effect, HowMuch, Material},
    highlights::{Found, ROUNDING, Suggestion, with_chroma, worked_out},
    message::PictureProblem,
    mixer::PigmentMixer,
    model::{Drawn, ModelInput, ModelView, Shape},
    photo::Picture,
    places::{Placed as FromPlaces, Places, read_places},
    point::{ColourOrPoint, PointPicture, read_points},
    project::{Owner, StepAt},
    reference::{Outline, Reading, STEP_LIMIT, read_areas},
    relief::Relief,
    solver::{self, Choice, Mixable, Verdict},
    stl::Model,
};

/// Less vivid versions of a colour that the shelf cannot reach, as shares of its chroma.
const LESS_VIVID: [f64; 4] = [0.85, 0.7, 0.55, 0.4];
/// Base colours closer than this in lightness are hard to tell apart.
const ALIKE_LIGHTNESS: f64 = 5.0;

const NO_COLOURS: &str = "it is outlined in a view of a 3D model, which has no colours. Give paint, or colours.base as a value or as a point in another picture";
const EXAMPLE: &str = r#"{"name": "cloak", "outlines": [[[0.2, 0.3], [0.4, 0.3], [0.4, 0.8]]]}"#;

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlanRequest {
    /// Full path of a JPEG, PNG or WebP file on the user's computer. For one picture. Not together
    /// with pictures.
    #[serde(default)]
    pub picture: Option<PathBuf>,
    /// Several pictures of the same miniature. Each area names the one it is measured in.
    #[serde(default)]
    pub pictures: Vec<PictureInput>,
    /// The parts of the miniature to plan. Where outlines overlap, a pixel belongs to the last
    /// area, so list a belt after the cloak it lies on.
    #[serde(default)]
    #[schemars(length(min = 1))]
    pub areas: Vec<PlanArea>,
    /// Names of areas whose highlights the user wants to compare. For each there is one more image:
    /// the area with layers, with dry brush and with edges.
    #[serde(default)]
    #[schemars(length(max = 4))]
    pub show_highlights: Vec<String>,
}

/// Give either file or model.
#[derive(Clone, Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PictureInput {
    /// A short name of your choice, for example "back".
    #[serde(default)]
    pub label: String,
    /// Full path of a JPEG, PNG or WebP file on the user's computer.
    #[serde(default)]
    pub file: Option<PathBuf>,
    /// A view of a 3D model. Give its side or turn. Look at it with model_view first.
    #[serde(default)]
    pub model: Option<ModelInput>,
    #[serde(default)]
    pub kind: PictureKind,
}

#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum PictureKind {
    /// How the miniature should look: a render, box art or a painted model.
    #[default]
    Reference,
    /// A photo of the user's own model.
    OwnModel,
    /// How far the user got.
    Progress,
}

/// A view of a model that is drawn already.
#[derive(Clone, Debug)]
pub struct DrawnInput {
    pub label: String,
    pub kind: PictureKind,
    pub drawn: Drawn,
}

/// Needs outlines, a base colour or a paint.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlanArea {
    /// A different name for each area, for example "cloak".
    #[serde(default)]
    pub name: String,
    /// Label of the picture that the outlines belong to. Needed when there are several pictures.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<String>,
    /// One or more shapes. Each has at least 3 corners [x, y] as fractions from 0 to 1 of the
    /// upright picture. They need not follow the edges exactly, but stay inside rather than spill
    /// over.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub outlines: Vec<Outline>,
    /// Instead of outlines: strokes on the detail, which is then outlined along its edges. In a view
    /// of a 3D model along grooves, in other pictures along colours. Only the outlines are saved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub places: Option<Places>,
    /// Colours the user wants instead of those in the picture, as values or as places in a picture.
    /// Never your own estimate.
    #[serde(default, skip_serializing_if = "StepColours::is_empty")]
    pub colours: StepColours,
    /// A known paint to use. A mixable one is the base colour. One that cannot be mixed, such as a
    /// metallic, is used as it is. Not together with colours.base.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paint: Option<PaintRef>,
    /// The user's miniature here: textured (fur, folds, scales), flat (smooth plates), round (smooth
    /// and curved) or hard_edges (plates with sharp edges).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface: Option<Surface>,
    /// What it is meant to be made of. Decides which effects suit it. Leave it out if it is unclear.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material: Option<Material>,
    /// Only if the user chose the steps. Wins over every default.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "area_steps"
    )]
    #[schemars(with = "Option<Vec<AreaStep>>")]
    pub steps: Option<Vec<Step>>,
    /// Share of the whole miniature, above 0 and at most 1. Give it when only part of the miniature
    /// is planned, and for every area when they are in several pictures.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub share: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StepColours {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<ColourOrPoint>")]
    pub shadow: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<ColourOrPoint>")]
    pub base: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<ColourOrPoint>")]
    pub highlight: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<ColourOrPoint>")]
    pub dry_brush: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<ColourOrPoint>")]
    pub edges: Option<Value>,
}

/// In painting order.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    Shadow,
    Base,
    /// Layers: thin coats that get smaller towards the light.
    Highlight,
    DryBrush,
    Edges,
    /// The only step of a glaze, mud and blood.
    Main,
    /// The first step of chips and rust.
    Dark,
    /// Bare metal inside chips.
    Metal,
    /// The second step of rust.
    Light,
}

/// The steps that an area can have.
#[derive(Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum AreaStep {
    Shadow,
    Base,
    /// Layers: thin coats that get smaller towards the light.
    Highlight,
    DryBrush,
    Edges,
}

fn area_steps<'de, D: Deserializer<'de>>(from: D) -> Result<Option<Vec<Step>>, D::Error> {
    let steps = Option::<Vec<AreaStep>>::deserialize(from)?;
    let step = |step| match step {
        AreaStep::Shadow => Step::Shadow,
        AreaStep::Base => Step::Base,
        AreaStep::Highlight => Step::Highlight,
        AreaStep::DryBrush => Step::DryBrush,
        AreaStep::Edges => Step::Edges,
    };
    Ok(steps.map(|steps| steps.into_iter().map(step).collect()))
}

/// A value for each step of an area, in painting order.
pub(crate) type EachStep<T> = [T; Step::ALL.len()];

impl Step {
    /// Those of areas.
    pub const ALL: [Self; 5] = [
        Self::Shadow,
        Self::Base,
        Self::Highlight,
        Self::DryBrush,
        Self::Edges,
    ];
    /// The ways to put light on an area. They can be combined.
    pub const HIGHLIGHTS: [Self; 3] = [Self::Highlight, Self::DryBrush, Self::Edges];

    /// What is chosen for an area beside its base.
    pub const CHOICES: [Self; 4] = [Self::Shadow, Self::Highlight, Self::DryBrush, Self::Edges];

    pub fn is_highlight(self) -> bool {
        Self::HIGHLIGHTS.contains(&self)
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Shadow => "shadow",
            Self::Base => "base",
            Self::Highlight => "highlight",
            Self::DryBrush => "dry_brush",
            Self::Edges => "edges",
            Self::Main => "main",
            Self::Dark => "dark",
            Self::Metal => "metal",
            Self::Light => "light",
        }
    }

    /// For the user, as a heading.
    pub fn title(self) -> &'static str {
        match self {
            Self::Shadow => "Shadow",
            Self::Base => "Base",
            Self::Highlight => "Highlight · layers",
            Self::DryBrush => "Highlight · dry brush",
            Self::Edges => "Highlight · edges",
            Self::Main => "Main",
            Self::Dark => "Dark",
            Self::Metal => "Bare metal",
            Self::Light => "Light",
        }
    }

    /// How to put the paint on. `is_first`: nothing in the area is painted before it.
    pub fn how(self, is_first: bool) -> &'static str {
        match self {
            Self::Base if !is_first => "Over the shadow. Leave the hollows dark.",
            Self::Shadow | Self::Base => "Cover the whole area.",
            Self::Highlight => "Thin coats where light falls, each on a smaller place.",
            Self::DryBrush => "Wipe the brush almost dry, then brush lightly over raised parts.",
            Self::Edges => "Draw a thin line along the edges.",
            Self::Main | Self::Dark | Self::Metal | Self::Light => "",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Surface {
    /// Fur, folds, scales, smoke.
    Textured,
    /// Smooth plates and panels.
    Flat,
    /// Smooth cloth, skin.
    Round,
    /// Armour with details.
    HardEdges,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Size {
    Small,
    Normal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    Measured,
    Given,
    WorkedOut,
    /// The colour that an effect usually has. Nobody chose it.
    Usual,
}

/// Who picked the recipe of a step.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecipeFrom {
    #[default]
    Tool,
    /// The user, from the offered recipes.
    Alternative,
    /// The user's own.
    Own,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PlanWarning {
    SeveralColours,
    /// Neighbouring steps that cannot be told apart in the planned colours.
    StepsAlike(Vec<Step>),
    /// Steps that were left out, because they cannot be told apart from those before them.
    StepsLeftOut(Vec<Step>),
    ShareEstimated,
}

#[derive(Clone, Debug)]
pub struct PlanStep {
    pub step: Step,
    pub source: Source,
    pub optional: bool,
    /// The measured, given or worked-out colour. For a paint that cannot be mixed, the colour in
    /// the picture.
    pub original_colour: Option<Lab>,
    /// The recipe aims for a less vivid version of the original colour.
    pub less_vivid: bool,
    /// From the predicted colour to the original one.
    pub original_delta_e: Option<f64>,
    /// How the step will look. Missing when it is not known.
    pub planned_colour: Option<Lab>,
    /// Its target is the colour that the recipe aims for.
    pub result: TargetResult,
    /// Only steps of a project can be done or have a recipe the user picked.
    pub done: bool,
    pub recipe_from: RecipeFrom,
}

/// An effect with the recipes of its steps.
#[derive(Clone, Debug)]
pub struct EffectPlan {
    pub effect: Effect,
    pub how_much: HowMuch,
    /// In painting order.
    pub steps: Vec<PlanStep>,
    /// A gloss varnish is owned.
    pub has_gloss: bool,
}

impl EffectPlan {
    /// How to put the paint of a step on.
    pub fn how(&self, step: Step) -> &'static str {
        self.effect.how(step, self.has_gloss)
    }
}

#[derive(Clone, Debug)]
pub struct AreaPlan {
    pub name: String,
    /// Label of the picture it is measured in.
    pub picture: Option<String>,
    /// Only areas of a project have notes.
    pub note: Option<String>,
    pub surface: Option<Surface>,
    pub material: Option<Material>,
    pub share: f64,
    pub size: Size,
    /// In painting order.
    pub steps: Vec<PlanStep>,
    /// Steps that were left out, because they cannot be told apart from those before them.
    pub not_visible: Vec<Step>,
    /// What suits it. `None` in a saved project.
    pub suggestion: Option<Suggestion>,
    /// Someone chose its steps.
    pub is_chosen: bool,
    /// Different owned paints it uses.
    pub paints: Vec<ResolvedPaint>,
    pub warnings: Vec<PlanWarning>,
}

impl AreaPlan {
    /// The planned colour of the base, or of the first step if there is no base.
    pub fn base_colour(&self) -> Option<Lab> {
        let base = self.steps.iter().find(|s| s.step == Step::Base);
        base.or(self.steps.first())?.planned_colour
    }

    /// Whether it is painted with a paint that cannot be mixed.
    pub fn is_special(&self) -> bool {
        let is_special = |wanted: &Wanted| matches!(wanted, Wanted::Paint(p) if !p.mixable);
        let mut steps = self.steps.iter();
        steps.any(|s| is_special(&s.result.target.wanted))
    }

    /// The highlights it is painted with.
    pub fn highlights(&self) -> Vec<Step> {
        let steps = self.steps.iter().map(|s| s.step);
        steps.filter(|s| s.is_highlight()).collect()
    }

    /// The steps it has beside its base.
    pub fn chosen(&self) -> Vec<Step> {
        let steps = self.steps.iter().map(|s| s.step);
        steps.filter(|s| Step::CHOICES.contains(s)).collect()
    }

    /// The colours it is painted with. `None` if that of the base is not known.
    pub fn tones(&self) -> Option<Tones> {
        let of = |step| self.steps.iter().find(|s| s.step == step)?.planned_colour;
        Some(Tones {
            shadow: of(Step::Shadow),
            base: self.base_colour()?,
            highlight: of(Step::Highlight),
            dry_brush: of(Step::DryBrush),
            edges: of(Step::Edges),
        })
    }
}

/// The colours of an area on the miniature.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tones {
    pub shadow: Option<Lab>,
    pub base: Lab,
    pub highlight: Option<Lab>,
    pub dry_brush: Option<Lab>,
    pub edges: Option<Lab>,
}

impl Tones {
    /// The same lightness without colour.
    pub fn grey(self) -> Self {
        let grey = |c: Lab| Lab::new(c.l, 0.0, 0.0);
        Self {
            shadow: self.shadow.map(grey),
            base: grey(self.base),
            highlight: self.highlight.map(grey),
            dry_brush: self.dry_brush.map(grey),
            edges: self.edges.map(grey),
        }
    }

    /// Only one colour, whose light and shadow come from its shape.
    pub fn plain(base: Lab) -> Self {
        Self {
            shadow: None,
            base,
            highlight: None,
            dry_brush: None,
            edges: None,
        }
    }

    pub fn of(&self, step: Step) -> Option<Lab> {
        match step {
            Step::Shadow => self.shadow,
            Step::Base => Some(self.base),
            Step::Highlight => self.highlight,
            Step::DryBrush => self.dry_brush,
            Step::Edges => self.edges,
            Step::Main | Step::Dark | Step::Metal | Step::Light => None,
        }
    }

    /// Shadow, base and at most this highlight.
    pub(crate) fn with_only(&self, highlight: Option<Step>) -> Self {
        let own = |step| self.of(step).filter(|_| highlight == Some(step));
        Self {
            shadow: self.shadow,
            base: self.base,
            highlight: own(Step::Highlight),
            dry_brush: own(Step::DryBrush),
            edges: own(Step::Edges),
        }
    }

    pub(crate) fn set(&mut self, step: Step, colour: Option<Lab>) {
        match (step, colour) {
            (Step::Shadow, _) => self.shadow = colour,
            (Step::Base, Some(colour)) => self.base = colour,
            (Step::Base, None) => {}
            (Step::Highlight, _) => self.highlight = colour,
            (Step::DryBrush, _) => self.dry_brush = colour,
            (Step::Edges, _) => self.edges = colour,
            (Step::Main | Step::Dark | Step::Metal | Step::Light, _) => {}
        }
    }

    pub fn has_highlights(&self) -> bool {
        Step::HIGHLIGHTS
            .into_iter()
            .any(|step| self.of(step).is_some())
    }

    /// The colours it has, in painting order.
    pub fn all(&self) -> impl Iterator<Item = (Step, Lab)> {
        let steps = Step::ALL.into_iter();
        steps.filter_map(|step| Some((step, self.of(step)?)))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct NotPlanned {
    pub name: String,
    pub message: String,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct TakeFromShelf {
    pub needed: Vec<ResolvedPaint>,
    pub optional: Vec<ResolvedPaint>,
}

/// An area as it is outlined in the picture.
#[derive(Clone, Debug)]
pub struct Outlined {
    pub name: String,
    pub outlines: Vec<Outline>,
    pub planned: bool,
}

/// A picture with the areas that are measured in it.
#[derive(Clone, Debug)]
pub struct PlanPicture {
    pub label: String,
    pub picture: Picture,
    pub outlined: Vec<Outlined>,
    /// Only for a new picture of a model.
    pub model: Option<OfModel>,
}

#[derive(Clone, Debug)]
pub struct PaintPlan {
    pub pictures: Vec<PlanPicture>,
    /// Pictures that were given twice.
    pub same_pictures: Vec<SamePicture>,
    /// Pictures with places that colours were read from.
    pub points: Vec<PointPicture>,
    /// Areas that were outlined from places.
    pub from_places: Vec<FromPlaces>,
    pub areas: Vec<AreaPlan>,
    /// Only a project has effects.
    pub effects: Vec<EffectPlan>,
    pub not_planned: Vec<NotPlanned>,
    pub shopping_list: ShoppingList,
    pub take_from_shelf: TakeFromShelf,
    /// Names of areas whose planned base colours have nearly the same lightness.
    pub alike: Vec<Vec<String>>,
    /// How many paints the recipes could use.
    pub mixable_count: usize,
    /// Owned paints that could be mixed if they had a colour value.
    pub without_colour: Vec<ResolvedPaint>,
}

/// A picture whose file is already there under a label that is used instead.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SamePicture {
    pub label: String,
    pub kept_as: String,
}

/// An opened picture. One that was saved before may have become unreadable.
#[derive(Clone, Debug)]
pub struct Labelled {
    pub label: String,
    pub kind: PictureKind,
    pub id: String,
    pub picture: Result<Picture, PictureProblem>,
    /// Only for a picture of a model.
    pub model: Option<OfModel>,
}

/// The view of a model that a picture shows.
#[derive(Clone, Debug)]
pub struct OfModel {
    pub view: ModelView,
    /// The content of the shape file, if it is new.
    pub shape: Option<Vec<u8>>,
}

impl OfModel {
    /// Where highlights lie in a new picture. `None` if its shape is not known.
    pub fn relief(&self) -> Option<Relief> {
        let shape = Shape::read(self.shape.as_ref()?).ok()?;
        Some(Relief::of_shape(&shape, self.view.zoom.unwrap_or(1.0)))
    }
}

/// Folder and files of a model, and what is in them.
type OpenModel = ((Option<PathBuf>, Option<Vec<String>>), Model);

/// The pictures that areas can be measured in, each file once.
#[derive(Clone, Debug, Default)]
pub struct Pictures {
    pub list: Vec<Labelled>,
    pub same: Vec<SamePicture>,
}

/// Label of a picture that was given without one.
const ONLY_PICTURE: &str = "reference";
pub const LONGEST_LABEL: usize = 60;

pub(crate) fn same_name(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

pub(crate) fn check_label(label: &str) -> Result<(), String> {
    let length = label.trim().chars().count();
    if length == 0 {
        return Err("a picture has no label. Give each a short one, for example \"back\"".into());
    }
    if length > LONGEST_LABEL {
        return Err(format!(
            "the label \"{label}\" is too long. Use at most {LONGEST_LABEL} characters"
        ));
    }
    Ok(())
}

impl Pictures {
    fn one(file: &Path) -> Result<Self, String> {
        let mut pictures = Self::default();
        pictures.add(ONLY_PICTURE, file, PictureKind::Reference)?;
        Ok(pictures)
    }

    pub fn add_all(&mut self, inputs: &[PictureInput]) -> Result<(), String> {
        let mut last = None;
        for (index, input) in inputs.iter().enumerate() {
            let mut others = inputs[..index].iter();
            if others.any(|other| same_name(&other.label, &input.label)) {
                return Err(format!(
                    "the label \"{}\" is used for two pictures. Choose another label",
                    input.label.trim()
                ));
            }
            check_label(&input.label)?;
            let problem = |text: String| format!("picture \"{}\": {text}", input.label.trim());
            match (&input.file, &input.model) {
                (Some(file), None) => self.add(&input.label, file, input.kind)?,
                (None, Some(model)) => {
                    let drawn = self.draw(model, &mut last).map_err(problem)?;
                    self.add_drawn(&input.label, input.kind, drawn)?;
                }
                (Some(_), Some(_)) => {
                    return Err(problem("give file or model, not both".into()));
                }
                (None, None) => {
                    return Err(problem(
                        "give the path of a file, or a view of a model".into(),
                    ));
                }
            }
        }
        Ok(())
    }

    /// The view of the newest picture of a model.
    pub fn newest_model(&self) -> Option<&ModelView> {
        let mut newest = self.list.iter().rev();
        newest.find_map(|p| Some(&p.model.as_ref()?.view))
    }

    /// `last` keeps the model for the next view of it.
    fn draw(&self, input: &ModelInput, last: &mut Option<OpenModel>) -> Result<Drawn, String> {
        if input.side.is_none() && input.turn.is_none() {
            return Err("the view of a model needs side or turn".into());
        }
        let input = match input.folder {
            Some(_) => input.clone(),
            None => input.with_known(self.newest_model()),
        };
        let files = (input.folder.clone(), input.files.clone());
        let model = match last.take() {
            Some((known, model)) if known == files => model,
            _ => input.open()?,
        };
        let view = input.view(&model)?;
        Ok(last.insert((files, model)).1.picture(&view))
    }

    fn add(&mut self, label: &str, file: &Path, kind: PictureKind) -> Result<(), String> {
        self.add_opened(label, kind, Picture::open(file)?, None)
    }

    pub fn add_drawn(
        &mut self,
        label: &str,
        kind: PictureKind,
        drawn: Drawn,
    ) -> Result<(), String> {
        let model = OfModel {
            view: drawn.view,
            shape: Some(drawn.shape),
        };
        self.add_opened(label, kind, drawn.picture, Some(model))
    }

    fn add_opened(
        &mut self,
        label: &str,
        kind: PictureKind,
        picture: Picture,
        model: Option<OfModel>,
    ) -> Result<(), String> {
        check_label(label)?;
        let label = label.trim();
        if let Some(known) = self.list.iter_mut().find(|p| p.id == picture.id) {
            self.same.push(SamePicture {
                label: label.to_owned(),
                kept_as: known.label.clone(),
            });
            known.picture = Ok(picture);
            known.model = model.or(known.model.take());
            return Ok(());
        }
        if self.list.iter().any(|p| same_name(&p.label, label)) {
            return Err(format!(
                "another picture already has the label \"{label}\". Choose another label"
            ));
        }
        self.list.push(Labelled {
            label: label.to_owned(),
            kind,
            id: picture.id.clone(),
            picture: Ok(picture),
            model,
        });
        Ok(())
    }

    pub(crate) fn find(&self, label: &str) -> Option<usize> {
        let by = |wanted: &str| self.list.iter().position(|p| same_name(&p.label, wanted));
        by(label).or_else(|| {
            let known = self.same.iter().find(|s| same_name(&s.label, label))?;
            by(&known.kept_as)
        })
    }

    fn labels(&self) -> String {
        let labels: Vec<_> = self.list.iter().map(|p| p.label.as_str()).collect();
        labels.join(", ")
    }

    /// The picture with this label, or the only one. `none` and `unclear` say what is wrong without
    /// a label.
    pub(crate) fn named(
        &self,
        label: Option<&str>,
        none: &str,
        unclear: &str,
    ) -> Result<usize, String> {
        match (label, self.list.len()) {
            (Some(label), _) => self.find(label).ok_or_else(|| {
                format!(
                    "there is no picture \"{label}\". Use one of: {}",
                    self.labels()
                )
            }),
            (None, 1) => Ok(0),
            (None, 0) => Err(none.into()),
            (None, _) => Err(format!(
                "{unclear}. Set picture to one of: {}",
                self.labels()
            )),
        }
    }

    /// The picture that an area is measured in. `None` if it has no outlines.
    fn place(&self, area: &PlanArea) -> Result<Option<usize>, String> {
        if area.outlines.is_empty() {
            return Ok(None);
        }
        let place = self.named(
            area.picture.as_deref(),
            "it has outlines, but there is no picture",
            "it does not say which picture its outlines belong to",
        )?;
        Ok(Some(place))
    }
}

impl PlanArea {
    fn check_steps(&self) -> Result<(), String> {
        let Some(steps) = &self.steps else {
            return Ok(());
        };
        if steps.is_empty() {
            return Err(format!(
                "steps is empty. Name at least one of {}, or leave it out. [\"base\"] is one colour",
                step_names(&Step::ALL)
            ));
        }
        for step in Step::ALL {
            if self.colours.of(step).is_some() && !steps.contains(&step) {
                let step = step.name();
                return Err(format!(
                    "it has a colour for {step}, but {step} is not in steps. Add {step} to steps, or remove the colour"
                ));
            }
        }
        Ok(())
    }
}

impl PlanRequest {
    pub fn open(&self) -> Result<Pictures, String> {
        match (&self.picture, self.pictures.as_slice()) {
            (Some(_), [_, ..]) => Err("give picture or pictures, not both".into()),
            (Some(file), []) => Pictures::one(file),
            (None, []) => Err(
                "no picture given. Give picture, or pictures with a label and a file each".into(),
            ),
            (None, several) => {
                let mut pictures = Pictures::default();
                pictures.add_all(several)?;
                Ok(pictures)
            }
        }
    }
}

/// The same request and shelf always give the same plan.
pub fn plan<M: PigmentMixer>(
    mixer: &M,
    paints: &[ResolvedPaint],
    request: &PlanRequest,
) -> Result<PaintPlan, String> {
    check_areas(&request.areas)?;
    let mut pictures = request.open()?;
    let mut areas = request.areas.clone();
    let points = read_points(&mut areas, &mut pictures, |label| label.picture.clone())?;
    let from_places = read_places(
        &mut areas,
        &mut pictures,
        |label| label.picture.clone(),
        Labelled::new_shape,
    )?;
    let mut plan = plan_in(mixer, paints, &areas, &pictures)?;
    plan.points = points;
    plan.from_places = from_places;
    Ok(plan)
}

/// Plans with pictures that are already open and colours that are values.
pub fn plan_in<M: PigmentMixer>(
    mixer: &M,
    paints: &[ResolvedPaint],
    areas: &[PlanArea],
    pictures: &Pictures,
) -> Result<PaintPlan, String> {
    check_areas(areas)?;
    let measured = measure(areas, pictures, &[])?;
    let found = find_surfaces(areas, pictures, &measured, |labelled| {
        labelled.new_shape().ok().flatten()
    });
    let (results, shopping_list) = solve_areas(mixer, paints, areas, pictures, &measured, &found);
    let mut shown: Vec<PlanPicture> = Vec::new();
    for (index, labelled) in pictures.list.iter().enumerate() {
        let outlined: Vec<_> = areas
            .iter()
            .zip(&results)
            .zip(&measured.readings)
            .filter(|(_, reading)| {
                matches!(reading, Some(Placed { picture, reading: Ok(_) }) if *picture == Some(index))
            })
            .map(|((area, result), _)| Outlined {
                name: area.name.trim().to_owned(),
                outlines: area.outlines.clone(),
                planned: result.is_ok(),
            })
            .collect();
        let only = pictures.list.len() == 1;
        if let Ok(picture) = &labelled.picture
            && (only || !outlined.is_empty())
        {
            shown.push(PlanPicture {
                label: labelled.label.clone(),
                picture: picture.clone(),
                outlined,
                model: labelled.model.clone(),
            });
        }
    }
    let mut planned = Vec::new();
    let mut not_planned = Vec::new();
    for (area, result) in areas.iter().zip(results) {
        match result {
            Ok(area) => planned.push(area),
            Err(message) => not_planned.push(NotPlanned {
                name: area.name.trim().to_owned(),
                message,
            }),
        }
    }
    if planned.is_empty() {
        return Err(problems(&not_planned));
    }
    let mut plan = PaintPlan::new(shown, planned, Vec::new(), shopping_list, paints);
    plan.same_pictures = pictures.same.clone();
    plan.not_planned = not_planned;
    Ok(plan)
}

pub(crate) fn problems(not_planned: &[NotPlanned]) -> String {
    let reasons: Vec<_> = not_planned
        .iter()
        .map(|n| format!("{}: {}", n.name, n.message))
        .collect();
    reasons.join("\n")
}

impl PaintPlan {
    /// Works out everything that follows from the areas and the shelf.
    pub(crate) fn new(
        pictures: Vec<PlanPicture>,
        areas: Vec<AreaPlan>,
        effects: Vec<EffectPlan>,
        shopping_list: ShoppingList,
        paints: &[ResolvedPaint],
    ) -> Self {
        Self {
            pictures,
            same_pictures: Vec::new(),
            points: Vec::new(),
            from_places: Vec::new(),
            alike: alike(&areas),
            take_from_shelf: take_from_shelf(&areas, &effects, paints),
            areas,
            effects,
            not_planned: Vec::new(),
            shopping_list,
            mixable_count: Stock::new(paints).usable.len(),
            without_colour: advice::without_colour(paints),
        }
    }

    /// The steps of an area or effect. Empty if it is not there.
    pub fn steps_of(&self, of: &Owner) -> &[PlanStep] {
        let steps = match of {
            Owner::Area(name) => {
                let area = self.areas.iter().find(|a| a.name == *name);
                area.map(|a| &a.steps)
            }
            Owner::Effect(effect) => {
                let effect = self.effects.iter().find(|e| e.effect == *effect);
                effect.map(|e| &e.steps)
            }
        };
        steps.map_or(&[], Vec::as_slice)
    }

    pub fn step(&self, at: &StepAt) -> Option<&PlanStep> {
        self.steps_of(&at.of).iter().find(|s| s.step == at.step)
    }

    /// Leaves only one area and its picture, or one effect.
    pub fn only(&self, of: &Owner) -> Self {
        let mut plan = self.clone();
        plan.effects.retain(|e| *of == Owner::Effect(e.effect));
        plan.areas.retain(|a| of.is_area(&a.name));
        for picture in &mut plan.pictures {
            picture.outlined.retain(|o| of.is_area(&o.name));
        }
        plan.pictures.retain(|p| !p.outlined.is_empty());
        plan
    }
}

/// An area with outlines: where it is and what the picture shows there.
#[derive(Clone, Debug)]
pub(crate) struct Placed {
    /// Missing if the area does not name a known picture.
    pub picture: Option<usize>,
    pub reading: Result<Reading, String>,
}

/// What is known about the areas before any recipe is searched.
pub(crate) struct Measured {
    pub readings: Vec<Option<Placed>>,
    pub shares: Vec<Share>,
}

/// `saved` holds the shares that areas of a project already have, or is empty.
pub(crate) fn measure(
    areas: &[PlanArea],
    pictures: &Pictures,
    saved: &[Option<SavedShare>],
) -> Result<Measured, String> {
    let mut readings: Vec<Option<Placed>> = areas
        .iter()
        .map(|area| match pictures.place(area) {
            Ok(None) => None,
            Ok(picture) => Some(Placed {
                picture,
                reading: Err(String::new()),
            }),
            Err(problem) => Some(Placed {
                picture: None,
                reading: Err(problem),
            }),
        })
        .collect();
    for (index, labelled) in pictures.list.iter().enumerate() {
        let (mut own, outlines): (Vec<_>, Vec<_>) = readings
            .iter_mut()
            .zip(areas)
            .filter_map(|(placed, area)| Some((placed.as_mut()?, area)))
            .filter(|(placed, _)| placed.picture == Some(index))
            .map(|(placed, area)| (placed, (area.name.trim(), area.outlines.as_slice())))
            .unzip();
        match &labelled.picture {
            Ok(_) if own.is_empty() => {}
            Ok(picture) => {
                for (placed, reading) in own.iter_mut().zip(read_areas(picture, &outlines)) {
                    placed.reading = reading;
                }
            }
            Err(problem) => {
                for placed in &mut own {
                    placed.reading = Err(problem.to_string());
                }
            }
        }
    }
    let shares = match saved {
        [] => shares(areas, &readings, &vec![None; areas.len()])?,
        // Saved shares may leave nothing for a new area. Then all are measured again.
        saved => shares(areas, &readings, saved)
            .or_else(|_| shares(areas, &readings, &vec![None; areas.len()]))?,
    };
    Ok(Measured { readings, shares })
}

/// What the shapes say about each area. `shape` opens that of a picture of a model.
pub(crate) fn find_surfaces(
    areas: &[PlanArea],
    pictures: &Pictures,
    measured: &Measured,
    shape: impl Fn(&Labelled) -> Option<Shape>,
) -> Vec<Option<Found>> {
    let mut found = vec![None; areas.len()];
    for (index, labelled) in pictures.list.iter().enumerate() {
        let Some(model) = &labelled.model else {
            continue;
        };
        let is_here = |placed: &Option<Placed>| {
            let placed = placed.as_ref().filter(|p| p.reading.is_ok());
            placed.is_some_and(|p| p.picture == Some(index))
        };
        let all = areas.iter().zip(&measured.readings).zip(&mut found);
        let own: Vec<_> = all.filter(|((_, placed), _)| is_here(placed)).collect();
        if own.is_empty() {
            continue;
        }
        if let Some(shape) = shape(labelled) {
            for ((area, _), found) in own {
                *found = Found::of(&shape, model.view.zoom.unwrap_or(1.0), &area.outlines);
            }
        }
    }
    found
}

/// One plan or problem for each area.
pub(crate) fn solve_areas<M: PigmentMixer>(
    mixer: &M,
    paints: &[ResolvedPaint],
    areas: &[PlanArea],
    pictures: &Pictures,
    measured: &Measured,
    found: &[Option<Found>],
) -> (Vec<Result<AreaPlan, String>>, ShoppingList) {
    let all = areas.iter().zip(&measured.readings).zip(&measured.shares);
    let drafts: Vec<Result<Draft, String>> = all
        .zip(found)
        .map(|(((area, placed), share), found)| {
            let reading = placed.as_ref().map(|p| p.reading.clone());
            let index = placed.as_ref().and_then(|p| p.picture);
            let has_colours = index.is_none_or(|i| pictures.list[i].model.is_none());
            let mut draft = Draft::new(area, reading, has_colours, *share, *found, paints)?;
            draft.picture = index.map(|i| pictures.list[i].label.clone());
            Ok(draft)
        })
        .collect();
    let stock = Stock::new(paints);
    let planned: Vec<&Draft> = drafts.iter().flatten().collect();
    let mut results = solve(mixer, &stock, &planned);
    let shopping_list = advice::shopping_list(&mut results, &stock);
    add_closer(mixer, &stock, &mut results);
    let mut results = results.into_iter();
    let areas = drafts
        .into_iter()
        .map(|draft| {
            let draft = draft?;
            let own: Vec<_> = results.by_ref().take(draft.steps.len()).collect();
            Ok(draft.finish(own, paints))
        })
        .collect();
    (areas, shopping_list)
}

fn check_areas(areas: &[PlanArea]) -> Result<(), String> {
    if areas.is_empty() {
        return Err(format!("no areas given. Example of an area: {EXAMPLE}"));
    }
    check_names(areas)
}

pub(crate) fn check_names(areas: &[PlanArea]) -> Result<(), String> {
    let example = format!("Example of an area: {EXAMPLE}");
    let mut seen = HashSet::new();
    for (index, area) in areas.iter().enumerate() {
        let name = area.name.trim();
        if name.is_empty() {
            return Err(format!("area {} has no name. {example}", index + 1));
        }
        if !seen.insert(name.to_lowercase()) {
            return Err(format!(
                "the name \"{name}\" is used twice. Give each area its own name. {example}"
            ));
        }
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Share {
    pub value: f64,
    pub estimated: bool,
}

/// The share of an area in a project.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SavedShare {
    pub value: f64,
    /// Use it even if the picture shows how large the area is.
    pub keep: bool,
}

/// The picture with most areas of unknown share. Pixels can be compared in one picture only.
fn main_picture(unknown: impl Iterator<Item = usize>) -> Option<usize> {
    let mut counts: Vec<usize> = Vec::new();
    for picture in unknown {
        counts.resize(counts.len().max(picture + 1), 0);
        counts[picture] += 1;
    }
    let most = *counts.iter().max()?;
    counts.iter().position(|count| *count == most)
}

/// The part of the miniature that each area covers. An area that is not planned may have no
/// meaningful share.
fn shares(
    areas: &[PlanArea],
    readings: &[Option<Placed>],
    saved: &[Option<SavedShare>],
) -> Result<Vec<Share>, String> {
    for area in areas {
        if let Some(share) = area.share
            && !(share > 0.0 && share <= 1.0)
        {
            return Err(format!(
                "the share of \"{}\" is {share}. Give a share of the whole miniature above 0 and at most 1, for example 0.03 for a belt",
                area.name.trim()
            ));
        }
    }
    // The picture and size of areas whose share is not known. An area with a saved share counts
    // even if its picture cannot be read any more, so that the main picture stays the same.
    let unknown: Vec<Option<(usize, Option<usize>)>> = areas
        .iter()
        .zip(readings)
        .zip(saved)
        .map(|((area, placed), saved)| {
            let placed = placed.as_ref()?;
            let pixels = placed.reading.as_ref().ok().map(|r| r.pixels);
            let known = area.share.is_some() || saved.is_some_and(|s| s.keep);
            let counts = !known && (pixels.is_some() || saved.is_some());
            counts.then_some((placed.picture?, pixels))
        })
        .collect();
    let main = main_picture(unknown.iter().flatten().map(|(picture, _)| *picture));
    let pixels: Vec<Option<usize>> = unknown
        .into_iter()
        .map(|u| u.filter(|(picture, _)| Some(*picture) == main)?.1)
        .collect();
    let fixed: Vec<Option<f64>> = areas
        .iter()
        .zip(&pixels)
        .zip(saved)
        .map(|((area, pixels), saved)| {
            let saved = saved.filter(|_| pixels.is_none()).map(|s| s.value);
            area.share.or(saved)
        })
        .collect();
    let given: f64 = fixed.iter().flatten().sum();
    if given > 1.0 + ROUNDING {
        return Err(format!(
            "the given shares add up to {given:.2}, but all areas together are at most 1. Lower them"
        ));
    }
    let without: Vec<_> = areas
        .iter()
        .zip(&pixels)
        .filter(|(_, pixels)| pixels.is_some())
        .map(|(area, _)| format!("\"{}\"", area.name.trim()))
        .collect();
    if given > 1.0 - ROUNDING && !without.is_empty() {
        return Err(format!(
            "the given shares add up to {given:.2}, so nothing is left for {}. Lower them, or give these areas a share too",
            without.join(", ")
        ));
    }
    let all: usize = pixels.iter().flatten().sum();
    let known: Vec<Option<f64>> = fixed
        .iter()
        .zip(&pixels)
        .map(|(fixed, pixels)| {
            let measured = || Some((1.0 - given) * (*pixels)? as f64 / all as f64);
            fixed.or_else(measured)
        })
        .collect();
    let count = known.iter().flatten().count();
    let average = match count {
        0 => 1.0,
        _ => known.iter().flatten().sum::<f64>() / count as f64,
    };
    let share = |known: Option<f64>| Share {
        value: known.unwrap_or(average),
        estimated: known.is_none(),
    };
    Ok(known.into_iter().map(share).collect())
}

/// A step before its recipe is known.
struct Wish {
    step: Step,
    source: Source,
    original: Option<Lab>,
    wanted: Wanted,
}

/// An area whose steps are chosen.
struct Draft {
    name: String,
    picture: Option<String>,
    surface: Option<Surface>,
    material: Option<Material>,
    share: f64,
    suggestion: Suggestion,
    is_chosen: bool,
    steps: Vec<Wish>,
    not_visible: Vec<Step>,
    warnings: Vec<PlanWarning>,
    /// The colour in the picture.
    seen: Option<Lab>,
}

impl Draft {
    /// A picture of a model has no colours. An outline in it only tells how large the area is.
    fn new(
        area: &PlanArea,
        reading: Option<Result<Reading, String>>,
        has_colours: bool,
        share: Share,
        found: Option<Found>,
        paints: &[ResolvedPaint],
    ) -> Result<Self, String> {
        let reading = reading.transpose()?;
        let colours = area.colours.read()?;
        let has_base = area.colours.base.is_some();
        let paint = match &area.paint {
            Some(_) if has_base => {
                return Err("it has both a base colour and a paint. Remove one of them".into());
            }
            Some(paint) => Some(find_paint(paints, paint)?.clone()),
            None => None,
        };
        if !has_colours && paint.is_none() && !has_base {
            return Err(NO_COLOURS.into());
        }
        let reading = reading.filter(|_| has_colours);
        if reading.is_none() && paint.is_none() && !has_base {
            return Err(format!(
                "it needs outlines, a base colour or a paint. For example {EXAMPLE}"
            ));
        }
        area.check_steps()?;
        // In a picture of a model, the first area that is outlined is compared with the model.
        let share_of_all = (!share.estimated).then_some(share.value);
        let known = area.share.or(share_of_all.filter(|_| found.is_none()));
        let is_special = paint.as_ref().is_some_and(|p| !p.mixable);
        let suggestion = Suggestion::of(is_special, known, area.surface, found);
        let mut draft = Self {
            name: area.name.trim().to_owned(),
            picture: None,
            surface: area.surface,
            material: area.material,
            share: share.value,
            suggestion,
            is_chosen: area.steps.is_some(),
            steps: Vec::new(),
            not_visible: Vec::new(),
            warnings: Vec::new(),
            seen: reading.as_ref().map(|r| r.base.colour),
        };
        draft.choose_steps(area.steps.as_deref(), colours, paint, reading.as_ref())?;
        if share.estimated {
            draft.warnings.push(PlanWarning::ShareEstimated);
        }
        Ok(draft)
    }

    fn choose_steps(
        &mut self,
        chosen: Option<&[Step]>,
        colours: EachStep<Option<Lab>>,
        paint: Option<ResolvedPaint>,
        reading: Option<&Reading>,
    ) -> Result<(), String> {
        let [_, own_base, ..] = colours;
        let special = paint.as_ref().filter(|p| !p.mixable);
        let given_base = own_base.or(paint.as_ref().and_then(ResolvedPaint::lab));
        let measured = reading.filter(|_| given_base.is_none() && special.is_none());
        let base = given_base.or(measured.map(|r| r.base.colour));
        if base.is_none() && special.is_none() {
            return Err("it has no base colour".into());
        }
        let mut suggested = self.suggestion.suggested.clone();
        let mut given = Step::ALL.into_iter().zip(&colours);
        let has_given = given.any(|(step, colour)| step.is_highlight() && colour.is_some());
        suggested.push(Step::Base);
        if suggested.len() > 1 || has_given {
            suggested.push(Step::Shadow);
        }
        // Each highlight is lighter than everything before it.
        let mut lightest = base;
        for (step, given) in Step::ALL.into_iter().zip(colours) {
            let wanted = match chosen {
                Some(chosen) => chosen.contains(&step),
                None => given.is_some() || suggested.contains(&step),
            };
            if !wanted {
                continue;
            }
            if step == Step::Base
                && let Some(paint) = special
            {
                self.steps.push(Wish {
                    step,
                    source: Source::Given,
                    original: self.seen,
                    wanted: Wanted::Paint(paint.clone()),
                });
                continue;
            }
            let seen = measured.and_then(|r| match step {
                Step::Shadow => r.shadow.map(|t| t.colour),
                Step::Base => Some(r.base.colour),
                Step::Highlight => r.highlight.map(|t| t.colour),
                _ => None,
            });
            let given = given.or(given_base.filter(|_| step == Step::Base));
            let (source, original) = if let Some(colour) = given {
                (Source::Given, colour)
            } else if let Some(colour) = seen {
                (Source::Measured, colour)
            } else {
                let Some((base, lightest)) = base.zip(lightest) else {
                    let paint = paint.as_ref().map(ResolvedPaint::label).unwrap_or_default();
                    let step = step.name();
                    return Err(format!(
                        "the colour of {paint} is not known, so its {step} cannot be worked out. Give colours.{step}"
                    ));
                };
                let Some(colour) = worked_out(base, lightest, step) else {
                    self.not_visible.push(step);
                    continue;
                };
                (Source::WorkedOut, colour)
            };
            if step.is_highlight() && lightest.is_none_or(|l| original.l > l.l) {
                lightest = Some(original);
            }
            self.steps.push(Wish {
                step,
                source,
                original: Some(original),
                wanted: match &paint {
                    Some(paint) if step == Step::Base => Wanted::Paint(paint.clone()),
                    _ => Wanted::Colour(original),
                },
            });
        }
        if self.steps.is_empty() {
            return Err(format!(
                "its {} cannot be told apart from the base. Add base to steps",
                step_names(&self.not_visible)
            ));
        }
        if self.steps.iter().any(|s| s.source == Source::Measured)
            && reading.is_some_and(|r| r.several_colours)
        {
            self.warnings.push(PlanWarning::SeveralColours);
        }
        if !self.not_visible.is_empty() {
            let left_out = self.not_visible.clone();
            self.warnings.push(PlanWarning::StepsLeftOut(left_out));
        }
        Ok(())
    }

    fn finish(self, results: Vec<TargetResult>, paints: &[ResolvedPaint]) -> AreaPlan {
        let steps: Vec<PlanStep> = self
            .steps
            .into_iter()
            .zip(results)
            .map(|(wish, result)| {
                let predicted = result.recommended.as_ref().map(|r| r.predicted);
                let bought = || result.suggested.as_ref()?.paint.lab();
                let special = |paint: &ResolvedPaint| {
                    paint
                        .measured_colour
                        .as_ref()
                        .map(Colour::lab)
                        .or(self.seen)
                };
                let planned_colour = match &result.target.wanted {
                    Wanted::Paint(paint) if !paint.mixable => special(paint),
                    _ => predicted.or_else(bought),
                };
                let aim = result.target.lab();
                PlanStep {
                    step: wish.step,
                    source: wish.source,
                    optional: false,
                    original_colour: wish.original,
                    less_vivid: result.verdict.is_some() && aim != wish.original,
                    original_delta_e: wish.original.zip(predicted).map(|(a, b)| delta_e(a, b)),
                    planned_colour,
                    result,
                    done: false,
                    recipe_from: RecipeFrom::Tool,
                }
            })
            .collect();
        let mut warnings = self.warnings;
        warnings.extend(steps_alike(&steps));
        AreaPlan {
            name: self.name,
            picture: self.picture,
            note: None,
            surface: self.surface,
            material: self.material,
            share: self.share,
            size: self.suggestion.size,
            suggestion: Some(self.suggestion),
            is_chosen: self.is_chosen,
            paints: used_paints(steps.iter(), paints),
            steps,
            not_visible: self.not_visible,
            warnings,
        }
    }
}

impl StepColours {
    pub(crate) fn steps_mut(&mut self) -> EachStep<(Step, &mut Option<Value>)> {
        [
            (Step::Shadow, &mut self.shadow),
            (Step::Base, &mut self.base),
            (Step::Highlight, &mut self.highlight),
            (Step::DryBrush, &mut self.dry_brush),
            (Step::Edges, &mut self.edges),
        ]
    }

    pub fn of(&self, step: Step) -> &Option<Value> {
        match step {
            Step::Shadow => &self.shadow,
            Step::Base => &self.base,
            Step::Highlight => &self.highlight,
            Step::DryBrush => &self.dry_brush,
            Step::Edges => &self.edges,
            Step::Main | Step::Dark | Step::Metal | Step::Light => &None,
        }
    }

    /// Only for a step of an area.
    pub fn of_mut(&mut self, step: Step) -> &mut Option<Value> {
        match step {
            Step::Shadow => &mut self.shadow,
            Step::Base => &mut self.base,
            Step::Highlight => &mut self.highlight,
            Step::DryBrush => &mut self.dry_brush,
            Step::Edges => &mut self.edges,
            Step::Main | Step::Dark | Step::Metal | Step::Light => {
                unreachable!("an area has no step {}", step.name())
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    fn read(&self) -> Result<EachStep<Option<Lab>>, String> {
        let mut read = EachStep::default();
        for (read, step) in read.iter_mut().zip(Step::ALL) {
            if let Some(value) = self.of(step) {
                *read = Some(Colour::parse(value).map_err(|e| e.to_string())?.lab());
            }
        }
        Ok(read)
    }
}

/// Step names for a sentence, for example "shadow, base and highlight".
pub fn step_names(steps: &[Step]) -> String {
    match steps {
        [] => String::new(),
        [one] => one.name().into(),
        [rest @ .., last] => {
            let rest: Vec<_> = rest.iter().map(|s| s.name()).collect();
            format!("{} and {}", rest.join(", "), last.name())
        }
    }
}

/// One result for each step of each area, in order.
fn solve<M: PigmentMixer>(mixer: &M, stock: &Stock<'_>, drafts: &[&Draft]) -> Vec<TargetResult> {
    let mut goals: Vec<Vec<Goal>> = drafts
        .iter()
        .map(|draft| {
            let goal = |wish: &Wish| Goal {
                target: Target::new(
                    format!("{} {}", draft.name, wish.step.name()),
                    wish.wanted.clone(),
                ),
                choice: None,
                step: wish.step,
                given: wish.source == Source::Given,
            };
            draft.steps.iter().map(goal).collect()
        })
        .collect();
    let colours = stock.mixables();
    let mut open: Vec<&mut Goal> = goals.iter_mut().flatten().collect();
    open.retain(|g| !g.is_special());
    find_choices(mixer, &colours, &mut open);
    aim_less_vivid(mixer, stock, &colours, &mut open);
    let all = open.iter_mut();
    let all = all.filter_map(|goal| Some((goal.aim(), goal.choice.as_mut()?)));
    settle(mixer, &colours, all.collect());
    let to_share: Vec<(Lab, &Choice)> = open.iter().filter_map(|g| g.mixed()).collect();
    let mut candidates = solver::candidates(mixer, &colours, &to_share).into_iter();
    for area in &mut goals {
        let mut mixed: Vec<&mut Goal> = area.iter_mut().filter(|g| g.choice.is_some()).collect();
        let near: Vec<_> = candidates.by_ref().take(mixed.len()).collect();
        share_paints(&mut mixed, &near);
        for (goal, near) in mixed.into_iter().zip(&near) {
            if goal.verdict() != Verdict::OutOfReach
                && let Some(choice) = &mut goal.choice
            {
                choice.offer_different(near);
            }
        }
    }
    goals
        .into_iter()
        .flatten()
        .map(|goal| {
            let mut result = goal.result(stock);
            result.confidence = confidence(&result);
            result
        })
        .collect()
}

/// A step while its recipe is searched.
#[derive(Clone)]
struct Goal {
    target: Target,
    choice: Option<Choice>,
    step: Step,
    given: bool,
}

impl Goal {
    fn is_special(&self) -> bool {
        matches!(&self.target.wanted, Wanted::Paint(paint) if !paint.mixable)
    }

    fn aim(&self) -> Lab {
        self.target.lab().unwrap_or_default()
    }

    /// Aims and recipes of steps that can be mixed.
    fn mixed(&self) -> Option<(Lab, &Choice)> {
        Some((self.aim(), self.choice.as_ref()?))
    }

    fn verdict(&self) -> Verdict {
        let error = self.choice.as_ref().map(|c| c.recommended.delta_e);
        Verdict::of(error.unwrap_or(f64::INFINITY))
    }

    fn result(self, stock: &Stock<'_>) -> TargetResult {
        if let Wanted::Paint(paint) = &self.target.wanted
            && !paint.mixable
        {
            let paint = paint.clone();
            return unmixable_result(self.target, Some(paint));
        }
        let aim = self.aim();
        mixed_result(self.target, aim, self.choice, stock)
    }
}

fn find_choices<M: PigmentMixer>(mixer: &M, colours: &[Mixable], goals: &mut [&mut Goal]) {
    let aims: Vec<Lab> = goals.iter().map(|g| g.aim()).collect();
    let closest = solver::closest_recipes(mixer, colours, &aims);
    for (goal, closest) in goals.iter_mut().zip(closest) {
        goal.choice = solver::choose(closest);
    }
}

/// Render colours are often more vivid than paint. Where no recipe comes near, this aims for the
/// most vivid version with the same hue that can be mixed, or else for the most vivid one that a
/// paint to buy comes near.
fn aim_less_vivid<M: PigmentMixer>(
    mixer: &M,
    stock: &Stock<'_>,
    colours: &[Mixable],
    goals: &mut [&mut Goal],
) {
    let mut out_of_reach: Vec<_> = goals
        .iter_mut()
        .filter(|g| !g.given && g.verdict() == Verdict::OutOfReach)
        .collect();
    let mut versions: Vec<Goal> = out_of_reach
        .iter()
        .flat_map(|goal| {
            LESS_VIVID.map(|share| Goal {
                target: Target {
                    wanted: Wanted::Colour(with_chroma(goal.aim(), share)),
                    ..goal.target.clone()
                },
                ..(***goal).clone()
            })
        })
        .collect();
    find_choices(mixer, colours, &mut versions.iter_mut().collect::<Vec<_>>());
    for (goal, versions) in out_of_reach
        .iter_mut()
        .zip(versions.as_chunks::<{ LESS_VIVID.len() }>().0)
    {
        let mixable = versions.iter().find(|v| v.verdict() != Verdict::OutOfReach);
        let buyable = |goal: &&Goal| (**goal).clone().result(stock).advice == Advice::Buy;
        if let Some(version) = mixable {
            let original = goal.aim();
            ***goal = version.clone();
            goal.target.buy_for = Some(original);
        } else if !buyable(&&***goal)
            && let Some(version) = versions.iter().find(buyable)
        {
            ***goal = version.clone();
        }
    }
}

/// Recommends recipes that use fewer different paints in one area. Takes its steps that can be
/// mixed, and the candidates of each.
fn share_paints(steps: &mut [&mut Goal], candidates: &[Vec<solver::Recipe>]) {
    let mut open: Vec<(&mut Goal, Vec<solver::Recipe>)> = Vec::new();
    for (goal, own) in steps.iter_mut().zip(candidates) {
        let mut own = own.clone();
        // A poor match gets no worse.
        if goal.verdict() == Verdict::OutOfReach || own.is_empty() {
            own = goal.choice.iter().map(|c| c.recommended.clone()).collect();
        }
        open.push((goal, own));
    }
    if open.len() < 2 {
        return;
    }
    let anchor = open
        .iter()
        .position(|(g, _)| g.step == Step::Base)
        .unwrap_or(0);
    let sets: Vec<&[solver::Recipe]> = open.iter().map(|(_, own)| own.as_slice()).collect();
    let picked = fewest_paints(&sets, anchor);
    for ((goal, own), index) in open.into_iter().zip(picked) {
        if let Some(choice) = &mut goal.choice {
            choice.recommended = own[index].clone();
        }
    }
}

/// The index of a recipe for each step. For each recipe of the anchor, the other steps take the
/// recipe that adds the fewest paints. The fewest paints win, then the lowest total error, then
/// the first paints.
fn fewest_paints(steps: &[&[solver::Recipe]], anchor: usize) -> Vec<usize> {
    let mut best: Option<(usize, f64, Vec<usize>)> = None;
    for (index, recipe) in steps[anchor].iter().enumerate() {
        let mut paints: Vec<usize> = recipe.paints().collect();
        let mut error = recipe.delta_e;
        let mut picked = vec![index; steps.len()];
        for (step, recipes) in steps.iter().enumerate().filter(|(s, _)| *s != anchor) {
            let new = |r: &solver::Recipe| r.paints().filter(|p| !paints.contains(p)).count();
            // Recipes are sorted by error, so the first one with the fewest new paints is closest.
            let chosen = (0..recipes.len()).min_by_key(|i| new(&recipes[*i]));
            let chosen = chosen.unwrap_or_default();
            let added: Vec<usize> = recipes[chosen].paints().collect();
            error += recipes[chosen].delta_e;
            picked[step] = chosen;
            paints.extend(added);
        }
        paints.sort_unstable();
        paints.dedup();
        let wins = best.as_ref().is_none_or(|(count, lowest, _)| {
            paints.len() < *count || (paints.len() == *count && error < lowest - ROUNDING)
        });
        if wins {
            best = Some((paints.len(), error, picked));
        }
    }
    best.map_or_else(Vec::new, |(_, _, picked)| picked)
}

/// Groups of neighbouring steps that look the same when painted.
pub(crate) fn steps_alike(steps: &[PlanStep]) -> Vec<PlanWarning> {
    let alike = |a: &PlanStep, b: &PlanStep| {
        let colours = a.planned_colour.zip(b.planned_colour);
        colours.is_some_and(|(a, b)| delta_e(a, b) < STEP_LIMIT)
    };
    steps
        .chunk_by(alike)
        .filter(|group| group.len() > 1)
        .map(|group| PlanWarning::StepsAlike(group.iter().map(|s| s.step).collect()))
        .collect()
}

fn same(a: &ResolvedPaint, b: &ResolvedPaint) -> bool {
    a.vendor == b.vendor && a.code == b.code
}

/// Owned paints of recommended recipes and special paints used as they are, in catalogue order.
pub(crate) fn used_paints<'a>(
    steps: impl Iterator<Item = &'a PlanStep>,
    paints: &[ResolvedPaint],
) -> Vec<ResolvedPaint> {
    let mut used: Vec<&ResolvedPaint> = Vec::new();
    for step in steps {
        let recipe = step.result.recommended.iter();
        used.extend(recipe.flat_map(|r: &Recipe| r.ingredients.iter().map(|i| &i.paint)));
        if let (Advice::UseOwned, Wanted::Paint(paint)) =
            (step.result.advice, &step.result.target.wanted)
        {
            used.push(paint);
        }
    }
    let is_used = |p: &&ResolvedPaint| p.owned && used.iter().any(|u| same(u, p));
    paints.iter().filter(is_used).cloned().collect()
}

fn take_from_shelf(
    areas: &[AreaPlan],
    effects: &[EffectPlan],
    paints: &[ResolvedPaint],
) -> TakeFromShelf {
    let used = |optional: bool| {
        let steps = areas.iter().flat_map(|a| &a.steps);
        let steps = steps.chain(effects.iter().flat_map(|e| &e.steps));
        used_paints(steps.filter(|s| !s.done && s.optional == optional), paints)
    };
    let needed = used(false);
    let mut optional = used(true);
    optional.retain(|p| !needed.iter().any(|n| same(n, p)));
    TakeFromShelf { needed, optional }
}

fn alike(areas: &[AreaPlan]) -> Vec<Vec<String>> {
    let mut lightness: Vec<(f64, &str)> = areas
        .iter()
        .filter_map(|a| Some((a.base_colour()?.l, a.name.as_str())))
        .collect();
    lightness.sort_by(|a, b| a.0.total_cmp(&b.0));
    lightness
        .chunk_by(|a, b| b.0 - a.0 < ALIKE_LIGHTNESS)
        .filter(|group| group.len() > 1)
        .map(|group| group.iter().map(|(_, name)| (*name).to_owned()).collect())
        .collect()
}
