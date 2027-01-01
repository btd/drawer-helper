//! Effects through the MCP server.

mod common;

use common::{ARMOUR, Answer, BELT, CLOAK, SHELF, Session, area, knight, with_paints};
use serde_json::{Value, json};

/// The knight with metal armour, a cloak of cloth and a leather belt.
async fn painter() -> Session {
    let session = with_paints(&SHELF).await;
    let picture = knight(&session);
    painter_of(session, &picture).await
}

async fn painter_of(session: Session, picture: &str) -> Session {
    let areas = json!([
        area("cloak", CLOAK, json!({ "material": "cloth" })),
        area("armour", ARMOUR, json!({ "material": "metal" })),
        area(
            "belt",
            BELT,
            json!({ "share": 0.03, "material": "leather" })
        ),
    ]);
    let input = json!({ "name": "Knight", "picture": picture, "areas": areas });
    session.call("project_save", input).await;
    session
}

fn with(more: Value, revision: Value) -> Value {
    let mut input = json!({ "project": "Knight", "revision": revision });
    let more = more.as_object().unwrap().clone();
    input.as_object_mut().unwrap().extend(more);
    input
}

impl Session {
    async fn knight(&self) -> Answer {
        self.call("project_open", json!({ "project": "Knight" }))
            .await
    }

    async fn change(&self, tool: &'static str, more: Value) -> Answer {
        let revision = self.knight().await.data["revision"].clone();
        self.call(tool, with(more, revision)).await
    }

    async fn change_fails(&self, tool: &'static str, more: Value) -> String {
        let revision = self.knight().await.data["revision"].clone();
        self.fails(tool, with(more, revision)).await
    }

    async fn add(&self, effect: &str, areas: &[&str]) -> Answer {
        let own = json!({ "effect": effect, "on": [{ "areas": areas }] });
        self.change("project_replan", json!({ "effects": [own] }))
            .await
    }

    async fn look(&self, more: Value) -> Answer {
        let mut input = json!({ "project": "Knight" });
        let more = more.as_object().unwrap().clone();
        input.as_object_mut().unwrap().extend(more);
        self.call("project_picture", input).await
    }
}

fn has(text: &str, parts: &[&str]) {
    for part in parts {
        assert!(text.contains(part), "{part:?} is not in {text}");
    }
}

#[tokio::test]
async fn an_effect_is_added_changed_and_removed() {
    let session = painter().await;
    let before = session.knight().await.data;
    assert_eq!(before["effects"], json!([]));
    assert_eq!(before["areas"][0]["material"], "cloth");

    let added = session.add("mud", &["cloak", "belt"]).await;
    has(
        &added.text,
        &[
            "- mud main added: ",
            "Mud (effect, some)",
            "Shows on cloak, belt",
        ],
    );
    let mud = &added.data["effects"][0];
    assert_eq!(mud["effect"], "mud");
    assert_eq!(mud["how_much"], "some");
    assert_eq!(mud["shows_on"], json!(["cloak", "belt"]));
    assert_eq!(mud["skipped"], json!([]));
    assert_eq!(mud["places"][0]["strokes"], 2);
    let step = &mud["steps"][0];
    assert_eq!(step["step"], "main");
    assert_eq!(step["usual_colour"], "#75552F");
    assert!(step["usual_delta_e"].as_f64().unwrap() <= 8.0);
    has(step["how"].as_str().unwrap(), &["old brush"]);

    // Only how much changes, and the recipe stays.
    let more = json!({ "effects": [{ "effect": "mud", "how_much": "lot" }] });
    let changed = session.change("project_replan", more).await;
    has(
        &changed.text,
        &["No recipe changes.", "Mud (effect, a lot)"],
    );
    assert_eq!(changed.data["effects"][0]["steps"], mud["steps"]);

    // Taken away from the belt.
    let more = json!({ "effects": [{ "effect": "mud", "not_on": [{ "areas": ["belt"] }] }] });
    let changed = session.change("project_replan", more).await;
    assert_eq!(changed.data["effects"][0]["shows_on"], json!(["cloak"]));

    let undone = session.change("project_undo", json!({})).await;
    has(&undone.text, &["Effect mud changed"]);
    let more = json!({ "remove_effects": ["mud"] });
    let removed = session.change("project_replan", more).await;
    has(&removed.text, &["- mud main removed"]);
    assert_eq!(removed.data["effects"], json!([]));
    assert_eq!(removed.data["areas"], before["areas"]);
}

#[tokio::test]
async fn a_preview_of_an_effect_saves_nothing() {
    let session = painter().await;
    let more = json!({
        "effects": [{ "effect": "blood", "on": [{ "strokes": [{ "points": [[0.2, 0.2], [0.7, 0.6]] }] }] }],
        "preview": true,
    });
    let shown = session.change("project_replan", more).await;
    has(&shown.text, &["nothing is saved yet", "- blood main added"]);
    assert_eq!(
        shown.data["effects"][0]["shows_on"],
        json!(["cloak", "armour"])
    );
    assert_eq!(session.knight().await.data["effects"], json!([]));
}

#[tokio::test]
async fn areas_that_an_effect_does_not_suit_are_named_with_the_reason() {
    let session = painter().await;
    let added = session.add("rust", &["cloak", "armour"]).await;
    let rust = &added.data["effects"][0];
    assert_eq!(rust["shows_on"], json!(["armour"]));
    let skipped = json!([{
        "area": "cloak",
        "reason": { "material": "cloth" },
        "message": "cloak: rust does not suit cloth",
    }]);
    assert_eq!(rust["skipped"], skipped);
    has(
        &added.text,
        &[
            "Shows on armour",
            "Left out: cloak: rust does not suit cloth",
        ],
    );

    // The strokes stay and show when the material is another one.
    let more = json!({ "areas": [{ "name": "cloak", "material": "metal" }] });
    let changed = session.change("project_replan", more).await;
    let on = &changed.data["effects"][0]["shows_on"];
    assert_eq!(*on, json!(["cloak", "armour"]));
    assert_eq!(changed.data["changes"], json!([]));
    let more = json!({ "areas": [{ "name": "cloak", "material": null }] });
    let changed = session.change("project_replan", more).await;
    assert_eq!(changed.data["areas"][0]["material"], Value::Null);
    assert_eq!(changed.data["effects"][0]["skipped"], json!([]));
}

#[tokio::test]
async fn mistakes_with_effects_are_explained() {
    let session = painter().await;
    let cases = [
        (json!({ "effect": "mud" }), "say where it goes in on"),
        (
            json!({ "effect": "rust", "on": [{ "areas": ["belt", "cloak"] }] }),
            "belt: rust does not suit leather",
        ),
        (
            json!({ "effect": "mud", "on": [{ "strokes": [{ "points": [[0.97, 0.97]], "radius": 0.005 }] }] }),
            "outside of every area",
        ),
        (json!({ "effect": "slime", "on": [] }), "expected one of"),
        (
            json!({ "effect": "mud", "how_much": "much" }),
            "expected one of",
        ),
        (
            json!({ "effect": "mud", "on": [{ "areas": ["belt"] }], "colours": { "light": "#FFFFFF" } }),
            "mud has no step light",
        ),
    ];
    for (own, message) in cases {
        let text = session
            .request_error("project_replan", json!({ "effects": [own] }))
            .await;
        has(&text, &[message]);
    }
    let gone = json!({ "remove_effects": ["mud"] });
    let text = session.change_fails("project_replan", gone).await;
    has(&text, &["mud"]);
    let wrong = json!({ "areas": [{ "name": "cloak", "material": "paper" }] });
    let text = session.request_error("project_replan", wrong).await;
    has(&text, &["cloth"]);
    assert_eq!(session.knight().await.data["effects"], json!([]));
}

impl Session {
    /// The message of a call that fails, also if its input cannot be read.
    async fn request_error(&self, tool: &'static str, more: Value) -> String {
        let revision = self.knight().await.data["revision"].clone();
        let input = with(more, revision).as_object().unwrap().clone();
        let request = rmcp::model::CallToolRequestParams::new(tool).with_arguments(input);
        match self.client.call_tool(request).await {
            Ok(result) => {
                let text = result.content[0].as_text().unwrap().text.clone();
                assert_eq!(result.is_error, Some(true), "{text}");
                text
            }
            Err(error) => error.to_string(),
        }
    }
}

#[tokio::test]
async fn pictures_show_effects_and_can_be_clean() {
    let session = painter().await;
    let label = session.knight().await.data["pictures"][0]["label"].clone();
    let painted = json!({ "picture": label, "painted": true });
    let before = session.look(painted.clone()).await;
    let whole = session.look(json!({})).await;
    session.add("mud", &["cloak", "armour", "belt"]).await;

    let with = session.look(painted).await;
    assert_eq!(with.data["effects"], json!(["mud"]));
    has(&with.text, &["3 areas in their planned colours, and mud"]);
    assert_ne!(with.files, before.files);
    let clean = session
        .look(json!({ "picture": label, "clean": true }))
        .await;
    assert_eq!(clean.files, before.files);
    assert_eq!(clean.data["effects"], json!([]));

    let all = session.look(json!({})).await;
    assert_ne!(all.files, whole.files);
    let clean = session.look(json!({ "clean": true })).await;
    assert_eq!(clean.files, whole.files);
}

#[tokio::test]
async fn effects_and_amounts_are_shown_to_choose_from() {
    let session = painter().await;
    session.add("mud", &["cloak"]).await;
    let all = session.look(json!({ "effects": "choices" })).await;
    assert_eq!(all.images, 1);
    assert_eq!(all.data["in_use"], json!(["mud"]));
    let suits = all.data["suits"].as_array().unwrap();
    assert!(suits.contains(&json!("rust")) && suits.contains(&json!("mud")));
    has(&all.text, &["In use: mud"]);

    let mud = session.look(json!({ "effects": "mud" })).await;
    assert_eq!(mud.images, 1);
    assert_eq!(mud.data["in_use"], "some");
    has(&mud.text, &["a little, some and a lot"]);
    let blood = session.look(json!({ "effects": "blood" })).await;
    assert_eq!(blood.data["in_use"], Value::Null);

    for more in [
        json!({ "effects": "mud", "painted": true }),
        json!({ "effects": "mud", "clean": true }),
        json!({ "highlights": "cloak", "effects": "mud" }),
        json!({ "highlights": "cloak", "clean": true }),
    ] {
        let mut input = json!({ "project": "Knight" });
        let more = more.as_object().unwrap().clone();
        input.as_object_mut().unwrap().extend(more);
        has(&session.fails("project_picture", input).await, &["without"]);
    }
}

#[tokio::test]
async fn colours_and_paints_of_an_effect_are_chosen() {
    let session = painter().await;
    session.add("rust", &["armour"]).await;
    let usual = session.knight().await.data["effects"][0]["steps"].clone();

    let colours = json!({ "light": "#C07030" });
    let more = json!({ "effects": [{ "effect": "rust", "colours": colours }] });
    let changed = session.change("project_replan", more).await;
    let steps = &changed.data["effects"][0]["steps"];
    assert_eq!(steps[0], usual[0]);
    assert_eq!(steps[1]["source"], "given");
    assert_eq!(steps[1]["original_colour"], "#C07030");
    assert!(steps[1].get("usual_colour").is_none());

    // An owned paint instead of the mix.
    let paints = json!({ "dark": { "code": "72.008" } });
    let more = json!({ "effects": [{ "effect": "rust", "paints": paints, "colours": { "light": null } }] });
    let changed = session.change("project_replan", more).await;
    let steps = &changed.data["effects"][0]["steps"];
    assert_eq!(steps[1], usual[1]);
    let own = &steps[0]["recommended"]["ingredients"];
    assert_eq!(own.as_array().unwrap().len(), 1);
    assert_eq!(own[0]["paint"]["code"], "72.008");

    // A metallic that is not owned yet.
    let on = json!([{ "areas": ["armour"] }]);
    let paints = json!({ "metal": { "code": "72.054" } });
    let more = json!({ "effects": [{ "effect": "chips", "on": on, "paints": paints }] });
    session.change("project_replan", more).await;
    let wanted = session.call("project_shopping", json!({})).await;
    let needed = wanted.data["needed"].as_array().unwrap();
    let metal = needed.iter().find(|w| w["paint"]["code"] == "72.054");
    let why = &metal.unwrap()["for"][0];
    assert_eq!(why["effect"], "chips");
    assert_eq!(why["step"], "metal");
    assert!(why.get("area").is_none());
}

#[tokio::test]
async fn steps_of_effects_are_marked_and_come_after_all_areas() {
    let session = painter().await;
    session.add("blood", &["armour"]).await;
    let opened = session.knight().await;
    let total = opened.data["progress"]["total"].as_u64().unwrap();
    has(&opened.text, &["Blood (effect, some)", "Flick drops"]);
    let mut done = Vec::new();
    for area in opened.data["areas"].as_array().unwrap() {
        done.push(json!({ "area": area["name"] }));
    }
    let more = json!({ "done": done });
    let marked = session.change("project_update", more).await;
    assert_eq!(marked.data["progress"]["done"], total - 1);
    assert_eq!(marked.data["next"]["effect"], "blood");
    let next = json!({ "project": "Knight", "next": true });
    let next = session.call("project_open", next).await;
    has(&next.text, &["Next: blood main", "How: Flick drops"]);
    assert_eq!(next.data["areas"], json!([]));
    assert_eq!(next.data["effects"][0]["effect"], "blood");

    let more = json!({ "done": [{ "effect": "blood", "step": "main" }] });
    let marked = session.change("project_update", more).await;
    has(&marked.text, &["Done: blood main", "All steps are done"]);
    let both = json!({ "done": [{ "effect": "blood", "area": "belt" }] });
    session.request_error("project_update", both).await;

    // It is gone only after a yes.
    let gone = json!({ "remove_effects": ["blood"] });
    let text = session.change_fails("project_replan", gone).await;
    has(&text, &["blood main", "lose_done"]);
    let gone = json!({ "remove_effects": ["blood"], "lose_done": true });
    session.change("project_replan", gone).await;
}

#[tokio::test]
async fn notes_say_what_to_expect_of_an_effect() {
    let session = painter().await;
    let chips = session.add("chips", &["armour"]).await;
    let steps = chips.data["effects"][0]["steps"].as_array().unwrap();
    assert_eq!(steps.len(), 1);
    has(&chips.text, &["Note: Without bare metal"]);
    let blood = session.add("blood", &["armour"]).await;
    has(&blood.text, &["Note: It dries matt"]);

    session.own(&["72.052"]).await;
    let more = json!({ "use_shelf": true });
    let again = session.change("project_replan", more).await;
    let steps = again.data["effects"][0]["steps"].as_array().unwrap();
    assert_eq!(steps[1]["step"], "metal");
    assert!(!again.text.contains("Without bare metal"));
}

// Highlights in places

#[tokio::test]
async fn a_highlight_is_left_out_in_places() {
    let session = with_paints(&SHELF).await;
    let folds = image::RgbImage::from_fn(300, 300, |x, y| {
        let light = ((f64::from(x + y) / 12.0).sin() * 60.0 + 128.0) as u8;
        image::Rgb([light; 3])
    });
    let path = session.dir.path().join("folds.png");
    folds.save(&path).unwrap();
    let session = painter_of(session, path.to_str().unwrap()).await;
    let steps =
        json!({ "areas": [{ "name": "armour", "steps": ["shadow", "base", "highlight"] }] });
    session.change("project_replan", steps).await;
    let before = session.knight().await.data;
    let painted = json!({ "picture": "reference", "painted": true });
    let everywhere = session.look(painted.clone()).await;

    let leave_out = |spots: Value| json!({ "areas": [{ "name": "armour", "leave_out": spots }] });
    let light_of = |answer: &Answer| answer.data["areas"][1]["steps"][2].clone();
    let part = json!({ "highlight": { "strokes": [{ "points": [[0.6, 0.1], [0.6, 0.6]], "radius": 0.1 }] } });
    let left = session.change("project_replan", leave_out(part)).await;
    has(&left.text, &["armour: highlight is painted only in places"]);
    assert_eq!(left.data["changes"], json!([]));
    assert_eq!(light_of(&left)["painted"], "in_places");
    assert_eq!(
        light_of(&left)["recommended"],
        before["areas"][1]["steps"][2]["recommended"]
    );
    let some = session.look(painted.clone()).await;
    assert!(some.files != everywhere.files);

    let all = json!({ "highlight": { "areas": ["armour"] } });
    let nowhere = session.change("project_replan", leave_out(all)).await;
    has(&nowhere.text, &["armour: highlight shows nowhere", "null"]);
    assert_eq!(light_of(&nowhere)["painted"], "nowhere");
    assert_eq!(
        session.knight().await.data["areas"][1],
        nowhere.data["areas"][1]
    );

    let again = session
        .change("project_replan", leave_out(Value::Null))
        .await;
    assert!(light_of(&again).get("painted").is_none());
    assert_eq!(session.look(painted).await.files, everywhere.files);

    let wrong = leave_out(json!({ "base": { "areas": ["armour"] } }));
    let error = session.change_fails("project_replan", wrong).await;
    has(&error, &["leave_out base", "only highlights"]);
}
