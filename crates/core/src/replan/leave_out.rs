//! Says where highlights of an area are not painted.

use std::collections::BTreeMap;

use serde::Deserialize as _;
use serde_json::Value;

use crate::{
    plan::{Step, same_name},
    project::Project,
};

use super::{AreaChange, Replan, Spots, effects::strokes};

/// By highlight. `None` paints it everywhere.
pub(super) type Places = BTreeMap<Step, Option<Spots>>;

/// `project` has the changed areas already, under their new names.
pub(super) fn apply(
    project: &mut Project,
    change: &Replan,
    renamed: &[(String, String)],
) -> Result<(), String> {
    for area in &change.areas {
        let Some(value) = area.0.get("leave_out") else {
            continue;
        };
        let index = index(project, renamed, area.name()?)?;
        let name = project.areas[index].name().to_owned();
        let new = Option::<Places>::deserialize(value);
        let new = new.map_err(|e| format!("{name}: leave_out: {e}"))?;
        let Some(new) = new else {
            project.areas[index].leave_out = Default::default();
            continue;
        };
        for (step, spots) in new {
            let what = format!("{name}: leave_out {}", step.name());
            if !step.is_highlight() {
                return Err(format!(
                    "{what}: only highlights can be left out in places: highlight, dry_brush, edges"
                ));
            }
            let input = &project.areas[index].input;
            let own = input
                .picture
                .as_deref()
                .filter(|_| !input.outlines.is_empty());
            let Some(own) = own.map(str::to_owned) else {
                return Err(format!(
                    "{what}: {name} is not outlined in a picture, so nothing of it can be left out"
                ));
            };
            let spots = spots.map(|spots| Spots {
                picture: spots.picture.or_else(|| Some(own.clone())),
                ..spots
            });
            let placed = strokes(project, renamed, &what, spots.as_slice(), false)?;
            if let Some(other) = placed.iter().find(|b| !same_name(&b.picture, &own)) {
                return Err(format!(
                    "{what}: {name} is outlined in the picture {own}, not in {}",
                    other.picture
                ));
            }
            *project.areas[index].leave_out.of_mut(step) =
                placed.into_iter().flat_map(|b| b.strokes).collect();
        }
    }
    for (name, exactly) in &change.leave_out {
        let index = index(project, renamed, name)?;
        project.areas[index].leave_out.clone_from(exactly);
    }
    Ok(())
}

fn index(project: &Project, renamed: &[(String, String)], name: &str) -> Result<usize, String> {
    let new = renamed.iter().find(|(old, _)| same_name(old, name));
    project.area(new.map_or(name, |(_, new)| new))
}

/// What the agent is told about the field.
pub(super) fn schema(generator: &mut schemars::SchemaGenerator) -> Value {
    let mut schema = generator.subschema_for::<Option<Places>>();
    schema.insert(
        "description".into(),
        "For highlight, dry_brush and edges: where that highlight is not painted. Replaces what was there for it, and null paints it everywhere. Recipes stay."
            .into(),
    );
    schema.into()
}

impl AreaChange {
    /// Whether colours and steps have to be worked out again.
    pub(super) fn needs_plan(&self) -> bool {
        // What it is made of and where highlights are left out decides nothing about its colours.
        let others = ["name", "material", "leave_out"];
        self.0.keys().any(|k| !others.contains(&k.as_str()))
    }
}
