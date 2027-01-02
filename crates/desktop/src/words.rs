//! Texts of the app, and the texts for values of the core. Knows no window.

use std::{borrow::Cow, path::Path};

use fluent_bundle::{FluentArgs, FluentBundle, FluentResource, FluentValue};
use paint_core::{
    catalogue::{ProductType, ResolvedPaint},
    colour::{Difference, Direction, Strength},
    edit::Did,
    effects::{Effect, Material, Unsuited},
    look::Look,
    measure::TileWarning,
    message::{
        AreaProblem, MeasureWarning, Missing, MixProblem, ModelProblem, NoMatch, PictureProblem,
        Problem, ReadingProblem, ReferenceProblem, SheetProblem, StlProblem, TileProblem,
    },
    model::Side,
    plan::Step,
    project::{Marked, Owner, ShelfChange},
    projects::DataError,
    stl::{MOST_BYTES, MOST_TRIANGLES},
};
use unic_langid::LanguageIdentifier;

use crate::state::waits_for_paint;

/// How the folder for copied pictures begins.
pub(crate) const PASTED: &str = "paint-helper-pasted-";

/// A language of the app. To add one, add its file here.
#[derive(Debug, PartialEq, Eq)]
pub struct Language {
    pub code: &'static str,
    /// Its own name.
    pub name: &'static str,
    texts: &'static str,
    /// Marks each text and makes it longer, to find texts that are not translated or do not fit.
    artificial: bool,
}

pub static LANGUAGES: [Language; 2] = [
    Language {
        code: "en",
        name: "English",
        texts: include_str!("../texts/en.ftl"),
        artificial: false,
    },
    Language {
        code: "ru",
        name: "Русский",
        texts: include_str!("../texts/ru.ftl"),
        artificial: false,
    },
];

/// Only for tests.
pub static ARTIFICIAL: Language = Language {
    code: "en-XA",
    name: "[Artificial]",
    texts: include_str!("../texts/en.ftl"),
    artificial: true,
};

pub fn language(code: &str) -> Option<&'static Language> {
    let found = LANGUAGES.iter().find(|l| l.code == code);
    found.or((code == ARTIFICIAL.code).then_some(&ARTIFICIAL))
}

/// The chosen language, else that of the system, else English.
pub fn choose(chosen: Option<&str>, system: Option<&str>) -> &'static Language {
    let of_system = || language(system?.split(['-', '_', '.']).next()?);
    chosen
        .and_then(language)
        .or_else(of_system)
        .unwrap_or(&LANGUAGES[0])
}

type Bundle = FluentBundle<FluentResource>;

pub struct Words {
    pub language: &'static Language,
    texts: Bundle,
    english: Bundle,
}

/// A text with what the system or a file reports, which is never translated.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Told {
    pub text: String,
    pub detail: Option<String>,
}

impl From<String> for Told {
    fn from(text: String) -> Self {
        Self { text, detail: None }
    }
}

fn bundle(code: &str, texts: &str) -> Bundle {
    let id: LanguageIdentifier = code.parse().expect("a valid language code");
    let mut bundle = FluentBundle::new(vec![id]);
    bundle.set_use_isolating(false);
    let resource = FluentResource::try_new(texts.to_owned());
    let resource = resource.unwrap_or_else(|(readable, _)| readable);
    bundle.add_resource_overriding(resource);
    bundle
}

fn format(bundle: &Bundle, key: &str, args: Option<&FluentArgs>) -> Option<String> {
    let pattern = bundle.get_message(key)?.value()?;
    let text = bundle.format_pattern(pattern, args, &mut Vec::new());
    Some(text.into_owned())
}

impl Words {
    pub fn new(language: &'static Language) -> Self {
        Self::with_texts(language, language.texts)
    }

    /// With other texts than those of the language, to test what happens if one is missing.
    pub fn with_texts(language: &'static Language, texts: &str) -> Self {
        Self {
            language,
            texts: bundle(language.code, texts),
            english: bundle(LANGUAGES[0].code, LANGUAGES[0].texts),
        }
    }

    fn text(&self, key: &str, args: Option<&FluentArgs>) -> String {
        let text = format(&self.texts, key, args)
            .or_else(|| format(&self.english, key, args))
            .unwrap_or_else(|| key.to_owned());
        if self.language.artificial {
            let more = text.chars().count() * 2 / 5;
            return format!("⟦{text}{}⟧", "~".repeat(more));
        }
        text
    }

    pub fn get(&self, key: &str) -> String {
        self.text(key, None)
    }

    pub fn with<'a, const N: usize>(
        &self,
        key: &str,
        args: [(&'static str, FluentValue<'a>); N],
    ) -> String {
        let args: FluentArgs<'a> = args
            .into_iter()
            .map(|(k, v)| (Cow::Borrowed(k), v))
            .collect();
        self.text(key, Some(&args))
    }

    pub fn count(&self, key: &str, count: usize) -> String {
        self.with(key, [("count", count.into())])
    }

    /// A date such as `2026-12-29`. Anything else is shown as it is.
    pub fn date(&self, date: &str) -> String {
        let day = date.split('T').next().unwrap_or_default();
        let parts: Option<Vec<u32>> = day.split('-').map(|p| p.parse().ok()).collect();
        match parts.as_deref() {
            Some([year, month @ 1..=12, day]) => self.with(
                "date",
                [
                    // As texts, because numbers would get separators in some languages.
                    ("year", year.to_string().into()),
                    ("month", (*month).into()),
                    ("day", (*day).into()),
                ],
            ),
            _ => date.to_owned(),
        }
    }

    // Values of the core

    pub fn step(&self, step: Step) -> String {
        self.get(match step {
            Step::Shadow => "step-shadow",
            Step::Base => "step-base",
            Step::Highlight => "step-highlight",
            Step::DryBrush => "step-dry-brush",
            Step::Edges => "step-edges",
            Step::Main => "step-main",
            Step::Dark => "step-dark",
            Step::Metal => "step-metal",
            Step::Light => "step-light",
        })
    }

    pub fn effect(&self, effect: Effect) -> String {
        self.get(match effect {
            Effect::Glaze => "effect-glaze",
            Effect::Chips => "effect-chips",
            Effect::Rust => "effect-rust",
            Effect::Mud => "effect-mud",
            Effect::Blood => "effect-blood",
        })
    }

    /// The name of an area or effect.
    pub fn owner(&self, of: &Owner) -> String {
        match of {
            Owner::Area(name) => name.clone(),
            Owner::Effect(effect) => self.effect(*effect),
        }
    }

    /// How to put the paint on. `is_first`: nothing in the area is painted before it.
    pub fn how(&self, step: Step, is_first: bool) -> String {
        self.get(match step {
            Step::Base if !is_first => "how-base",
            Step::Shadow | Step::Base => "how-first",
            Step::Highlight => "how-highlight",
            Step::DryBrush => "how-dry-brush",
            Step::Edges => "how-edges",
            Step::Main | Step::Dark | Step::Metal | Step::Light => return String::new(),
        })
    }

    /// How to put an effect on.
    pub fn how_effect(&self, effect: Effect, step: Step, has_gloss: bool) -> String {
        self.get(match (effect, step) {
            (Effect::Glaze, _) => "how-glaze",
            (Effect::Chips, Step::Metal) => "how-chips-metal",
            (Effect::Chips, _) => "how-chips-dark",
            (Effect::Rust, Step::Light) => "how-rust-light",
            (Effect::Rust, _) => "how-rust-dark",
            (Effect::Mud, _) => "how-mud",
            (Effect::Blood, _) if has_gloss => "how-blood-gloss",
            (Effect::Blood, _) => "how-blood",
        })
    }

    pub fn material(&self, material: Option<Material>) -> String {
        self.get(match material {
            Some(Material::Metal) => "material-metal",
            Some(Material::Plastic) => "material-plastic",
            Some(Material::Wood) => "material-wood",
            Some(Material::Cloth) => "material-cloth",
            Some(Material::Leather) => "material-leather",
            Some(Material::Skin) => "material-skin",
            Some(Material::Fur) => "material-fur",
            Some(Material::Stone) => "material-stone",
            Some(Material::Glass) => "material-glass",
            Some(Material::Light) => "material-light",
            None => "material-not-said",
        })
    }

    /// Why an effect does not go on an area, inside a sentence.
    pub fn unsuited(&self, why: Unsuited) -> String {
        match why {
            Unsuited::Material(material) => self.material(Some(material)).to_lowercase(),
            Unsuited::TooDark => self.get("too-dark"),
        }
    }

    pub fn product_type(&self, product_type: ProductType) -> String {
        self.get(match product_type {
            ProductType::Matte => "type-matte",
            ProductType::Satin => "type-satin",
            ProductType::Metallic => "type-metallic",
            ProductType::Wash => "type-wash",
            ProductType::Ink => "type-ink",
            ProductType::Primer => "type-primer",
            ProductType::Varnish => "type-varnish",
            ProductType::Effect => "type-effect",
            ProductType::Speedpaint => "type-speedpaint",
            ProductType::Airbrush => "type-airbrush",
            ProductType::Fluorescent => "type-fluorescent",
            ProductType::Other => "type-other",
        })
    }

    /// What a field of a paint looks like, unless it is only its colour.
    pub fn look(&self, look: Look) -> Option<String> {
        let key = match look {
            Look::Metal => "look-metal",
            Look::Wet => "look-wet",
            Look::Glow => "look-glow",
            Look::Rough => "look-rough",
            Look::Flat => return None,
        };
        Some(self.get(key))
    }

    /// Manufacturer, range and type. A type that the range already names is not repeated.
    pub fn origin(&self, paint: &ResolvedPaint) -> String {
        let mut text = paint.vendor.clone();
        let range = paint.range.as_deref().unwrap_or_default();
        if !range.is_empty() {
            text += " ";
            text += range;
        }
        let named = range.to_lowercase().contains(paint.product_type.name());
        if !named && paint.product_type != ProductType::Other {
            text += ", ";
            text += &self.product_type(paint.product_type);
        }
        text
    }

    /// For example "a, b and c".
    pub fn list(&self, items: &[String]) -> String {
        match items {
            [rest @ .., last] if !rest.is_empty() => {
                let rest = rest.join(", ");
                self.with(
                    "list-and",
                    [("rest", rest.into()), ("last", last.as_str().into())],
                )
            }
            _ => items.concat(),
        }
    }

    /// The parts of a mix in one line.
    pub fn mixed(&self, parts: &[String]) -> String {
        parts.join(" + ")
    }

    pub fn difference(&self, difference: &Difference) -> String {
        if difference.0.is_empty() {
            return self.get("almost-same");
        }
        let part =
            |(strength, direction): &(Strength, Direction)| self.shift(*strength, *direction);
        self.list(&difference.0.iter().map(part).collect::<Vec<_>>())
    }

    /// How a mix differs from what was expected.
    pub fn than_expected(&self, difference: Option<&Difference>) -> String {
        let Some(difference) = difference else {
            return self.get("as-expected");
        };
        let args = [("difference", self.difference(difference).into())];
        self.with("than-expected", args)
    }

    fn shift(&self, strength: Strength, direction: Direction) -> String {
        let key = match direction {
            Direction::Lighter => "lighter",
            Direction::Darker => "darker",
            Direction::MoreColourful => "more-colourful",
            Direction::Duller => "duller",
            Direction::Pinker => "pinker",
            Direction::Redder => "redder",
            Direction::MoreOrange => "more-orange",
            Direction::Yellower => "yellower",
            Direction::Greener => "greener",
            Direction::Bluer => "bluer",
            Direction::MorePurple => "more-purple",
        };
        let strength = match strength {
            Strength::Slightly => "slightly",
            Strength::Plain => "plain",
            Strength::Much => "much",
        };
        self.with(key, [("strength", strength.into())])
    }

    pub fn shelf_change(&self, change: &ShelfChange, used: bool) -> String {
        match change {
            ShelfChange::PaintMissing(paints) => {
                let names: Vec<_> = paints.iter().map(ResolvedPaint::label).collect();
                self.with("change-missing", [("paints", self.list(&names).into())])
            }
            ShelfChange::PaintBought(paint) if used => {
                self.with("change-bought-used", [("paint", paint.label().into())])
            }
            ShelfChange::PaintBought(paint) => {
                self.with("change-bought", [("paint", paint.label().into())])
            }
            ShelfChange::ColourMoved(_) => self.get("change-moved"),
        }
    }

    /// What was changed in a project.
    pub fn changes(&self, did: &[Did]) -> String {
        const MOST: usize = 2;
        // The recipes of a changed area belong to its change.
        let is_changed = |of: &Owner| {
            did.iter().any(|d| match d {
                Did::AreaChanged(name) => of.is_area(name),
                Did::EffectChanged(effect) => *of == Owner::Effect(*effect),
                _ => false,
            })
        };
        let is_told = |d: &&Did| !matches!(d, Did::Recipe { at, .. } if is_changed(&at.of));
        let did: Vec<_> = did.iter().filter(is_told).collect();
        let is_kept = |d: &&Did| matches!(d, Did::Kept { kept: true, .. });
        if did.len() > 1 && did.iter().all(is_kept) {
            return self.get("did-kept-all");
        }
        if did.len() > MOST {
            return self.count("did-several", did.len());
        }
        let texts: Vec<_> = did.into_iter().map(|d| self.did(d)).collect();
        texts.join(" ")
    }

    pub fn did(&self, did: &Did) -> String {
        let named = |key, name: &str| self.with(key, [("name", name.into())]);
        let either = |is: bool, yes, no| self.get(if is { yes } else { no });
        match did {
            Did::PictureRemoved(label) => named("did-picture-removed", label),
            Did::PictureChanged { label, .. } => named("did-picture-changed", label),
            Did::PictureAdded { label, .. } => named("did-picture-added", label),
            Did::SamePicture(same) => named("did-same-picture", &same.kept_as),
            Did::Recipe { at, step } => {
                let area = ("area", self.owner(&at.of).into());
                let at = ("step", self.step(at.step).into());
                let waits = step.result.suggested.as_ref();
                let Some(waits) = waits.filter(|_| waits_for_paint(step)) else {
                    return self.with("did-recipe", [area, at]);
                };
                let paint = ("paint", waits.paint.label().into());
                self.with("did-wait", [area, at, paint])
            }
            Did::Kept { kept, .. } => either(*kept, "did-kept", "did-not-kept"),
            Did::Marked { steps, done } => {
                let name =
                    |m: &Marked| format!("{} – {}", self.owner(&m.at.of), self.step(m.at.step));
                let steps: Vec<_> = steps.iter().map(name).collect();
                let key = if *done { "did-done" } else { "did-not-done" };
                self.with(key, [("steps", self.list(&steps).into())])
            }
            Did::Note { removed, .. } => either(*removed, "did-note-removed", "did-note"),
            Did::Renamed(name) => named("did-renamed", name),
            Did::Finished(finished) => either(*finished, "did-finished", "did-reopened"),
            Did::EffectAdded(effect) => named("did-effect-added", &self.effect(*effect)),
            Did::EffectRemoved(effect) => named("did-effect-removed", &self.effect(*effect)),
            Did::EffectChanged(effect) => named("did-effect-changed", &self.effect(*effect)),
            Did::AreaAdded(name) => named("did-area-added", name),
            Did::AreaRemoved(name) => named("did-area-removed", name),
            Did::AreaChanged(name) => named("did-area-changed", name),
            Did::AreaRenamed { former, name } => {
                let args = [
                    ("former", former.as_str().into()),
                    ("name", name.as_str().into()),
                ];
                self.with("did-area-renamed", args)
            }
            Did::OrderChanged => self.get("did-order"),
        }
    }

    fn file(&self, key: &str, file: &str, detail: Option<&str>) -> Told {
        // The place of a copied picture says nothing to the user.
        let copied = file.contains(PASTED).then(|| Path::new(file).file_name());
        let name = copied.flatten().map(|name| name.to_string_lossy());
        let file = name.as_deref().unwrap_or(file);
        Told {
            text: self.with(key, [("file", file.into())]),
            detail: detail.map(str::to_owned),
        }
    }

    pub fn picture_problem(&self, problem: &PictureProblem) -> Told {
        match problem {
            PictureProblem::NotOpened {
                file,
                linux_path: true,
                ..
            } => self.file("picture-linux-path", file, None),
            PictureProblem::NotOpened { file, detail, .. } => {
                self.file("picture-not-opened", file, Some(detail))
            }
            PictureProblem::Unsupported { file } => self.file("picture-unsupported", file, None),
            PictureProblem::Unreadable { file, detail } => {
                self.file("picture-unreadable", file, Some(detail))
            }
            PictureProblem::CopyChanged { file } => self.file("picture-changed", file, None),
            PictureProblem::CopyMissing { file, detail } => {
                self.file("picture-missing", file, Some(detail))
            }
            PictureProblem::ShapeMissing { file, detail } => {
                self.file("picture-no-shape", file, detail.as_deref())
            }
            PictureProblem::Skipped => self.get("picture-skipped").into(),
        }
    }

    /// The name of a side of a model. A picture of it is called so.
    pub fn side(&self, side: Side) -> String {
        self.get(match side {
            Side::Front => "side-front",
            Side::FrontLeft => "side-front-left",
            Side::Left => "side-left",
            Side::BackLeft => "side-back-left",
            Side::Back => "side-back",
            Side::BackRight => "side-back-right",
            Side::Right => "side-right",
            Side::FrontRight => "side-front-right",
            Side::Top => "side-top",
            Side::Bottom => "side-bottom",
        })
    }

    pub fn stl_problem(&self, problem: &StlProblem) -> Told {
        let key = match problem {
            StlProblem::NotOpened(detail) => {
                return Told {
                    text: self.get("stl-not-opened"),
                    detail: Some(detail.clone()),
                };
            }
            StlProblem::Empty => "stl-empty",
            StlProblem::NotStl => "stl-other",
            StlProblem::CutOff => "stl-cut-off",
            StlProblem::NotNumbers => "stl-not-numbers",
        };
        self.get(key).into()
    }

    pub fn model_problem(&self, problem: &ModelProblem) -> Told {
        let folder = |key: &str, folder: &str, detail: Option<String>| Told {
            text: self.with(key, [("folder", folder.into())]),
            detail,
        };
        match problem {
            ModelProblem::Folder {
                folder: name,
                detail,
                ..
            } => folder("model-folder", name, Some(detail.clone())),
            ModelProblem::NotFullPath(name) => folder("model-folder", name, None),
            ModelProblem::NoStl {
                folder: name,
                kinds,
                below,
            } => {
                let key = if below.is_empty() {
                    "model-no-stl"
                } else {
                    "model-stl-below"
                };
                let kinds: Vec<_> = kinds.iter().map(|k| format!(".{k}")).collect();
                let kinds = (!kinds.is_empty()).then(|| {
                    let args = [("kinds", self.list(&kinds).into())];
                    self.with("model-other-kinds", args)
                });
                folder(key, name, kinds)
            }
            ModelProblem::UnknownFile { file, .. } => self.file("model-file-gone", file, None),
            ModelProblem::TooLarge { bytes, triangles } => {
                let round = |value: f64| (value * 10.0).round() / 10.0;
                let args = [
                    ("size", round(*bytes as f64 / 1e9).into()),
                    ("triangles", round(*triangles as f64 / 1e6).into()),
                    ("most", (MOST_BYTES / 1_000_000_000).into()),
                    ("mosttriangles", (MOST_TRIANGLES / 1_000_000).into()),
                ];
                self.with("model-too-large", args).into()
            }
            ModelProblem::NothingReadable(files) => {
                let files = files.iter().map(|unread| {
                    let about = self.stl_problem(&unread.problem);
                    format!("{}: {}", unread.file, about.text)
                });
                Told {
                    text: self.get("model-unreadable"),
                    detail: Some(files.collect::<Vec<_>>().join(" ")),
                }
            }
            ModelProblem::AllHidden => self.get("all-hidden").into(),
            ModelProblem::UnknownPart { .. } | ModelProblem::Input(_) => Told {
                text: self.get("request-refused"),
                detail: Some(problem.to_string()),
            },
        }
    }

    pub fn damaged(&self, file: &str, problem: &str) -> Told {
        self.file("file-invalid", file, Some(problem))
    }

    pub fn data_error(&self, error: &DataError) -> Told {
        match error {
            DataError::Invalid { file, problem } => self.damaged(file, problem),
            DataError::Read { file, source } => {
                self.file("file-not-read", file, Some(&source.to_string()))
            }
            DataError::Changed { file } => self.file("file-changed", file, None),
            DataError::Save { source, .. } if source.kind() == std::io::ErrorKind::WouldBlock => {
                self.get("file-busy").into()
            }
            DataError::Save { file, source, .. } => {
                self.file("file-not-saved", file, Some(&source.to_string()))
            }
            DataError::Request(problem) => self.problem(problem),
        }
    }

    pub fn problem(&self, problem: &Problem) -> Told {
        match problem {
            Problem::Picture(problem) => self.picture_problem(problem),
            Problem::Reference { name, problem, .. } => self
                .reference_problem(name.as_deref().unwrap_or("?"), problem)
                .into(),
            Problem::NoMatch(problem) => self.no_match(problem).into(),
            Problem::Sheet(problem) => self.sheet_problem(*problem).into(),
            Problem::NoTileMeasured(_) => self.get("no-tile-measured").into(),
            Problem::NothingToSave(_) => self.get("nothing-to-save").into(),
            Problem::ProjectChanged(name) => self
                .with("project-changed", [("project", name.as_str().into())])
                .into(),
            Problem::NothingToUndo(name) => self
                .with("nothing-to-undo", [("project", name.as_str().into())])
                .into(),
            Problem::FormerNameUsed(name) => self
                .with("former-name-used", [("project", name.as_str().into())])
                .into(),
            Problem::PhotoChanged(_) => self.get("photo-changed").into(),
            Problem::Call(text) => Told {
                text: self.get("request-refused"),
                detail: Some(text.clone()),
            },
        }
    }

    pub fn sheet_problem(&self, problem: SheetProblem) -> String {
        self.get(match problem {
            SheetProblem::NoSheet => "no-sheet",
            SheetProblem::CornerMissing => "sheet-corner-missing",
            SheetProblem::SeveralSheets => "several-sheets",
            SheetProblem::NewerSheet => "sheet-is-newer",
            SheetProblem::Unreadable => "sheet-unreadable",
            SheetProblem::NoPrimer => "sheet-without-primer",
        })
    }

    pub fn no_match(&self, problem: &NoMatch) -> String {
        match problem {
            NoMatch::Several { wanted, paints } => self.with(
                "several-paints",
                [
                    ("wanted", wanted.as_str().into()),
                    ("paints", paints.join(", ").into()),
                ],
            ),
            NoMatch::Unknown { wanted, .. } => {
                self.with("no-paint", [("wanted", wanted.as_str().into())])
            }
        }
    }

    fn area_problem(&self, problem: &AreaProblem) -> String {
        self.get(match problem {
            AreaProblem::Invalid(_) => "spot-invalid",
            AreaProblem::TooSmall { .. } => "spot-small",
        })
    }

    pub fn reference_problem(&self, name: &str, problem: &ReferenceProblem) -> String {
        let key = match problem {
            ReferenceProblem::Area(problem) => return self.area_problem(problem),
            ReferenceProblem::NoMatch(problem) => return self.no_match(problem),
            ReferenceProblem::OverexposedInPhoto => "neutral-bright",
            ReferenceProblem::DarkInPhoto => "neutral-dark",
            ReferenceProblem::NoColour | ReferenceProblem::Input(_) => "neutral-no-colour",
            ReferenceProblem::NotNeutral(_) => "neutral-not-neutral",
            ReferenceProblem::TooDark => "neutral-too-dark",
        };
        self.with(key, [("name", name.into())])
    }

    pub fn reading_problem(&self, problem: &ReadingProblem) -> String {
        self.reference_problem(&problem.reference, &problem.problem)
    }

    pub fn tile_problem(&self, problem: &TileProblem) -> String {
        self.get(match problem {
            TileProblem::Area(problem) => return self.area_problem(problem),
            TileProblem::NoMatch(problem) => return self.no_match(problem),
            TileProblem::Mix(MixProblem::NoColour(paint)) => {
                return self.with("spot-mix-no-colour", [("paint", paint.as_str().into())]);
            }
            TileProblem::Mix(_) => "spot-mix-wrong",
            TileProblem::Overexposed => "spot-bright",
            TileProblem::TooDark => "spot-dark",
            TileProblem::IsReference => "spot-is-reference",
        })
    }

    pub fn tile_warning(&self, warning: TileWarning) -> String {
        self.get(match warning {
            TileWarning::Uneven => "tile-uneven",
            TileWarning::SpecialFinish => "tile-special",
        })
    }

    pub fn measure_warning(&self, warning: &MeasureWarning) -> String {
        match warning {
            MeasureWarning::OtherProfile => self.get("warn-profile"),
            MeasureWarning::ChartReference(name) => {
                self.with("warn-chart-reference", [("name", name.as_str().into())])
            }
            MeasureWarning::EstimatedReference(name) => {
                self.with("warn-estimated-reference", [("name", name.as_str().into())])
            }
            MeasureWarning::UnevenLight => self.get("warn-uneven-light"),
            MeasureWarning::OneReference => self.get("warn-one-reference"),
            MeasureWarning::Drift {
                direction,
                moved,
                paints,
                ..
            } => {
                let args = [
                    ("direction", self.shift(Strength::Plain, *direction).into()),
                    ("moved", (*moved).into()),
                    ("paints", (*paints).into()),
                ];
                self.with("warn-drift", args)
            }
        }
    }

    pub fn missing(&self, missing: Missing) -> String {
        self.get(match missing {
            Missing::Vendor => "missing-vendor",
            Missing::Code => "missing-code",
            Missing::Name => "missing-name",
            Missing::ProductType => "missing-type",
            Missing::ChartColour => "missing-colour",
        })
    }
}
