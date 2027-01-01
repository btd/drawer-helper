//! Effects that are painted over finished areas: which there are, what they suit, and their usual
//! colours. Every value that decides about them stands here.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{
    advice::Wanted,
    catalogue::ProductType,
    colour::Lab,
    plan::{AreaPlan, Step},
};

/// In painting order.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Effect {
    /// Very thin paint over bright colours.
    Glaze,
    /// Chipped paint on edges.
    Chips,
    /// Streaks from hollows down.
    Rust,
    /// Patches, more in hollows.
    Mud,
    /// Drops. Large ones run down.
    Blood,
}

#[derive(
    Clone,
    Copy,
    Debug,
    Default,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Serialize,
    Deserialize,
    JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum HowMuch {
    Little,
    #[default]
    Some,
    Lot,
}

/// What a part of the miniature is meant to be made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Material {
    Metal,
    Plastic,
    Wood,
    Cloth,
    Leather,
    Skin,
    Fur,
    Stone,
    Glass,
    /// Something that shines, such as a flame or a lightsaber.
    Light,
}

/// The lightest colour of an area must be at least this light for a glaze to show.
pub const BRIGHT_ENOUGH: f64 = 55.0;

impl HowMuch {
    pub const ALL: [Self; 3] = [Self::Little, Self::Some, Self::Lot];

    pub fn name(self) -> &'static str {
        match self {
            Self::Little => "little",
            Self::Some => "some",
            Self::Lot => "lot",
        }
    }
}

impl Material {
    pub const ALL: [Self; 10] = [
        Self::Metal,
        Self::Plastic,
        Self::Wood,
        Self::Cloth,
        Self::Leather,
        Self::Skin,
        Self::Fur,
        Self::Stone,
        Self::Glass,
        Self::Light,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Metal => "metal",
            Self::Plastic => "plastic",
            Self::Wood => "wood",
            Self::Cloth => "cloth",
            Self::Leather => "leather",
            Self::Skin => "skin",
            Self::Fur => "fur",
            Self::Stone => "stone",
            Self::Glass => "glass",
            Self::Light => "light",
        }
    }
}

/// What decides whether an effect suits an area.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Made {
    /// `None` if nobody said it and its paint does not tell it.
    pub of: Option<Material>,
    /// Lightness of its lightest planned colour, if that is known.
    pub lightest: Option<f64>,
}

impl Made {
    /// A metallic paint is metal, unless someone said otherwise.
    pub fn of(said: Option<Material>, plan: &AreaPlan) -> Self {
        let base = plan.steps.iter().find(|s| s.step == Step::Base);
        let is_metallic = base.or(plan.steps.first()).is_some_and(|s| {
            matches!(&s.result.target.wanted, Wanted::Paint(p) if p.product_type == ProductType::Metallic)
        });
        let colours = plan.steps.iter().filter_map(|s| s.planned_colour);
        Self {
            of: said.or(is_metallic.then_some(Material::Metal)),
            lightest: colours.map(|c| c.l).max_by(f64::total_cmp),
        }
    }

    pub fn is_metal(self) -> bool {
        self.of == Some(Material::Metal)
    }
}

/// Why an effect does not show on an area.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Unsuited {
    Material(Material),
    TooDark,
}

impl Unsuited {
    /// For the agent.
    pub fn sentence(self, effect: Effect, area: &str) -> String {
        match self {
            Self::Material(material) => {
                format!(
                    "{area}: {} does not suit {}",
                    effect.name(),
                    material.name()
                )
            }
            Self::TooDark => format!("{area}: too dark for a {}", effect.name()),
        }
    }
}

impl Effect {
    pub const ALL: [Self; 5] = [Self::Glaze, Self::Chips, Self::Rust, Self::Mud, Self::Blood];

    pub fn name(self) -> &'static str {
        match self {
            Self::Glaze => "glaze",
            Self::Chips => "chips",
            Self::Rust => "rust",
            Self::Mud => "mud",
            Self::Blood => "blood",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Glaze => "Glaze",
            Self::Chips => "Chipped paint",
            Self::Rust => "Rust",
            Self::Mud => "Mud",
            Self::Blood => "Blood",
        }
    }

    /// `None` if it suits.
    pub fn unsuited(self, area: Made) -> Option<Unsuited> {
        if self == Self::Glaze {
            let too_dark = area.lightest.is_some_and(|l| l < BRIGHT_ENOUGH);
            return too_dark.then_some(Unsuited::TooDark);
        }
        let material = area.of?;
        let suits = match self {
            Self::Glaze => true,
            Self::Chips => matches!(
                material,
                Material::Metal | Material::Plastic | Material::Wood
            ),
            Self::Rust => material == Material::Metal,
            Self::Mud => !matches!(material, Material::Glass | Material::Light),
            Self::Blood => material != Material::Light,
        };
        (!suits).then_some(Unsuited::Material(material))
    }

    /// All steps it can have, in painting order.
    pub fn steps(self) -> &'static [Step] {
        match self {
            Self::Glaze | Self::Mud | Self::Blood => &[Step::Main],
            Self::Chips => &[Step::Dark, Step::Metal],
            Self::Rust => &[Step::Dark, Step::Light],
        }
    }

    /// The colour that a step usually has. `None` for a glaze, whose colour depends on the area, and
    /// for bare metal, which is a paint.
    pub fn usual_colour(self, step: Step) -> Option<Lab> {
        let hex = match (self, step) {
            (Self::Chips, Step::Dark) => [0x40, 0x32, 0x2C],
            (Self::Rust, Step::Dark) => [0x5A, 0x2A, 0x12],
            (Self::Rust, Step::Light) => [0xB0, 0x5A, 0x20],
            (Self::Mud, Step::Main) => [0x75, 0x55, 0x2F],
            (Self::Blood, Step::Main) => [0x7A, 0x0C, 0x10],
            _ => return None,
        };
        Some(crate::colour::Colour::Rgb(hex).lab())
    }
}

// The colour of a glaze

/// A colour with less chroma is nearly grey.
const NEARLY_GREY: f64 = 12.0;
const YELLOW: [f64; 2] = [65.0, 110.0];

/// A glaze deepens the colour below it. White gets a cool shade, and yellow turns towards orange.
pub fn glaze_over(base: Lab) -> Lab {
    let (chroma, hue) = (base.a.hypot(base.b), base.b.atan2(base.a).to_degrees());
    if chroma < NEARLY_GREY {
        return Lab::new((base.l - 18.0).max(0.0), 0.0, -18.0);
    }
    let [from, to] = YELLOW;
    let hue = if (from..=to).contains(&hue) {
        hue - 25.0
    } else {
        hue
    };
    let chroma = chroma * if chroma < 40.0 { 1.15 } else { 0.85 };
    let (b, a) = hue.to_radians().sin_cos();
    Lab::new((base.l - 15.0).max(0.0), chroma * a, chroma * b)
}
