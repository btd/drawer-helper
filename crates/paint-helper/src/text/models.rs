//! What a view of a 3D model shows.

use paint_core::{
    model::{PartColour, View},
    stl::Model,
};

use super::count;

const FOR_PRINTING: &str = "Most parts stand in the same place. These seem to be files for printing. Look for a folder with the parts put together, or show one part with only.";

pub fn view(model: &Model, view: &View, colours: Option<&[PartColour]>, is_one: bool) -> String {
    let mut parts = vec![shown(view, is_one)];
    let lines = model.parts.iter().enumerate().map(|(index, part)| {
        let mut line = format!("- {}", part.name);
        if let [_, others @ ..] = part.files.as_slice()
            && !others.is_empty()
        {
            line += &format!(" (the same is in {})", others.join(", "));
        }
        if view.is_hidden(part) {
            line += ", hidden";
        } else if let Some(colours) = colours {
            line += &format!(", {}", colours[index].name);
        }
        line
    });
    let lines: Vec<_> = lines.collect();
    let title = count(model.parts.len(), "part");
    parts.push(format!("{title}:\n{}", lines.join("\n")));
    if !model.unread.is_empty() {
        let lines = model.unread.iter();
        let lines: Vec<_> = lines
            .map(|u| format!("- {}: {}", u.file, u.problem))
            .collect();
        parts.push(format!("Not read:\n{}", lines.join("\n")));
    }
    parts.extend(model.for_printing.then(|| FOR_PRINTING.to_owned()));
    parts.join("\n\n")
}

fn shown(view: &View, is_one: bool) -> String {
    let side = if is_one {
        let [around, above] = view.turn;
        format!("From the {} (turn [{around}, {above}])", view.side().name())
    } else {
        "From the front, left, back and right".into()
    };
    let mut text = format!("{side}. Up is {}", view.up.name());
    if view.front != 0.0 {
        text += &format!(", front is turned by {} degrees", view.front);
    }
    if view.zoom > 1.0 {
        let [x, y] = view.centre;
        text += &format!(", enlarged {} times around [{x}, {y}]", view.zoom);
    }
    text + ". If the model does not stand upright or looks to the wrong side, give up or front."
}
