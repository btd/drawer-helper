//! Runs the server in process and talks to it as an MCP client.

mod common;
#[path = "../../core/tests/common/mod.rs"]
mod core;

use std::{fs, path::PathBuf};

use core::photo_of::{self, Shot, photo_of_sheet};

use common::{ARMOUR, Answer, BELT, CLOAK, SHELF, Session, area, connect, knight, with_paints};
use serde_json::{Value, json};

#[tokio::test]
async fn completes_the_handshake_and_lists_the_tools() {
    let session = connect().await;
    let info = session.client.peer_info().unwrap();
    assert_eq!(info.server_info.as_ref().unwrap().name, "paint-helper");
    let mut tools = session.client.list_all_tools().await.unwrap();
    tools.sort_by(|a, b| a.name.cmp(&b.name));
    let names: Vec<_> = tools.iter().map(|t| t.name.as_ref()).collect();
    assert_eq!(
        names,
        [
            "mix_try",
            "model_view",
            "paint_replacements",
            "paint_search",
            "project_delete",
            "project_list",
            "project_open",
            "project_picture",
            "project_replan",
            "project_save",
            "project_shopping",
            "project_undo",
            "project_update",
            "recipe_find",
            "reference_plan",
            "shelf_add",
            "shelf_kinds",
            "shelf_list",
            "shelf_update",
            "swatch_list",
            "swatch_measure",
            "swatch_remove",
            "swatch_restore",
            "swatch_save",
            "swatch_sheet"
        ]
    );
    assert!(tools.iter().all(|t| t.description.is_some()));
}

// recipe_find with one target

#[tokio::test]
async fn finds_a_recipe_for_a_colour() {
    let session = with_paints(&SHELF).await;
    let answer = session
        .find(json!([{ "name": "cloak", "colour": "#2F6F73" }]))
        .await;
    let result = &answer.data["results"][0];
    assert_eq!(result["name"], "cloak");
    assert_eq!(result["confidence"], "estimated");
    let recipe = &result["recommended"];
    let ingredients = recipe["ingredients"].as_array().unwrap();
    let mut drops = 0;
    for i in ingredients {
        assert_eq!(i["paint"]["owned"], true);
        assert_eq!(i["colour_used"], "chart");
        drops += i["drops"].as_u64().unwrap();
        // The text alone is enough to mix it.
        let part = format!(
            "{} drop{} Vallejo {} {}",
            i["drops"],
            if i["drops"] == 1 { "" } else { "s" },
            i["paint"]["code"].as_str().unwrap(),
            i["paint"]["name"].as_str().unwrap()
        );
        assert!(
            answer.text.contains(&part),
            "{part} missing in {}",
            answer.text
        );
    }
    assert!((1..=6).contains(&drops));
    assert!(recipe["predicted_hex"].as_str().unwrap().starts_with('#'));
    assert!(recipe["delta_e"].is_number());
    assert!(answer.text.ends_with("before painting the model."));
    assert!(answer.data.get("shopping_list").is_none());
    assert_eq!(answer.images, 1);
}

#[tokio::test]
async fn matches_a_paint_the_user_does_not_own() {
    let session = with_paints(&SHELF).await;
    let answer = session
        .find(json!([{ "paint": { "code": "72.024" } }]))
        .await;
    let result = &answer.data["results"][0];
    assert!(result["name"].as_str().unwrap().contains("72.024"));
    let text = result["recommended"].to_string();
    assert!(!text.contains("72.024"));
}

#[tokio::test]
async fn an_empty_shelf_explains_how_to_add_paints() {
    let session = connect().await;
    let answer = session.find(json!([{ "colour": "#2F6F73" }])).await;
    assert!(answer.text.starts_with("No paints on the shelf yet"));
    assert!(answer.text.contains("shelf_add"));
    assert_eq!(answer.data["results"][0]["recommended"], Value::Null);
}

#[tokio::test]
async fn a_shelf_without_mixable_paints_names_the_types() {
    let session = with_paints(&["72.052", "73.201"]).await;
    let answer = session.find(json!([{ "colour": "#2F6F73" }])).await;
    assert!(answer.text.contains("metallic, wash"), "{}", answer.text);
}

#[tokio::test]
async fn a_single_mixable_paint_is_offered() {
    let session = with_paints(&["72.001", "72.052"]).await;
    let answer = session.find(json!([{ "colour": "#101010" }])).await;
    let result = &answer.data["results"][0];
    assert_eq!(result["verdict"], "out_of_reach");
    assert_eq!(
        result["recommended"]["ingredients"][0]["paint"]["code"],
        "72.001"
    );
}

#[tokio::test]
async fn names_owned_paints_without_a_colour() {
    let session = with_paints(&["72.001", "70.761"]).await;
    let answer = session.find(json!([{ "colour": "#808080" }])).await;
    assert!(answer.data["notes"][0].as_str().unwrap().contains("70.761"));
    assert!(answer.text.contains("no colour value"));
}

#[tokio::test]
async fn explains_targets_it_cannot_read() {
    let session = with_paints(&["72.001"]).await;
    for (target, expected) in [
        (json!({ "colour": "teal" }), "#133C7D"),
        (
            json!({ "paint": { "code": "70.761" } }),
            "has no colour value",
        ),
        (json!({ "paint": { "name": "Black" } }), "72.051"),
        (json!({ "paint": { "name": "Majic Blue" } }), "72.021"),
        (json!({}), "exactly one"),
        (
            json!({ "colour": "#fff", "paint": { "code": "72.001" } }),
            "exactly one",
        ),
    ] {
        let message = session
            .fails("recipe_find", json!({ "targets": [target] }))
            .await;
        assert!(message.contains(expected), "{message}");
    }
    let message = session.fails("recipe_find", json!({ "targets": [] })).await;
    assert!(message.contains("Example"));
}

#[tokio::test]
async fn uses_a_shelf_edited_by_hand_between_calls() {
    let session = with_paints(&["72.001"]).await;
    let used = |answer: Answer| {
        answer.data["results"][0]["recommended"]["ingredients"][0]["paint"]["code"].clone()
    };
    let target = json!([{ "colour": "#000000" }]);
    assert_eq!(used(session.find(target.clone()).await), "72.001");
    let text = fs::read_to_string(session.shelf_file()).unwrap();
    fs::write(session.shelf_file(), text.replace("72.001", "72.051")).unwrap();
    assert_eq!(used(session.find(target.clone()).await), "72.051");

    fs::write(session.shelf_file(), "{ \"version\": 1 }").unwrap();
    let message = session
        .fails("recipe_find", json!({ "targets": target }))
        .await;
    assert!(
        message.contains("shelf.json") && message.contains("paints"),
        "{message}"
    );
}

// Advice

async fn advice(session: &Session, target: Value) -> (Value, String) {
    let answer = session.find(json!([target])).await;
    (answer.data["results"][0].clone(), answer.text)
}

#[tokio::test]
async fn says_whether_to_mix_or_buy() {
    let session = with_paints(&["72.001", "72.051"]).await;

    let (result, text) = advice(&session, json!({ "colour": "#FFFFFF" })).await;
    assert_eq!(
        (&result["advice"], &result["suggested"]),
        (&json!("mix"), &Value::Null)
    );
    assert!(text.contains("Mix it"));

    let (result, text) = advice(&session, json!({ "paint": { "code": "72.010" } })).await;
    assert_eq!(result["advice"], "buy");
    assert_eq!(result["suggested"]["paint"]["code"], "72.010");
    assert_eq!(result["suggested"]["paint"]["owned"], false);
    assert!(
        text.contains("Nothing owned is close. Buy a match: Vallejo 72.010"),
        "{text}"
    );
    assert!(text.contains("not owned") && text.contains("Compare the pot"));
    assert!(text.contains(" than wanted"));

    let (result, text) = advice(&session, json!({ "colour": { "lab": [60, -120, 100] } })).await;
    assert_eq!(
        (&result["advice"], &result["suggested"]),
        (&json!("not_reachable"), &Value::Null)
    );
    assert!(text.contains("Nothing owned is close"), "{text}");
}

#[tokio::test]
async fn a_colour_that_is_not_reached_has_named_ways_and_paints_to_buy() {
    let session = with_paints(&["72.015", "72.016", "72.019", "72.026", "72.051"]).await;
    let (shadow, text) = advice(&session, json!({ "colour": "#130747" })).await;
    assert_eq!(shadow["advice"], "not_reachable");
    let ways = shadow["alternatives"].as_array().unwrap();
    let ways = std::iter::once(&shadow["recommended"]).chain(ways);
    let ways: Vec<_> = ways.collect();
    assert!(
        ways[0]["best_in"]
            .as_array()
            .unwrap()
            .contains(&json!("overall"))
    );
    assert!(
        ways.iter().all(|w| w["difference"].is_string()),
        "{ways:#?}"
    );
    let closer = shadow["closer"].as_array().unwrap();
    assert!(!closer.is_empty());
    for paint in closer {
        assert_eq!(paint["paint"]["owned"], false);
        assert_eq!(paint["paint"]["colour_used"], "chart");
        assert!(paint["difference"].is_string());
    }
    assert!(text.contains("Nothing owned is close. Closer, but no match: "));
    assert!(text.contains("Closest overall: "), "{text}");

    let (green, text) = advice(&session, json!({ "colour": "#00FF40" })).await;
    let mix = &green["closer"][0];
    assert_eq!(mix["paint"]["code"], "72.122");
    let parts = mix["recipe"]["ingredients"].as_array().unwrap();
    assert_eq!(parts.len(), 2);
    assert!(text.contains("drops Vallejo 72.122 Bile Green (chart colour, not owned) + "));

    let (reached, _) = advice(&session, json!({ "colour": "#202430" })).await;
    assert_eq!(reached.get("closer"), None);
    assert_eq!(reached["recommended"].get("best_in"), None);
}

#[tokio::test]
async fn names_a_closer_paint_for_a_usable_mix() {
    let session = with_paints(&["72.001"]).await;
    let measured =
        json!({ "paint": { "code": "72.001" }, "measured_colour": { "lab": [50, 0, 0] } });
    session.call("shelf_update", measured).await;
    let extra = json!({ "paints": [{ "vendor": "Vallejo", "code": "1", "details": {
        "name": "Exact Grey", "range": "Game Color", "product_type": "matte", "chart_colour": { "lab": [54, 0, 0] } } }] });
    session.call("shelf_add", extra).await;
    session
        .call(
            "shelf_update",
            json!({ "paint": { "vendor": "Vallejo", "code": "1" }, "owned": false }),
        )
        .await;

    let (result, text) = advice(&session, json!({ "colour": { "lab": [54, 0, 0] } })).await;
    assert_eq!(
        (&result["verdict"], &result["advice"]),
        (&json!("near"), &json!("usable_mix"))
    );
    assert_eq!(result["suggested"]["paint"]["name"], "Exact Grey");
    assert!(text.contains("usable") && text.contains("Exact Grey"));
}

#[tokio::test]
async fn unmixable_paints_are_used_or_bought() {
    let session = with_paints(&["72.001", "72.052"]).await;
    for (code, expected) in [
        ("72.052", "use_owned"),
        ("72.055", "buy"),
        ("70.790", "discontinued"),
    ] {
        let (result, text) = advice(&session, json!({ "paint": { "code": code } })).await;
        assert_eq!(result["advice"], expected, "{text}");
        assert_eq!(
            (&result["verdict"], &result["recommended"]),
            (&Value::Null, &Value::Null)
        );
        assert!(text.contains("cannot be mixed"));
    }
}

// Several targets

#[tokio::test]
async fn plans_several_targets_with_one_shopping_list() {
    let session = with_paints(&["72.001", "72.051"]).await;
    let answer = session
        .find(json!([
            { "name": "cloak", "paint": { "code": "72.010" } },
            { "name": "banner", "paint": { "code": "72.010" } },
            { "name": "belt", "colour": "brownish" },
            { "colour": "#FFFFFF" }
        ]))
        .await;
    let names: Vec<_> = answer.data["results"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| &r["name"])
        .collect();
    assert_eq!(names, ["cloak", "banner", "#FFFFFF"]);
    assert_eq!(answer.data["errors"][0]["name"], "belt");
    assert!(answer.text.contains("belt: cannot read"));

    let needed = answer.data["shopping_list"]["needed"].as_array().unwrap();
    assert_eq!(needed.len(), 1);
    assert_eq!(needed[0]["paint"]["code"], "72.010");
    assert_eq!(needed[0]["for"], json!(["cloak", "banner"]));
    assert!(answer.text.starts_with("Shopping list"));
    assert_eq!(answer.images, 1 + 3);
}

#[tokio::test]
async fn a_stand_in_is_named_in_the_list_and_in_each_result() {
    let session = connect().await;
    let grey = |code: &str, l: f64| {
        json!({ "vendor": "Vallejo", "code": code, "details": {
            "name": format!("Violet {code}"), "range": "Game Color", "product_type": "matte",
            "chart_colour": { "lab": [l, 90, -110] } } })
    };
    let paints = json!({ "paints": [grey("a", 60.0), grey("b", 61.0), grey("c", 62.0)] });
    session.call("shelf_add", paints).await;
    for code in ["a", "b", "c"] {
        session
            .call(
                "shelf_update",
                json!({ "paint": { "vendor": "Vallejo", "code": code }, "owned": false }),
            )
            .await;
    }
    let target = |l: f64| json!({ "colour": { "lab": [l, 90, -110] } });
    let answer = session.find(json!([target(60.0), target(62.0)])).await;
    assert_eq!(
        answer.data["shopping_list"]["needed"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    for (result, closest) in answer.data["results"]
        .as_array()
        .unwrap()
        .iter()
        .zip(["a", "c"])
    {
        assert_eq!(result["suggested"]["paint"]["code"], "b");
        assert_eq!(result["closest"]["paint"]["code"], closest);
    }
    assert!(answer.text.contains("also covers other targets"));
}

#[tokio::test]
async fn says_when_nothing_needs_to_be_bought() {
    let session = with_paints(&["72.001", "72.051"]).await;
    let answer = session
        .find(json!([{ "colour": "#FFFFFF" }, { "colour": "#000000" }]))
        .await;
    assert!(
        answer
            .text
            .starts_with("Shopping list: nothing needs to be bought.")
    );
}

#[tokio::test]
async fn several_invalid_targets_are_an_error() {
    let session = with_paints(&["72.001"]).await;
    let targets = json!({ "targets": [{ "name": "a", "colour": "x" }, { "colour": "y" }] });
    let message = session.fails("recipe_find", targets).await;
    assert!(message.contains("a: ") && message.contains("target 2: "));
}

#[tokio::test]
async fn a_target_without_a_colour_has_no_image() {
    let session = with_paints(&["72.001"]).await;
    let answer = session
        .find(json!([{ "paint": { "code": "70.510" } }]))
        .await;
    assert_eq!(answer.images, 0);
    assert_eq!(answer.data["results"][0]["advice"], "buy");
}

// Search

#[tokio::test]
async fn searches_the_catalogue() {
    let session = with_paints(&["72.021"]).await;
    let answer = session
        .call("paint_search", json!({ "query": "72.021" }))
        .await;
    assert_eq!(answer.data["total"], 1);
    let paint = &answer.data["paints"][0];
    assert_eq!(
        (&paint["name"], &paint["owned"]),
        (&json!("Magic Blue"), &json!(true))
    );

    let answer = session
        .call(
            "paint_search",
            json!({ "query": "vallejo blue", "limit": 3 }),
        )
        .await;
    assert_eq!(answer.data["paints"].as_array().unwrap().len(), 3);
    assert!(answer.data["total"].as_u64().unwrap() > 3 && answer.text.contains("more"));

    let answer = session
        .call("paint_search", json!({ "query": "wash black" }))
        .await;
    let paints = answer.data["paints"].as_array().unwrap();
    assert!(paints.iter().any(|p| p["product_type"] == "wash"));

    let answer = session
        .call("paint_search", json!({ "query": "unobtainium" }))
        .await;
    assert_eq!(
        answer.data,
        json!({ "paints": [], "total": 0, "left_out": 0 })
    );
}

// Shelf

#[tokio::test]
async fn adds_a_mixed_batch_and_reports_each_paint() {
    let session = with_paints(&["72.001"]).await;
    let answer = session
        .call("shelf_add", json!({ "paints": [
            { "vendor": "Vallejo", "code": "72.021" },
            { "vendor": "Vallejo", "code": "72.001" },
            { "vendor": "Vallejo", "name": "Black" },
            { "vendor": "Vallejo", "code": "99.999" },
            { "vendor": "Vallejo", "code": "74.699", "details": { "name": "Grey Primer", "product_type": "primer" } },
            { "vendor": "Vallejo", "code": "74.698", "details": { "name": "X", "product_type": "glitter" } }
        ] }))
        .await;
    let outcomes: Vec<_> = answer.data["paints"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| &p["outcome"])
        .collect();
    assert_eq!(
        outcomes,
        [
            "added",
            "already_owned",
            "ambiguous",
            "unknown",
            "added",
            "invalid"
        ]
    );
    assert!(
        answer.data["paints"][2]["matches"]
            .as_array()
            .unwrap()
            .len()
            > 1
    );
    assert_eq!(
        answer.data["paints"][3]["missing"],
        json!(["name", "product_type", "chart_colour"])
    );
    assert!(answer.text.contains("glitter") && answer.text.contains("fluorescent"));

    let list = session.call("shelf_list", json!({})).await;
    let codes: Vec<_> = list.data["paints"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| &p["code"])
        .collect();
    assert_eq!(codes, ["72.001", "72.021", "74.699"]);
    assert_eq!(list.data["mixable_count"], 2);
}

#[tokio::test]
async fn an_empty_shelf_list_explains_how_to_start() {
    let session = connect().await;
    let list = session.call("shelf_list", json!({})).await;
    assert_eq!(
        list.data,
        json!({
            "paints": [],
            "mixable_count": 0,
            "unavailable": [],
            "kinds_off": ["speedpaint", "airbrush"],
        })
    );
    assert!(list.text.contains("shelf_add"));
}

#[tokio::test]
async fn changes_are_used_by_the_next_recipe() {
    let session = with_paints(&["72.001"]).await;
    let blue = json!({ "vendor": "Vallejo", "code": "72.021" });
    let ask = || async {
        let answer = session
            .find(json!([{ "colour": { "lab": [35, 15, -50] } }]))
            .await;
        answer.data["results"][0].clone()
    };
    assert_eq!(ask().await["verdict"], "out_of_reach");

    session.own(&["72.021"]).await;
    let measured = json!({ "paint": blue, "measured_colour": { "lab": [35, 15, -50] } });
    let update = session.call("shelf_update", measured).await;
    assert_eq!(update.data["before"]["measured_colour"], Value::Null);
    assert_eq!(
        update.data["after"]["measured_colour"],
        json!({ "lab": [35.0, 15.0, -50.0] })
    );
    assert_eq!(
        update.data["after"]["chart_colour"],
        update.data["before"]["chart_colour"]
    );
    let result = ask().await;
    assert_eq!(
        (&result["verdict"], &result["confidence"]),
        (&json!("close"), &json!("measured"))
    );

    session
        .call("shelf_update", json!({ "paint": blue, "owned": true }))
        .await;
    assert_eq!(ask().await["confidence"], "measured");
    let removed = session
        .call(
            "shelf_update",
            json!({ "paint": blue, "measured_colour": null }),
        )
        .await;
    assert_eq!(removed.data["after"]["measured_colour"], Value::Null);

    session
        .call("shelf_update", json!({ "paint": blue, "owned": false }))
        .await;
    assert!(!ask().await["recommended"].to_string().contains("72.021"));
}

#[tokio::test]
async fn corrects_details() {
    let session = with_paints(&["72.021"]).await;
    let change = json!({ "paint": { "code": "72.021" }, "details": { "product_type": "satin" } });
    let update = session.call("shelf_update", change).await;
    assert_eq!(update.data["after"]["product_type"], "satin");
    assert_eq!(update.data["after"]["name"], "Magic Blue");

    for (range, expected) in [("Game Color New", "Game Color New"), ("", "Game Color")] {
        let change = json!({ "paint": { "code": "72.021" }, "details": { "range": range } });
        let update = session.call("shelf_update", change).await;
        assert_eq!(update.data["after"]["range"], expected);
        assert!(update.text.contains(expected), "{}", update.text);
    }
}

#[tokio::test]
async fn explains_updates_it_cannot_do() {
    let session = with_paints(&["72.021"]).await;
    for (input, expected) in [
        (
            json!({ "paint": { "code": "72.021" } }),
            "nothing to change",
        ),
        (
            json!({ "paint": { "name": "Black" }, "owned": true }),
            "72.051",
        ),
        (
            json!({ "paint": { "code": "99.999" }, "owned": true }),
            "shelf_add",
        ),
        (
            json!({ "paint": { "code": "72.021" }, "measured_colour": "blue" }),
            "#133C7D",
        ),
    ] {
        let message = session.fails("shelf_update", input).await;
        assert!(message.contains(expected), "{message}");
    }
}

#[cfg(unix)]
#[tokio::test]
async fn a_failed_save_says_the_shelf_is_intact() {
    use std::os::unix::fs::PermissionsExt;
    let session = with_paints(&["72.021"]).await;
    let allow = |mode| {
        fs::set_permissions(session.dir.path(), fs::Permissions::from_mode(mode)).unwrap();
    };
    allow(0o500);
    let paints = json!({ "paints": [{ "code": "72.001" }] });
    let message = session.fails("shelf_add", paints).await;
    allow(0o700);
    assert!(message.contains("intact"), "{message}");
}

// Swatches

type Rgb = [u8; 3];

fn cell(column: u32, row: u32) -> [f64; 4] {
    let (x, y) = (f64::from(column) * 0.2, f64::from(row) * 0.2);
    [x + 0.02, y + 0.02, x + 0.18, y + 0.18]
}

/// A photo of 5 × 5 patches. All cells without a colour are light grey.
fn card(session: &Session, name: &str, patches: &[((u32, u32), Rgb)]) -> String {
    let picture = image::RgbImage::from_fn(400, 400, |x, y| {
        let patch = patches.iter().find(|(c, _)| *c == (x / 80, y / 80));
        image::Rgb(patch.map_or([225; 3], |(_, rgb)| *rgb))
    });
    let path = session.dir.path().join(name);
    picture.save(&path).unwrap();
    path.to_str().unwrap().to_owned()
}

const GREY: Rgb = [192; 3];
const BLUE: Rgb = [30, 90, 160];
const RED: Rgb = [200, 30, 40];

fn usual_card(session: &Session, name: &str) -> String {
    card(
        session,
        name,
        &[((0, 0), GREY), ((2, 2), BLUE), ((3, 2), RED)],
    )
}

fn vallejo(code: &str) -> Value {
    json!({ "vendor": "Vallejo", "code": code })
}

fn grey_card() -> Value {
    json!([{ "colour": "#C0C0C0", "label": "grey card", "area": cell(0, 0) }])
}

fn primer() -> Value {
    json!([{ "paint": vallejo("74.601"), "area": cell(0, 0) }])
}

fn tiles(tiles: &[(&str, (u32, u32))]) -> Value {
    let tiles = tiles.iter();
    tiles
        .map(|(code, (c, r))| json!({ "paint": vallejo(code), "area": cell(*c, *r) }))
        .collect()
}

/// Input to replace what is saved from a photo.
fn again(mut input: Value, revision: &Value) -> Value {
    input["revision"] = revision.clone();
    input
}

fn swatches(photo: &str, references: Value, tiles: Value) -> Value {
    json!({ "photo": photo, "references": references, "tiles": tiles })
}

#[tokio::test]
async fn measures_without_saving() {
    let session = connect().await;
    let photo = usual_card(&session, "card.png");
    let mut wanted = tiles(&[
        ("72.021", (2, 2)),
        ("72.051", (3, 3)),
        ("99.999", (3, 2)),
        ("74.601", (3, 2)),
    ]);
    let list = wanted.as_array_mut().unwrap();
    list.push(json!({ "label": "smudged", "area": cell(3, 2) }));
    list.push(json!({ "paint": { "name": "Black" }, "area": cell(3, 2) }));
    list.push(json!({ "paint": vallejo("72.052"), "area": [0.5, 0.5, 0.4, 0.6] }));
    list.push(json!({ "paint": vallejo("72.052"), "area": cell(2, 2) }));
    let answer = session
        .call("swatch_measure", swatches(&photo, primer(), wanted))
        .await;

    let data = &answer.data;
    assert_eq!(data["photo"]["file"], "card.png");
    assert_eq!(data["photo"]["id"].as_str().unwrap().len(), 64);
    let outcomes: Vec<_> = data["tiles"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["outcome"].as_str().unwrap())
        .collect();
    assert_eq!(
        outcomes,
        [
            "measured",
            "measured",
            "unsure",
            "not_measured",
            "unsure",
            "unsure",
            "not_measured",
            "measured"
        ]
    );
    let blue = &data["tiles"][0];
    assert_eq!(blue["paint"]["name"], "Magic Blue");
    assert!(blue["colour"].as_str().unwrap().starts_with('#'));
    assert!(blue["catalogue_delta_e"].as_f64().unwrap() > 0.0);
    assert!(
        data["tiles"][2]["message"]
            .as_str()
            .unwrap()
            .contains("shelf_add")
    );
    assert!(data["tiles"][5]["matches"].as_array().unwrap().len() > 1);
    assert!(
        data["warnings"][0]
            .as_str()
            .unwrap()
            .contains("74.601 Grey is only known from its chart")
    );

    assert_eq!(answer.formats, ["image/jpeg", "image/jpeg", "image/png"]);
    let places = [
        "Reference:",
        "Ready to save",
        "Unsure",
        "Not measured",
        "Warnings",
        "Nothing is saved yet",
    ];
    let places: Vec<_> = places
        .iter()
        .map(|p| answer.text.find(p).expect(p))
        .collect();
    assert!(places.is_sorted(), "{}", answer.text);
    assert!(answer.text.contains("smudged"));
    let files: Vec<_> = fs::read_dir(session.dir.path())
        .unwrap()
        .map(|f| f.unwrap().file_name())
        .collect();
    assert_eq!(files, ["card.png"]);
}

#[tokio::test]
async fn marks_uneven_and_special_paints() {
    let session = connect().await;
    let photo = card(&session, "card.png", &[((0, 0), GREY), ((2, 2), BLUE)]);
    let mut picture = image::open(&photo).unwrap().to_rgb8();
    for y in 160..240 {
        for x in 200..240 {
            picture.put_pixel(x, y, image::Rgb([90, 140, 200]));
        }
    }
    picture.save(&photo).unwrap();
    let search = session
        .call("paint_search", json!({ "query": "metallic", "limit": 1 }))
        .await;
    let metallic = &search.data["paints"][0];
    assert_eq!(metallic["product_type"], "metallic");
    let references =
        json!([{ "colour": "#C0C0C0", "label": "paper", "estimated": true, "area": cell(0, 0) }]);
    let wanted = json!([{ "paint": { "vendor": metallic["vendor"], "code": metallic["code"] }, "area": cell(2, 2) }]);
    let answer = session
        .call("swatch_measure", swatches(&photo, references, wanted))
        .await;
    assert_eq!(
        answer.data["tiles"][0]["warnings"],
        json!(["uneven", "special_finish"])
    );
    assert!(answer.data["warnings"].to_string().contains("estimate"));
    assert!(answer.text.contains("uneven") && answer.text.contains("shine"));
}

const MIXED: [u8; 3] = [70, 110, 165];

fn blue_and_white(blue: u8, white: u8) -> Value {
    json!([
        { "paint": vallejo("72.021"), "drops": blue },
        { "paint": vallejo("72.001"), "drops": white }
    ])
}

fn mixed_card(session: &Session) -> String {
    card(
        session,
        "palette.png",
        &[((0, 0), GREY), ((2, 2), BLUE), ((3, 2), MIXED)],
    )
}

#[tokio::test]
async fn a_mix_is_measured_beside_what_was_expected() {
    let session = connect().await;
    let photo = mixed_card(&session);
    let wanted = json!([
        { "mix": blue_and_white(2, 1), "area": cell(3, 2) },
        { "mix": blue_and_white(6, 1), "area": cell(3, 2) },
        { "mix": blue_and_white(1, 1), "paint": vallejo("72.021"), "area": cell(3, 2) },
    ]);
    let answer = session
        .call("swatch_measure", swatches(&photo, grey_card(), wanted))
        .await;
    let mix = &answer.data["tiles"][0];
    assert_eq!(mix["outcome"], "measured");
    assert_eq!(mix["mix"][0]["drops"], 2);
    assert_eq!(mix["mix"][1]["paint"]["name"], "Dead White");
    assert_eq!(mix["fit"], "fits");
    assert_eq!(mix["not_measured"].as_array().unwrap().len(), 2);
    assert!(mix["delta_e"].is_number() && mix.get("paint").is_none());
    let line = format!(
        "2 drops Magic Blue + 1 drop Dead White: expected {}, measured {}",
        mix["expected"].as_str().unwrap(),
        mix["colour"].as_str().unwrap()
    );
    assert!(answer.text.contains(&line), "{}", answer.text);
    for (tile, says) in [(1, "at most 6"), (2, "either a paint or a mix")] {
        let tile = &answer.data["tiles"][tile];
        assert_eq!(tile["outcome"], "not_measured");
        assert!(tile["message"].as_str().unwrap().contains(says), "{tile}");
    }
    assert!(!session.dir.path().join("swatches.json").exists());
}

#[tokio::test]
async fn a_saved_mix_is_used_and_can_be_taken_back() {
    let session = with_paints(&["72.021", "72.001", "72.005"]).await;
    let photo = mixed_card(&session);
    let save = |blue| {
        let tile = json!([{ "mix": blue_and_white(blue, 1), "area": cell(3, 2) }]);
        swatches(&photo, grey_card(), tile)
    };
    let first = session.call("swatch_save", save(2)).await;
    assert_eq!(first.data["mixes"][0]["mix"][0]["drops"], 2);
    let learned = first.data["learned"].as_array().unwrap();
    let codes: Vec<_> = learned
        .iter()
        .map(|p| p["code"].as_str().unwrap())
        .collect();
    assert!(codes.contains(&"72.021") && codes.contains(&"72.001"));
    assert_eq!(first.data["before"], Value::Null);
    assert!(first.text.contains("swatch_remove"), "{}", first.text);

    let tried = json!({ "ingredients": blue_and_white(4, 2) });
    let tried = session.call("mix_try", tried).await;
    assert_eq!(tried.data["measured"], true);
    let colour = first.data["mixes"][0]["colour"].as_str().unwrap();
    assert_eq!(tried.data["predicted_hex"], colour);
    assert!(tried.text.contains("(measured mix)"), "{}", tried.text);
    let found = session.find(json!([{ "colour": colour }])).await;
    let recipe = &found.data["results"][0]["recommended"];
    assert_eq!(recipe["measured"], true, "{recipe}");
    assert!(found.text.contains("(measured mix)"));

    let second = session
        .call("swatch_save", again(save(1), &first.data["revision"]))
        .await;
    let mut undo = second.data["before"].clone();
    assert!(second.text.contains("before"), "{}", second.text);
    undo["photo"] = json!(photo);
    session.call("swatch_save", undo).await;
    let after = session
        .call("mix_try", json!({ "ingredients": blue_and_white(2, 1) }))
        .await;
    assert_eq!(after.data["measured"], true);
    let other = session
        .call("mix_try", json!({ "ingredients": blue_and_white(1, 1) }))
        .await;
    assert!(other.data.get("measured").is_none());
    let list = session
        .call("swatch_list", json!({ "photo": "palette.png" }))
        .await;
    assert_eq!(list.data["input"]["tiles"][0]["mix"][0]["drops"], 2);
}

#[tokio::test]
async fn saved_colours_are_used_by_the_next_recipe() {
    let session = with_paints(&["72.021"]).await;
    let photo = usual_card(&session, "card.png");
    let before = fs::read(&photo).unwrap();
    let shelf = fs::read(session.shelf_file()).unwrap();
    let mut wanted = tiles(&[("72.021", (2, 2)), ("72.008", (3, 2))]);
    wanted
        .as_array_mut()
        .unwrap()
        .push(json!({ "label": "smudged", "area": cell(3, 2) }));
    let answer = session
        .call("swatch_save", swatches(&photo, grey_card(), wanted))
        .await;
    let saved = answer.data["saved"].as_array().unwrap();
    assert_eq!(saved.len(), 2);
    for change in saved {
        assert_eq!(change["before"]["colour_used"], "chart");
        assert_eq!(change["after"]["colour_used"], "photo");
        assert_eq!(change["after"]["photos"], 1);
        assert_eq!(
            change["before"]["chart_colour"],
            change["after"]["chart_colour"]
        );
        assert_eq!(change["before"]["owned"], change["after"]["owned"]);
    }
    assert_eq!(answer.data["not_saved"][0]["outcome"], "unsure");
    assert_eq!(answer.data["removed"], json!([]));
    assert!(answer.text.contains("2 paints updated") && answer.text.contains("Largest changes"));

    // The photo is only read, and only its readings are kept.
    assert_eq!(fs::read(&photo).unwrap(), before);
    assert_eq!(fs::read(session.shelf_file()).unwrap(), shelf);
    let mut files: Vec<_> = fs::read_dir(session.dir.path())
        .unwrap()
        .map(|f| f.unwrap().file_name())
        .collect();
    files.sort();
    assert_eq!(
        files,
        ["card.png", "shelf.json", "shelf.lock", "swatches.json"]
    );

    let recipe = session.find(json!([{ "colour": "#4399B2" }])).await;
    let result = &recipe.data["results"][0];
    assert_eq!(
        result["recommended"]["ingredients"][0]["colour_used"],
        "photo"
    );
    assert_eq!(result["confidence"], "estimated");
    assert!(recipe.text.contains("(photo colour)"));
    assert!(
        recipe.text.contains(
            "Based on chart or photo colours. Compare the pot or a swatch before buying."
        )
    );
}

#[tokio::test]
async fn saving_again_replaces_and_names_what_is_gone() {
    let session = connect().await;
    let photo = usual_card(&session, "card.png");
    let input = |code| swatches(&photo, grey_card(), tiles(&[(code, (2, 2))]));
    let first = session.call("swatch_save", input("72.024")).await;
    let revision = &first.data["revision"];
    let measured = session
        .call(
            "swatch_measure",
            swatches(&photo, grey_card(), tiles(&[("72.024", (2, 2))])),
        )
        .await;
    assert_eq!(measured.data["photo"]["saved_before"], true);
    assert_eq!(&measured.data["photo"]["revision"], revision);
    assert!(measured.text.contains("saved before"));
    let list = json!({ "photo": "card.png" });
    let list = session.call("swatch_list", list).await;
    assert_eq!(&list.data["revision"], revision);

    for old in [json!(null), json!("0123456789ab")] {
        let message = session
            .fails("swatch_save", again(input("72.025"), &old))
            .await;
        assert!(message.contains("swatch_list"), "{message}");
    }
    let answer = session
        .call("swatch_save", again(input("72.025"), revision))
        .await;
    assert_ne!(&answer.data["revision"], revision);
    assert_eq!(answer.data["removed"][0]["code"], "72.024");
    assert_eq!(answer.data["removed"][0]["colour_used"], "chart");
    assert!(answer.text.contains("No longer in this photo") && answer.text.contains("72.024"));
}

#[tokio::test]
async fn a_hand_given_colour_still_wins_after_saving() {
    let session = connect().await;
    let photo = usual_card(&session, "card.png");
    let update = json!({ "paint": vallejo("72.021"), "measured_colour": "#1F4E9A" });
    session.call("shelf_update", update).await;
    let answer = session
        .call(
            "swatch_save",
            swatches(&photo, grey_card(), tiles(&[("72.021", (2, 2))])),
        )
        .await;
    assert_eq!(
        answer.data["saved"][0]["after"]["measured_colour"],
        "#1F4E9A"
    );
    assert!(answer.text.contains("given by hand"), "{}", answer.text);
}

#[tokio::test]
async fn a_second_photo_improves_the_colour_and_names_odd_readings() {
    let session = connect().await;
    let save = |name: &'static str, rgb: Rgb| {
        let photo = card(&session, name, &[((0, 0), GREY), ((2, 2), rgb)]);
        session.call(
            "swatch_save",
            swatches(&photo, grey_card(), tiles(&[("72.021", (2, 2))])),
        )
    };
    save("a.png", BLUE).await;
    let second = save("b.png", [34, 94, 164]).await;
    let change = &second.data["saved"][0];
    assert_eq!(
        (&change["before"]["photos"], &change["after"]["photos"]),
        (&json!(1), &json!(2))
    );
    assert_ne!(
        change["before"]["measured_colour"],
        change["after"]["measured_colour"]
    );
    assert!(second.text.contains("2 photos"), "{}", second.text);
    assert!(!second.text.contains("far from"));
    let third = save("c.png", RED).await;
    assert!(
        third.text.contains("far from") && third.text.contains("c.png"),
        "{}",
        third.text
    );
}

#[tokio::test]
async fn explains_photos_it_cannot_measure() {
    let session = connect().await;
    let photo = usual_card(&session, "card.png");
    let blue = || tiles(&[("72.021", (2, 2))]);
    let colourless = json!({ "paints": [{ "vendor": "Mine", "code": "1",
        "details": { "name": "Grey", "product_type": "primer" } }] });
    session.call("shelf_add", colourless).await;
    let dark = card(&session, "dark.png", &[((0, 0), [20; 3]), ((2, 2), BLUE)]);
    let bright = card(
        &session,
        "bright.png",
        &[((0, 0), [255; 3]), ((2, 2), BLUE)],
    );
    let black = card(&session, "black.png", &[((0, 0), GREY), ((2, 2), [2; 3])]);
    let gif = session.dir.path().join("card.gif");
    fs::write(&gif, b"GIF89a").unwrap();
    let small = json!([{ "colour": "#C0C0C0", "area": [0.1, 0.1, 0.11, 0.11] }]);
    for (input, expected) in [
        (
            swatches("/nowhere/x.jpg", grey_card(), blue()),
            "/nowhere/x.jpg",
        ),
        (swatches(gif.to_str().unwrap(), grey_card(), blue()), "HEIC"),
        (swatches(&photo, json!([]), blue()), "neutral"),
        (
            swatches(&photo, grey_card(), json!([])),
            "no printed swatch sheet",
        ),
        (
            swatches(&dark, grey_card(), blue()),
            "reference 1 (grey card) is too dark",
        ),
        (
            swatches(&bright, grey_card(), blue()),
            "reference 1 (grey card) is overexposed",
        ),
        (swatches(&black, grey_card(), blue()), "too dark"),
        (
            swatches(
                &photo,
                json!([{ "colour": "#C04040", "area": cell(0, 0) }]),
                blue(),
            ),
            "not neutral",
        ),
        (
            swatches(
                &photo,
                json!([{ "colour": "grey", "area": cell(0, 0) }]),
                blue(),
            ),
            "#133C7D",
        ),
        (
            swatches(&photo, json!([{ "area": cell(0, 0) }]), blue()),
            "exactly one",
        ),
        (
            swatches(
                &photo,
                json!([{ "paint": { "vendor": "Mine", "code": "1" }, "area": cell(0, 0) }]),
                blue(),
            ),
            "no colour value",
        ),
        (
            swatches(
                &photo,
                json!([{ "paint": vallejo("99.999"), "area": cell(0, 0) }]),
                blue(),
            ),
            "99.999",
        ),
        (swatches(&photo, small, blue()), "too small"),
        (
            swatches(
                &photo,
                json!([{ "colour": "#C0C0C0", "area": [0.1, 0.1] }]),
                blue(),
            ),
            "[left, top, right, bottom]",
        ),
        (
            swatches(
                &photo,
                grey_card(),
                json!([{ "paint": vallejo("72.021"), "area": [0.5, 0.5, 0.4, 0.6] }]),
            ),
            "[left, top, right, bottom]",
        ),
    ] {
        for tool in ["swatch_measure", "swatch_save"] {
            let message = session.fails(tool, input.clone()).await;
            assert!(message.contains(expected), "{expected}: {message}");
        }
    }
    let unsure = swatches(&photo, grey_card(), json!([{ "area": cell(2, 2) }]));
    assert!(
        session
            .fails("swatch_save", unsure)
            .await
            .contains("nothing was changed")
    );
    assert!(!session.dir.path().join("swatches.json").exists());

    fs::write(
        session.dir.path().join("swatches.json"),
        r#"{"version": 3, "photos": []}"#,
    )
    .unwrap();
    for (tool, input) in [
        ("swatch_measure", swatches(&photo, grey_card(), blue())),
        ("swatch_list", json!({})),
        (
            "recipe_find",
            json!({ "targets": [{ "colour": "#FFFFFF" }] }),
        ),
    ] {
        let message = session.fails(tool, input).await;
        assert!(
            message.contains("swatches.json") && message.contains("version is 3"),
            "{message}"
        );
    }
}

/// Two photos: blue and red in the first, blue in the second.
async fn with_two_photos() -> Session {
    let session = connect().await;
    let first = usual_card(&session, "first.png");
    let second = card(
        &session,
        "second.png",
        &[((0, 0), GREY), ((2, 2), [40, 100, 170])],
    );
    let both = tiles(&[("72.021", (2, 2)), ("72.008", (3, 2))]);
    session
        .call("swatch_save", swatches(&first, grey_card(), both))
        .await;
    session
        .call(
            "swatch_save",
            swatches(&second, primer(), tiles(&[("72.021", (2, 2))])),
        )
        .await;
    session
}

#[tokio::test]
async fn lists_readings_by_paint_and_photo() {
    let session = with_two_photos().await;
    let all = session.call("swatch_list", json!({})).await.data;
    assert_eq!(all["paints"].as_array().unwrap().len(), 2);
    assert_eq!(all["photos"].as_array().unwrap().len(), 2);
    assert_eq!(
        all["last_references"],
        json!([{ "paint": vallejo("74.601") }])
    );
    assert!(all.get("input").is_none());

    let blue = session
        .call("swatch_list", json!({ "paint": { "code": "72.021" } }))
        .await;
    let paint = &blue.data["paints"][0];
    assert_eq!(paint["readings"].as_array().unwrap().len(), 2);
    assert_eq!(paint["readings"][0]["file"], "first.png");
    assert_eq!(paint["readings"][0]["odd"], false);
    assert!(
        paint["readings"][0]["colour"]
            .as_str()
            .unwrap()
            .starts_with('#')
    );
    assert!(paint["spread"].as_f64().unwrap() > 0.0);
    for part in ["first.png", "second.png", "chart", "photo colour", "apart"] {
        assert!(blue.text.contains(part), "{part}: {}", blue.text);
    }

    let id = all["photos"][0]["id"].as_str().unwrap();
    for photo in [id, &id[..8], "first.png"] {
        let one = session
            .call("swatch_list", json!({ "photo": photo }))
            .await
            .data;
        assert_eq!(
            one["photos"],
            json!([{ "id": id, "file": "first.png", "added": all["photos"][0]["added"], "readings": 2, "mixes": 0 }])
        );
        assert_eq!(one["paints"].as_array().unwrap().len(), 2);
        let input = &one["input"];
        assert_eq!(input["references"][0]["label"], "grey card");
        assert_eq!(input["tiles"][0]["paint"], vallejo("72.021"));
        let area = input["tiles"][0]["area"].as_array().unwrap();
        let area = area.iter().map(|v| v.as_f64().unwrap());
        assert!(area.zip(cell(2, 2)).all(|(a, b)| (a - b).abs() < 1e-9));
    }

    let unread = session
        .call("swatch_list", json!({ "paint": vallejo("72.001") }))
        .await;
    assert_eq!(unread.data["paints"], json!([]));
    assert!(unread.text.contains("No readings"));
}

/// A photo with a blue and two mixes of it.
async fn with_mixes() -> Session {
    let session = with_paints(&["72.021", "72.001", "72.010"]).await;
    let photo = card(
        &session,
        "mixes.png",
        &[
            ((0, 0), GREY),
            ((2, 2), BLUE),
            ((3, 2), [60, 90, 170]),
            ((4, 2), [90, 120, 190]),
        ],
    );
    let input = json!([
        { "paint": vallejo("72.021"), "area": cell(2, 2) },
        { "mix": blue_and_white(1, 1), "area": cell(3, 2) },
        { "mix": blue_and_white(1, 2), "area": cell(4, 2) },
    ]);
    session
        .call("swatch_save", swatches(&photo, grey_card(), input))
        .await;
    session
}

#[tokio::test]
async fn says_what_mixes_taught_about_a_paint() {
    let session = with_mixes().await;
    for (code, word, sentence) in [
        (
            "72.021",
            "stronger",
            "Stronger in mixes than expected: a drop of Magic Blue counts as ",
        ),
        (
            "72.001",
            "weaker",
            "Weaker in mixes than expected: a drop of Dead White counts as ",
        ),
    ] {
        let list = session
            .call("swatch_list", json!({ "paint": vallejo(code) }))
            .await;
        assert_eq!(list.data["strength"]["is"], word, "{}", list.text);
        assert!(list.data["strength"]["drops"].is_number());
        assert!(list.text.contains(sentence), "{}", list.text);
        assert!(list.text.contains("expected #"), "{}", list.text);
        let mixes = list.data["mixes"].as_array().unwrap();
        assert_eq!(mixes.len(), 2);
        assert_eq!(mixes[0]["mix"][1]["paint"]["name"], "Dead White");
        assert_eq!(
            (&mixes[0]["fit"], &mixes[0]["used"]),
            (&json!("fits"), &json!(true))
        );
        for field in [
            "colour",
            "expected",
            "delta_e",
            "difference",
            "photo",
            "file",
            "added",
        ] {
            assert!(!mixes[0][field].is_null(), "{field}");
        }
        assert_eq!(list.data["photos"][0]["mixes"], 2);
    }
    let other = session
        .call("swatch_list", json!({ "paint": vallejo("72.010") }))
        .await;
    assert_eq!(other.data["mixes"], json!([]));
    assert!(other.data.get("strength").is_none());

    let all = session.call("swatch_list", json!({})).await;
    assert_eq!(all.data["mixes"].as_array().unwrap().len(), 2);
    let photo = session
        .call("swatch_list", json!({ "photo": "mixes.png" }))
        .await;
    assert_eq!(photo.data["mixes"], all.data["mixes"]);
    assert!(photo.text.contains("Measured mixes:"), "{}", photo.text);
}

#[tokio::test]
async fn one_mix_is_removed_and_put_back() {
    let session = with_mixes().await;
    let file = || fs::read(session.dir.path().join("swatches.json")).unwrap();
    let before = file();
    let wrong = json!({ "photo": "mixes.png", "mix": blue_and_white(3, 1) });
    let message = session.fails("swatch_remove", wrong).await;
    assert!(
        message.contains("It has: 1 drop Magic Blue + 1 drop Dead White;"),
        "{message}"
    );
    let both =
        json!({ "photo": "mixes.png", "mix": blue_and_white(1, 1), "paint": vallejo("72.021") });
    assert!(
        session
            .fails("swatch_remove", both)
            .await
            .contains("not both")
    );

    let one = json!({ "photo": "mixes.png", "mix": blue_and_white(1, 1) });
    let answer = session.call("swatch_remove", one).await;
    assert_eq!(answer.data["changed"], json!([]));
    assert!(!answer.data["learned"].as_array().unwrap().is_empty());
    assert!(
        answer.text.contains("Count differently in mixes now: "),
        "{}",
        answer.text
    );
    let left = session.call("swatch_list", json!({})).await.data;
    assert_eq!(left["mixes"].as_array().unwrap().len(), 1);

    let removed = json!({ "removed": answer.data["removed"] });
    let back = session.call("swatch_restore", removed).await;
    assert_eq!(back.data["mixes_not_restored"], json!([]));
    assert_eq!(file(), before);
}

#[tokio::test]
async fn an_empty_list_explains_how_to_start() {
    let session = connect().await;
    let list = session.call("swatch_list", json!({})).await;
    assert_eq!(
        list.data,
        json!({ "paints": [], "mixes": [], "photos": [], "last_references": [], "worth_a_swatch": [], "project_mixes": [] })
    );
    assert!(list.text.contains("photo") && list.text.contains("grey"));
}

#[tokio::test]
async fn names_the_last_reference() {
    let session = with_two_photos().await;
    let photo = usual_card(&session, "third.png");
    let message = session
        .fails(
            "swatch_measure",
            swatches(&photo, json!([]), tiles(&[("72.021", (2, 2))])),
        )
        .await;
    assert!(
        message.contains("last photo used: Vallejo 74.601 Grey"),
        "{message}"
    );
}

#[tokio::test]
async fn removes_a_reading_or_a_photo() {
    let session = with_two_photos().await;
    let one = json!({ "photo": "first.png", "paint": vallejo("72.021") });
    let answer = session.call("swatch_remove", one.clone()).await;
    let changed = answer.data["changed"].as_array().unwrap();
    assert_eq!(changed.len(), 1);
    assert_eq!(
        (
            &changed[0]["before"]["photos"],
            &changed[0]["after"]["photos"]
        ),
        (&json!(2), &json!(1))
    );
    assert!(answer.text.contains("72.021"));
    assert!(session.fails("swatch_remove", one).await.contains("72.008"));

    let answer = session
        .call("swatch_remove", json!({ "photo": "second.png" }))
        .await;
    assert_eq!(answer.data["changed"][0]["after"]["colour_used"], "chart");
    let message = session
        .fails("swatch_remove", json!({ "photo": "second.png" }))
        .await;
    assert!(message.contains("first.png"), "{message}");
    let message = session.fails("swatch_list", json!({ "photo": "" })).await;
    assert!(message.contains("first.png"), "{message}");
}

#[tokio::test]
async fn a_removal_can_be_taken_back() {
    let session = with_two_photos().await;
    let file = || fs::read(session.dir.path().join("swatches.json")).unwrap();
    let before = file();
    let one = json!({ "photo": "first.png", "paint": vallejo("72.021") });
    let answer = session.call("swatch_remove", one).await;
    assert!(answer.text.contains("swatch_restore"));
    let removed = json!({ "removed": answer.data["removed"] });
    let back = session.call("swatch_restore", removed.clone()).await;
    assert_eq!(back.data["not_restored"], json!([]));
    assert_eq!(back.data["changed"][0]["after"]["photos"], 2);
    assert!(back.text.contains("72.021"));
    assert_eq!(file(), before);
    let twice = session.call("swatch_restore", removed.clone()).await;
    assert_eq!(twice.data["changed"], json!([]));

    let whole = json!({ "photo": "second.png" });
    let answer = session.call("swatch_remove", whole).await;
    let second = session.dir.path().join("second.png");
    let newer = json!([{ "paint": vallejo("72.021"), "area": [0.43, 0.43, 0.57, 0.57] }]);
    let newer = swatches(second.to_str().unwrap(), grey_card(), newer);
    session.call("swatch_save", newer).await;
    let old = json!({ "removed": answer.data["removed"] });
    let back = session.call("swatch_restore", old).await;
    assert_eq!(back.data["not_restored"][0]["code"], "72.021");
    assert!(back.text.contains("another reading"));

    let before = file();
    let mut unknown = removed.clone();
    unknown["removed"]["readings"][0]["code"] = json!("99.999");
    let mut no_id = removed.clone();
    no_id["removed"].as_object_mut().unwrap().remove("id");
    let mut wrong = removed;
    wrong["removed"]["added"] = json!("today");
    for (input, parts) in [
        (unknown, ["99.999", "shelf_add"]),
        (no_id, ["removed", "id"]),
        (wrong, ["removed", "added"]),
    ] {
        let message = session.fails("swatch_restore", input).await;
        for part in parts {
            assert!(message.contains(part), "{part}: {message}");
        }
    }
    assert_eq!(file(), before);
}

// swatch_sheet

#[tokio::test]
async fn makes_a_sheet_to_print() {
    let session = with_paints(&["72.021", "72.051", "74.601"]).await;
    let wanted = json!({ "paints": [{ "code": "72.051" }, { "name": "Magic Blue" }] });
    let answer = session.call("swatch_sheet", wanted.clone()).await;
    let file = PathBuf::from(answer.data["file"].as_str().unwrap());
    assert_eq!(
        file.parent().unwrap(),
        session.dir.path().join("swatch-sheets")
    );
    assert!(fs::read(&file).unwrap().starts_with(b"%PDF"));
    assert!(answer.text.contains(file.to_str().unwrap()));
    assert!(
        answer.text.contains("1 page. 2 paints: Vallejo 72.051") && answer.text.contains("74.601")
    );
    assert_eq!(answer.data["pages"], 1);
    assert_eq!(answer.data["primer"]["code"], "74.601");
    let codes = answer.data["paints"].as_array().unwrap();
    let codes: Vec<_> = codes.iter().map(|p| &p["code"]).collect();
    assert_eq!(codes, ["72.051", "72.021"]);
    assert_eq!(answer.formats, ["image/png"]);

    let mut noted = wanted;
    noted["note"] = json!("Закрасьте каждую клетку.");
    let other = session.call("swatch_sheet", noted).await;
    assert_ne!(other.data["file"], answer.data["file"]);
    assert_ne!(other.files, answer.files);
}

#[tokio::test]
async fn a_sheet_has_boxes_for_mixes() {
    let session = with_paints(&["72.021", "72.001", "72.051", "74.601"]).await;
    let only_mixes = json!({ "mixes": [blue_and_white(2, 1)] });
    let answer = session.call("swatch_sheet", only_mixes).await;
    assert_eq!(codes(&answer.data["paints"]), ["72.021", "72.001"]);
    assert_eq!(codes(&answer.data["added"]), ["72.021", "72.001"]);
    assert_eq!(answer.data["not_measured"], json!([]));
    assert_eq!(answer.data["mixes"][0][0]["drops"], 2);
    for part in [
        "1 mix: 2 drops Magic Blue + 1 drop Dead White",
        "Added because",
    ] {
        assert!(answer.text.contains(part), "{}", answer.text);
    }

    let with_paints = json!({
        "paints": [vallejo("72.051"), vallejo("72.001")],
        "mixes": [blue_and_white(2, 1)],
    });
    let answer = session.call("swatch_sheet", with_paints).await;
    assert_eq!(codes(&answer.data["paints"]), ["72.051", "72.001"]);
    assert_eq!(answer.data["added"], json!([]));
    assert_eq!(codes(&answer.data["not_measured"]), ["72.021"]);

    let twice = json!({ "mixes": [blue_and_white(2, 1), blue_and_white(4, 2)] });
    let message = session.fails("swatch_sheet", twice).await;
    assert!(message.contains("given twice"), "{message}");
    let many = json!({ "mixes": [blue_and_white(6, 1)] });
    let message = session.fails("swatch_sheet", many).await;
    assert!(message.contains("at most 6"), "{message}");
}

#[tokio::test]
async fn measures_the_mixes_of_a_printed_sheet() {
    let session = with_paints(&["72.021", "72.001", "72.019", "74.601"]).await;
    let photo = photo_of::photo_with_mixes(
        &[("72.021", Some(BLUE))],
        &[
            (&[("72.021", 2), ("72.001", 1)], Some(MIXED)),
            (&[("72.021", 1), ("72.019", 1)], None),
        ],
        &Shot::plain(1),
    );
    let file = photo_of::save(&photo, session.dir.path(), "sheet.jpg");
    let photo = file.to_str().unwrap();
    let first = session
        .call("swatch_measure", json!({ "photo": photo }))
        .await;
    assert_eq!(first.data["tiles"].as_array().unwrap().len(), 2);
    let empty = first.data["sheet"]["empty"][0].clone();
    assert_eq!(empty["mix"][1]["paint"]["code"], "72.019");
    let named = "Not painted: 1 drop Magic Blue + 1 drop Night Blue";
    assert!(first.text.contains(named), "{}", first.text);
    assert_eq!(first.data["input"]["tiles"][1]["mix"][0]["drops"], 2);

    let blue = json!({ "mix": blue_and_white(2, 1) });
    let answers = json!({ "photo": photo, "painted": [empty], "leave_out": [blue] });
    let second = session.call("swatch_measure", answers).await;
    let tiles = second.data["tiles"].as_array().unwrap();
    assert_eq!(tiles.len(), 2);
    assert_eq!(tiles[1]["mix"][1]["paint"]["code"], "72.019");
    let both = json!({ "code": "72.021", "mix": blue_and_white(2, 1) });
    let wrong = json!({ "photo": photo, "leave_out": [both] });
    let message = session.fails("swatch_measure", wrong).await;
    assert!(message.contains("either a paint or a mix"), "{message}");

    let mut input = first.data["input"].clone();
    input["photo"] = json!(photo);
    let saved = session.call("swatch_save", input).await;
    assert_eq!(saved.data["mixes"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn says_why_a_sheet_cannot_be_made() {
    let session = with_paints(&["72.021", "72.051", "74.600", "74.601"]).await;
    let black = json!([{ "code": "72.051" }]);
    for (input, part) in [
        (json!({}), "Name the paints"),
        (json!({ "paints": [{ "code": "72.019" }] }), "is not owned"),
        (json!({ "paints": [{ "code": "99.999" }] }), "no paint"),
        (
            json!({ "paints": [{ "code": "72.051" }, { "code": "72.051" }] }),
            "given twice",
        ),
        (
            json!({ "paints": black, "primer": { "code": "74.600" } }),
            "too light",
        ),
    ] {
        let message = session.fails("swatch_sheet", input).await;
        assert!(message.contains(part), "{part}: {message}");
    }
    assert!(!session.dir.path().join("swatch-sheets").exists());

    let session = with_paints(&["72.051"]).await;
    let message = session
        .fails("swatch_sheet", json!({ "paints": black }))
        .await;
    assert!(message.contains("neutral grey primer"), "{message}");
}

#[tokio::test]
async fn warns_when_most_colours_moved_the_same_way() {
    let session = connect().await;
    let grey: Rgb = [110; 3];
    let codes = ["72.050", "72.021", "72.029", "72.030", "72.120"];
    let places = [(0, 2), (1, 2), (2, 2), (3, 2), (4, 2)];
    let mut patches = vec![((0, 0), GREY)];
    patches.extend(places.map(|p| (p, grey)));
    let photo = card(&session, "card.png", &patches);
    let wanted: Vec<_> = codes.into_iter().zip(places).collect();
    let white = json!([{ "colour": "#FFFFFF", "label": "paper", "area": cell(0, 0) }]);
    let input = swatches(&photo, white, tiles(&wanted));
    let answer = session.call("swatch_measure", input).await;
    let warnings = answer.data["warnings"].to_string();
    assert!(
        warnings.contains("colours are lighter than their chart"),
        "{warnings}"
    );
    assert!(warnings.contains("(paper)"));
}

#[tokio::test]
async fn several_matching_photos_are_listed() {
    let session = with_two_photos().await;
    let other = session.dir.path().join("other");
    fs::create_dir(&other).unwrap();
    let photo = card(
        &session,
        "other/first.png",
        &[((0, 0), GREY), ((2, 2), RED)],
    );
    session
        .call(
            "swatch_save",
            swatches(&photo, grey_card(), tiles(&[("72.008", (2, 2))])),
        )
        .await;
    for tool in ["swatch_list", "swatch_remove"] {
        let message = session.fails(tool, json!({ "photo": "first.png" })).await;
        assert!(message.contains("matches 2 photos"), "{message}");
    }
}

#[tokio::test]
async fn a_better_reference_colour_carries_over() {
    let session = with_two_photos().await;
    let before = session
        .call("swatch_list", json!({ "paint": vallejo("72.021") }))
        .await
        .data;
    let update = json!({ "paint": vallejo("74.601"), "measured_colour": "#D8D8D8" });
    let answer = session.call("shelf_update", update).await;
    assert_eq!(answer.data["also_changed"], 1);
    assert!(
        answer.text.contains("1 other paint changed"),
        "{}",
        answer.text
    );
    let after = session
        .call("swatch_list", json!({ "paint": vallejo("72.021") }))
        .await
        .data;
    let colour = |data: &Value, n: usize| data["paints"][0]["readings"][n]["colour"].clone();
    assert_eq!(colour(&before, 0), colour(&after, 0));
    assert_ne!(colour(&before, 1), colour(&after, 1));

    let update = json!({ "paint": vallejo("74.601"), "measured_colour": "#C04040" });
    session.call("shelf_update", update).await;
    let list = session
        .call("swatch_list", json!({ "paint": vallejo("72.021") }))
        .await;
    let reading = &list.data["paints"][0]["readings"][1];
    assert!(reading.get("colour").is_none());
    assert!(reading["message"].as_str().unwrap().contains("not neutral"));
    assert!(list.text.contains("not neutral"));
}

#[tokio::test]
async fn a_correction_starts_from_the_saved_input() {
    let session = with_two_photos().await;
    let list = session
        .call("swatch_list", json!({ "photo": "first.png" }))
        .await;
    let mut input = list.data["input"].clone();
    input["photo"] = json!(session.dir.path().join("first.png"));
    let revision = &list.data["revision"];
    let same = session
        .call("swatch_save", again(input.clone(), revision))
        .await;
    assert_eq!(same.data["removed"], json!([]));
    assert_eq!(
        same.data["saved"][0]["before"],
        same.data["saved"][0]["after"]
    );
    input["tiles"][1]["paint"]["code"] = json!("72.009");
    let fixed = session
        .call("swatch_save", again(input, &same.data["revision"]))
        .await;
    assert_eq!(fixed.data["removed"][0]["code"], "72.008");
}

// reference_plan

impl Session {
    async fn plan(&self, areas: Value) -> Answer {
        let input = json!({ "picture": knight(self), "areas": areas });
        self.call("reference_plan", input).await
    }

    async fn plan_fails(&self, areas: Value) -> String {
        let input = json!({ "picture": knight(self), "areas": areas });
        self.fails("reference_plan", input).await
    }

    /// Content of every file in the data folder.
    fn files(&self) -> Vec<(PathBuf, Vec<u8>)> {
        let entries = fs::read_dir(self.dir.path()).unwrap();
        let mut files: Vec<_> = entries
            .map(|e| e.unwrap().path())
            .map(|path| (path.clone(), fs::read(path).unwrap()))
            .collect();
        files.sort();
        files
    }
}

fn step_names(area: &Value) -> Vec<&str> {
    let steps = area["steps"].as_array().unwrap();
    steps.iter().map(|s| s["step"].as_str().unwrap()).collect()
}

#[tokio::test]
async fn plans_a_miniature_from_a_picture() {
    let session = with_paints(&SHELF).await;
    let gem = area("gem", [0.1, 0.1, 0.11, 0.11], json!({}));
    let areas = json!([
        area("cloak", CLOAK, json!({ "surface": "textured" })),
        area("armour", ARMOUR, json!({ "paint": vallejo("72.054") })),
        area("belt", BELT, json!({})),
        gem,
    ]);
    knight(&session);
    let before = session.files();
    let answer = session.plan(areas).await;
    assert_eq!(session.files(), before);
    assert_eq!(answer.formats, ["image/jpeg", "image/png", "image/png"]);

    let data = &answer.data;
    let [cloak, armour, belt] = [0, 1, 2].map(|i| &data["areas"][i]);
    assert_eq!(cloak["name"], "cloak");
    assert_eq!(cloak["surface"], "textured");
    assert_eq!(cloak["size"], "normal");
    assert_eq!(step_names(cloak), ["shadow", "base", "dry_brush"]);
    let shadow = &cloak["steps"][0];
    assert_eq!(shadow["source"], "measured");
    assert_eq!(shadow["optional"], false);
    assert_eq!(shadow["original_colour"], "#2D465F");
    assert_eq!(shadow["less_vivid"], false);
    assert_eq!(shadow["aim"], shadow["original_colour"]);
    assert_eq!(shadow["original_delta_e"], shadow["recommended"]["delta_e"]);
    assert!(shadow["verdict"].is_string() && shadow["advice"].is_string());
    assert!(!cloak["paints"].as_array().unwrap().is_empty());
    assert_eq!(cloak["warnings"], json!([]));

    assert_eq!(step_names(armour), ["base"]);
    assert_eq!(armour["steps"][0]["advice"], "buy");
    assert_eq!(armour["steps"][0]["aim"], Value::Null);
    assert_eq!(belt["size"], "small");
    assert_eq!(step_names(belt), ["base"]);
    assert_eq!(data["not_planned"][0]["name"], "gem");
    let needed = data["shopping_list"]["needed"].as_array().unwrap();
    let metal = |l: &&Value| l["paint"]["code"] == "72.054";
    let needed = needed.iter().find(metal).unwrap();
    assert_eq!(needed["for"], json!(["armour base"]));
    assert!(
        !data["take_from_shelf"]["needed"]
            .as_array()
            .unwrap()
            .is_empty()
    );

    let order = [
        "Shopping list",
        "Take from the shelf",
        "cloak",
        "Shadow",
        "Highlight",
        "armour",
        "Not planned",
        "light",
        "dry swatch",
    ];
    let mut from = 0;
    for part in order {
        let at = answer.text[from..].find(part);
        from += at.unwrap_or_else(|| panic!("{part} after {from} in {}", answer.text));
    }
    for part in ["textured", "small", "gem", "drop", "delta E"] {
        assert!(answer.text.contains(part), "{part} in {}", answer.text);
    }
}

#[tokio::test]
async fn given_and_less_vivid_colours_are_explained() {
    let session = with_paints(&SHELF).await;
    let vivid = json!({ "name": "glow", "steps": ["base"], "share": 0.1,
        "colours": { "base": "#7B1FA2" } });
    let answer = session
        .plan(json!([area("cloak", CLOAK, json!({})), vivid]))
        .await;
    let glow = &answer.data["areas"][1]["steps"][0];
    assert_eq!(glow["source"], "given");
    assert_eq!(glow["less_vivid"], false);
    assert_eq!(glow["aim"], "#7B1FA2");
    assert!(answer.text.contains("as you gave it"), "{}", answer.text);

    // The same colour measured in a picture.
    let codes = [&SHELF[..], &["72.013", "72.014", "72.015"]].concat();
    let session = with_paints(&codes).await;
    let path = session.dir.path().join("glow.png");
    let glow = image::RgbImage::from_pixel(50, 50, image::Rgb([150, 20, 200]));
    glow.save(&path).unwrap();
    let input = json!({ "picture": path, "areas": [area("glow", [0.0, 0.0, 1.0, 1.0], json!({ "steps": ["base"] }))] });
    let answer = session.call("reference_plan", input).await;
    let step = &answer.data["areas"][0]["steps"][0];
    assert_eq!(step["original_colour"], "#9614C8");
    assert_eq!(step["less_vivid"], true, "{step}");
    assert_ne!(step["aim"], step["original_colour"]);
    assert!(answer.text.contains("less vivid"), "{}", answer.text);
}

#[tokio::test]
async fn highlights_are_steps_with_a_way_to_paint_them() {
    let session = with_paints(&SHELF).await;
    let steps = json!(["edges", "dry_brush", "base", "shadow"]);
    let answer = session
        .plan(json!([
            area(
                "cloak",
                CLOAK,
                json!({ "steps": steps, "colours": { "edges": "#C4AE88" } })
            ),
            area(
                "armour",
                ARMOUR,
                json!({ "steps": ["base", "edges"], "colours": { "base": "#ffffff" } })
            ),
        ]))
        .await;
    let cloak = &answer.data["areas"][0];
    assert_eq!(step_names(cloak), ["shadow", "base", "dry_brush", "edges"]);
    let how = |area: &Value, n: usize| area["steps"][n]["how"].as_str().unwrap().to_owned();
    assert!(how(cloak, 1).contains("Over the shadow"));
    assert!(how(cloak, 2).contains("almost dry"));
    assert!(how(cloak, 3).contains("edges"));
    assert_eq!(cloak["steps"][3]["original_colour"], "#C4AE88");
    assert_eq!(cloak["not_visible"], json!([]));
    // No shadow is before it, and white gets no lighter.
    let armour = &answer.data["areas"][1];
    assert_eq!(step_names(armour), ["base"]);
    assert!(how(armour, 0).contains("whole area"));
    assert_eq!(armour["not_visible"], json!(["edges"]));
    for part in [
        "- Highlight · dry brush",
        "- Highlight · edges",
        "Note: edges left out",
    ] {
        assert!(answer.text.contains(part), "{part} in {}", answer.text);
    }
}

#[tokio::test]
async fn explains_highlights_it_cannot_plan() {
    let session = with_paints(&SHELF).await;
    let metal = vallejo("72.054");
    let unknown = json!({ "paint": metal, "colours": { "base": "#808080" } });
    for (fields, expected) in [
        (json!({ "steps": [] }), "dry_brush and edges"),
        (json!({ "steps": ["base", "glaze"] }), "dry_brush"),
        (json!({ "surface": "wet" }), "textured"),
        (
            json!({ "steps": ["base"], "colours": { "edges": "#ffffff" } }),
            "Add edges to steps",
        ),
        (unknown, "Remove one of them"),
    ] {
        let message = session
            .plan_fails(json!([area("armour", ARMOUR, fields.clone())]))
            .await;
        assert!(message.contains(expected), "{fields}: {message}");
    }
}

#[tokio::test]
async fn shows_highlights_to_choose_from() {
    let session = with_paints(&SHELF).await;
    let given = json!({ "colours": { "base": "#ffffff" } });
    let areas = json!([
        area("cloak", CLOAK, json!({ "steps": ["base", "edges"] })),
        area("armour", ARMOUR, given),
        json!({ "name": "belt", "colours": { "base": "#553311" } }),
        json!({ "name": "strap" }),
    ]);
    let ask = |names: Value| json!({ "picture": knight(&session), "areas": areas, "show_highlights": names });
    let plain = session.call("reference_plan", ask(json!([]))).await;
    let answer = session
        .call("reference_plan", ask(json!(["Cloak", "armour"])))
        .await;
    assert_eq!(answer.images, plain.images + 2);
    assert_eq!(answer.formats.last().unwrap(), "image/jpeg");
    for part in [
        "The last 2 images show highlights to choose from",
        "- cloak with a shadow, with layers, with dry brush and with edges, in use: edges. Suggested: ",
        "- armour with a shadow, with layers, with dry brush and with edges, in use: shadow. Suggested: ",
        "Will not show on this colour: highlight, dry_brush and edges.",
    ] {
        assert!(answer.text.contains(part), "{part} in {}", answer.text);
    }
    for (names, expected) in [
        (json!(["helmet"]), "cloak, armour, belt, strap"),
        (json!(["belt"]), "no outlines"),
        (
            json!(["strap"]),
            "it needs outlines, a base colour or a paint",
        ),
        (
            json!(["cloak", "cloak", "cloak", "cloak", "cloak"]),
            "more than 4",
        ),
    ] {
        let message = session.fails("reference_plan", ask(names.clone())).await;
        assert!(message.contains(expected), "{names}: {message}");
    }
}

#[tokio::test]
async fn says_which_highlights_suit_an_area() {
    let session = with_paints(&SHELF).await;
    let fur = json!({ "surface": "textured" });
    let plate = json!({ "surface": "hard_edges", "steps": ["base", "highlight"] });
    let areas = json!([
        area("fur", CLOAK, fur),
        area("plate", ARMOUR, plate),
        area("belt", BELT, json!({ "share": 0.02, "surface": "round" })),
    ]);
    let answer = session.plan(areas).await;
    let [fur, plate, belt] = [0, 1, 2].map(|i| &answer.data["areas"][i]);
    assert_eq!(
        fur["highlights"],
        json!({
            "suggested": ["dry_brush"], "reason": "textured",
            "offered": ["highlight", "dry_brush"], "chosen": false,
        })
    );
    assert_eq!(
        plate["highlights"],
        json!({
            "suggested": ["edges"], "reason": "hard_edges",
            "offered": ["highlight", "dry_brush", "edges"], "chosen": true,
        })
    );
    assert_eq!(step_names(plate), ["base", "highlight"]);
    assert_eq!(
        belt["highlights"],
        json!({ "suggested": [], "reason": "small", "offered": [], "chosen": false })
    );
    assert_eq!(step_names(belt), ["base"]);
    for part in [
        "Highlights: dry brush, suggested because it is textured",
        "Highlights: layers, as chosen. Suggested: edges, because it has hard edges",
        "Highlights: one colour, suggested because it is small",
    ] {
        assert!(answer.text.contains(part), "{part} in {}", answer.text);
    }
    let wrong = area("fur", CLOAK, json!({ "surface": "rough" }));
    let message = session
        .fails(
            "reference_plan",
            json!({ "picture": knight(&session), "areas": [wrong] }),
        )
        .await;
    for part in ["textured", "flat", "round", "hard_edges"] {
        assert!(message.contains(part), "{part} in {message}");
    }
}

#[tokio::test]
async fn corrections_are_part_of_the_request() {
    let session = with_paints(&SHELF).await;
    let answer = session
        .plan(json!([
            area("cloak", CLOAK, json!({ "colours": { "base": { "rgb": [90, 59, 40] } } })),
            { "name": "hood", "paint": vallejo("72.021"), "steps": ["highlight", "base"] },
            { "name": "belt", "share": 0.03, "surface": "textured",
              "colours": { "base": "#5A3B28", "highlight": { "lab": [60.0, 10.0, 20.0] } } },
        ]))
        .await;
    let [cloak, hood, belt] = [0, 1, 2].map(|i| &answer.data["areas"][i]);
    let sources = |area: &Value| -> Vec<String> {
        let steps = area["steps"].as_array().unwrap();
        steps
            .iter()
            .map(|s| s["source"].as_str().unwrap().into())
            .collect()
    };
    assert_eq!(sources(cloak), ["worked_out", "given", "worked_out"]);
    assert_eq!(step_names(hood), ["base", "highlight"]);
    assert_eq!(
        hood["steps"][0]["recommended"]["ingredients"][0]["paint"]["code"],
        "72.021"
    );
    assert_eq!(hood["warnings"], json!(["share_estimated"]));
    assert_eq!(belt["share"], 0.03);
    assert_eq!(belt["size"], "small");
    assert_eq!(
        sources(belt),
        ["worked_out", "given", "given", "worked_out"]
    );
    assert!(
        answer.text.contains("worked out from the base"),
        "{}",
        answer.text
    );
}

#[tokio::test]
async fn names_areas_that_are_hard_to_tell_apart() {
    let session = with_paints(&SHELF).await;
    let grey = |name: &str, colour: &str| json!({ "name": name, "steps": ["base"], "colours": { "base": colour } });
    let answer = session
        .plan(json!([
            grey("boots", "#777777"),
            grey("robe", "#F0F0F0"),
            grey("gloves", "#7A7A7A")
        ]))
        .await;
    let alike = answer.data["alike"].as_array().unwrap();
    assert_eq!(alike.len(), 1);
    let mut names: Vec<_> = alike[0]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n.as_str().unwrap())
        .collect();
    names.sort_unstable();
    assert_eq!(names, ["boots", "gloves"]);
    let line = answer
        .text
        .lines()
        .find(|l| l.contains("tell apart"))
        .unwrap();
    assert!(line.contains("boots") && line.contains("gloves") && !line.contains("robe"));

    let apart = session
        .plan(json!([grey("boots", "#777777"), grey("robe", "#F0F0F0")]))
        .await;
    assert_eq!(apart.data["alike"], json!([]));
    assert!(!apart.text.contains("tell apart"));
}

#[tokio::test]
async fn an_empty_shelf_gets_colours_and_a_way_to_start() {
    let session = connect().await;
    let answer = session.plan(json!([area("cloak", CLOAK, json!({}))])).await;
    assert!(answer.text.contains("shelf_add"), "{}", answer.text);
    assert_eq!(
        answer.data["areas"][0]["steps"][0]["original_colour"],
        "#2D465F"
    );
}

#[tokio::test]
async fn explains_plans_it_cannot_make() {
    let session = with_paints(&SHELF).await;
    let cloak = area("cloak", CLOAK, json!({}));
    let share = |share: f64| area("cloak", CLOAK, json!({ "share": share }));
    let belt = |fields: Value| {
        let mut belt = json!({ "name": "belt" });
        belt.as_object_mut()
            .unwrap()
            .extend(fields.as_object().unwrap().clone());
        json!([belt])
    };
    let base = json!({ "base": "#5A3B28" });
    let cases = [
        (json!([]), "no areas"),
        (json!([{ "outlines": cloak["outlines"] }]), "no name"),
        (json!([cloak, cloak]), "used twice"),
        (
            json!([share(0.7), { "name": "belt", "share": 0.4, "colours": base }]),
            "1.10",
        ),
        (json!([share(1.0), area("belt", BELT, json!({}))]), "belt"),
        (belt(json!({})), "outlines"),
        (
            belt(json!({ "outlines": [[[0.1, 0.1], [0.2, 0.2]]] })),
            "3 points",
        ),
        (
            json!([area("gem", [0.1, 0.1, 0.12, 0.12], json!({}))]),
            "64",
        ),
        (
            belt(json!({ "colours": base, "paint": vallejo("72.021") })),
            "Remove",
        ),
        (belt(json!({ "colours": { "base": "brown" } })), "brown"),
        (belt(json!({ "paint": { "code": "99.999" } })), "99.999"),
        (
            belt(json!({ "paint": { "name": "Wolf Grey" } })),
            "Give the code",
        ),
    ];
    for (areas, expected) in cases {
        let message = session.plan_fails(areas.clone()).await;
        assert!(
            message.contains(expected),
            "{expected}: {message} for {areas}"
        );
    }
    for (file, content) in [("missing.png", None), ("notes.png", Some("text"))] {
        let path = session.dir.path().join(file);
        if let Some(content) = content {
            fs::write(&path, content).unwrap();
        }
        let input = json!({ "picture": path, "areas": [cloak] });
        let message = session.fails("reference_plan", input).await;
        assert!(message.contains(file), "{message}");
    }
}

#[tokio::test]
async fn plans_from_several_pictures() {
    let session = with_paints(&SHELF).await;
    let front = knight(&session);
    let back = session.dir.path().join("back.png");
    let brown = image::RgbImage::from_pixel(100, 100, image::Rgb([120, 80, 50]));
    brown.save(&back).unwrap();
    let pictures = json!([
        { "label": "front", "file": front },
        { "label": "back", "file": back },
        { "label": "detail", "file": front },
    ]);
    let areas = json!([
        area("cloak", CLOAK, json!({ "picture": "front", "share": 0.4 })),
        area("belt", BELT, json!({ "picture": "detail", "share": 0.03 })),
        area("pack", CLOAK, json!({ "picture": "back", "share": 0.2 })),
        area("boots", CLOAK, json!({})),
    ]);
    let input = json!({ "pictures": pictures, "areas": areas });
    let answer = session.call("reference_plan", input).await;
    assert_eq!(
        answer.formats,
        ["image/jpeg", "image/jpeg", "image/png", "image/png"]
    );
    let of = |n: usize| answer.data["areas"][n]["picture"].clone();
    assert_eq!([of(0), of(1), of(2)], ["front", "front", "back"]);
    assert_eq!(answer.data["not_planned"][0]["name"], "boots");
    for part in [
        "cloak (40% of the miniature, picture: front)",
        "Picture detail is the same file as front",
        "contrast between areas from different pictures is less certain",
        "front, back",
    ] {
        assert!(
            answer.text.contains(part),
            "{part} missing in {}",
            answer.text
        );
    }

    let one = session.plan(json!([area("cloak", CLOAK, json!({}))])).await;
    assert!(!one.text.contains("picture:") && !one.text.contains("less certain"));
    let both = json!({ "picture": front, "pictures": pictures, "areas": areas });
    assert!(
        session
            .fails("reference_plan", both)
            .await
            .contains("not both")
    );
    let none = json!({ "areas": areas });
    assert!(
        session
            .fails("reference_plan", none)
            .await
            .contains("no picture")
    );
}

#[tokio::test]
async fn rough_colours_are_marked_and_give_way_to_better_ones() {
    let session = with_paints(&["72.021"]).await;
    let first = usual_card(&session, "first.png");
    let second = card(
        &session,
        "second.png",
        &[((0, 0), GREY), ((2, 2), [40, 100, 170])],
    );
    let third = card(
        &session,
        "third.png",
        &[((0, 0), GREY), ((2, 2), [50, 110, 180])],
    );
    let blue = || tiles(&[("72.021", (2, 2))]);
    let paper = || json!([{ "colour": "#C0C0C0", "label": "paper", "estimated": true, "area": cell(0, 0) }]);

    let saved = session
        .call("swatch_save", swatches(&first, paper(), blue()))
        .await;
    assert_eq!(saved.data["saved"][0]["after"]["rough"], true);
    assert_eq!(saved.data["saved"][0]["before"]["rough"], false);
    let shelf = session.call("shelf_list", json!({})).await;
    assert_eq!(shelf.data["paints"][0]["rough"], true);
    assert!(shelf.text.contains("rough colour #"), "{}", shelf.text);
    let found = session
        .call("paint_search", json!({ "query": "72.021" }))
        .await;
    assert_eq!(found.data["paints"][0]["rough"], true);
    let recipe = session.find(json!([{ "colour": "#1E6AA0" }])).await;
    let used = &recipe.data["results"][0]["recommended"]["ingredients"][0];
    assert_eq!(used["paint"]["rough"], true);
    assert!(recipe.text.contains("(rough colour)"), "{}", recipe.text);

    session
        .call("swatch_save", swatches(&second, grey_card(), blue()))
        .await;
    let list = session
        .call("swatch_list", json!({ "paint": vallejo("72.021") }))
        .await;
    let readings = &list.data["paints"][0]["readings"];
    assert_eq!(readings[0]["rough"], true);
    assert_eq!(readings[0]["used"], false);
    assert_eq!(readings[1]["rough"], false);
    assert_eq!(readings[1]["used"], true);
    assert_eq!(list.data["paints"][0]["paint"]["rough"], false);
    assert!(
        list.text
            .contains("not used: rough, and there is a better reading"),
        "{}",
        list.text
    );
    let late = session
        .call("swatch_save", swatches(&third, paper(), blue()))
        .await;
    assert!(late.text.contains("not used for"), "{}", late.text);
}

#[tokio::test]
async fn finds_a_recipe_for_a_place_in_a_picture() {
    let session = with_paints(&SHELF).await;
    let file = knight(&session);
    let point = |picture: &str, at: Value| json!({ "point": { "picture": picture, "at": at } });
    let mut belt = point(&file, json!([0.7, 0.95]));
    belt["name"] = json!("belt");
    let answer = session.find(json!([belt])).await;
    let read = &answer.data["points"][0];
    assert_eq!(read["name"], "belt");
    assert_eq!(read["picture"], "knight.png");
    assert_eq!(answer.formats, ["image/png", "image/jpeg"]);
    assert!(answer.text.contains("[0.7, 0.95] of knight.png"));

    let colour = read["hex"].clone();
    let same = session.find(json!([{ "colour": colour }])).await;
    assert_eq!(
        answer.data["results"][0]["recommended"]["ingredients"],
        same.data["results"][0]["recommended"]["ingredients"]
    );
    assert_eq!(same.data["points"], Value::Null);

    // Two places in one picture share its image.
    let both = json!([
        point(&file, json!([0.2, 0.5])),
        point(&file, json!([0.7, 0.95]))
    ]);
    let both = session.find(both).await;
    assert_eq!(both.data["points"].as_array().unwrap().len(), 2);
    let jpegs = both.formats.iter().filter(|f| *f == "image/jpeg");
    assert_eq!(jpegs.count(), 1);

    let mut two = point(&file, json!([0.5, 0.5]));
    two["colour"] = json!("#fff");
    for (target, expected) in [
        (point("/nowhere/cape.jpg", json!([0.5, 0.5])), "cape.jpg"),
        (point(&file, json!([0.5, -1])), "from 0 to 1"),
        (json!({ "point": { "picture": file } }), "no point"),
        (json!({ "point": { "at": [0.5, 0.5] } }), "full path"),
        (two, "exactly one"),
    ] {
        let error = session
            .fails("recipe_find", json!({ "targets": [target] }))
            .await;
        assert!(error.contains(expected), "{error}");
    }
}

// Series, types and paints that cannot be got

#[tokio::test]
async fn refuses_a_mix_of_two_series() {
    let session = with_paints(&["72.021", "70.951"]).await;
    let parts = |list: &[&str]| -> Vec<Value> {
        let part = |code: &&str| json!({ "paint": { "code": code }, "drops": 1 });
        list.iter().map(part).collect()
    };
    let error = session
        .fails(
            "mix_try",
            json!({ "ingredients": parts(&["72.021", "70.951"]) }),
        )
        .await;
    for part in [
        "Magic Blue is Vallejo Game Color",
        "White is Vallejo Model Color",
        "never mixed",
    ] {
        assert!(error.contains(part), "{error}");
    }
    session
        .call("mix_try", json!({ "ingredients": parts(&["70.951"]) }))
        .await;
}

#[tokio::test]
async fn types_of_paint_are_switched_off_and_on() {
    let session = with_paints(&["72.021", "72.085"]).await;
    let used = |answer: &Answer, kind: &str| {
        let kinds = answer.data["kinds"].as_array().unwrap().clone();
        kinds.into_iter().find(|k| k["type"] == kind).unwrap()
    };
    let shown = session.call("shelf_kinds", json!({})).await;
    assert_eq!(
        used(&shown, "ink"),
        json!({ "type": "ink", "used": true, "owned": 1 })
    );
    for kind in ["speedpaint", "airbrush"] {
        assert_eq!(used(&shown, kind)["used"], false);
    }
    assert!(shown.text.contains("- airbrush: not used, 0 owned"));

    let search = |more: Value| {
        let mut input = json!({ "query": "yellow ink" });
        input
            .as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        input
    };
    let before = session.call("paint_search", search(json!({}))).await;
    assert!(before.data["total"].as_u64().unwrap() > 0);
    let changed = session
        .call("shelf_kinds", json!({ "off": ["ink"], "on": ["airbrush"] }))
        .await;
    assert_eq!(used(&changed, "ink")["used"], false);
    assert_eq!(used(&changed, "airbrush")["used"], true);
    let after = session.call("paint_search", search(json!({}))).await;
    assert_eq!(after.data["total"], 0);
    assert_eq!(after.data["left_out"], before.data["total"]);
    assert!(after.text.contains("all_kinds"), "{}", after.text);
    let all = session
        .call("paint_search", search(json!({ "all_kinds": true })))
        .await;
    assert_eq!(all.data["total"], before.data["total"]);
    let shelf = session.call("shelf_list", json!({})).await;
    assert_eq!(shelf.data["kinds_off"], json!(["ink", "speedpaint"]));
    assert!(shelf.text.contains("of a type the user does not use"));

    let both = json!({ "off": ["ink"], "on": ["ink"] });
    assert!(
        session
            .fails("shelf_kinds", both)
            .await
            .contains("Give it once")
    );
    let unknown = session
        .fails("shelf_kinds", json!({ "off": ["contrast"] }))
        .await;
    assert!(unknown.contains("speedpaint"), "{unknown}");
}

#[tokio::test]
async fn a_paint_that_cannot_be_got_is_not_suggested() {
    let session = with_paints(&SHELF).await;
    let red = json!([{ "colour": "#D41C1C" }]);
    let suggested = |answer: &Answer| {
        answer.data["results"][0]["suggested"]["paint"]["code"]
            .as_str()
            .map(str::to_owned)
    };
    let first = suggested(&session.find(red.clone()).await).unwrap();
    let mark =
        |unavailable: bool| json!({ "paint": { "code": first }, "unavailable": unavailable });
    let marked = session.call("shelf_update", mark(true)).await;
    assert!(marked.text.contains("the user cannot get it"));
    assert_ne!(
        suggested(&session.find(red.clone()).await),
        Some(first.clone())
    );
    let shelf = session.call("shelf_list", json!({})).await;
    assert_eq!(shelf.data["unavailable"][0]["code"], json!(first));
    session.call("shelf_update", mark(false)).await;
    assert_eq!(suggested(&session.find(red).await), Some(first.clone()));
}

#[tokio::test]
async fn several_recipes_for_a_colour_are_told_and_shown() {
    let session = with_paints(&["72.106", "70.909"]).await;
    let wanted = json!([{ "name": "coat", "colour": "#C22222" }]);
    let answer = session.find(wanted).await;
    let result = &answer.data["results"][0];
    assert_eq!(result["alternatives"].as_array().unwrap().len(), 1);
    let series = |recipe: &Value| {
        let ingredients = recipe["ingredients"].as_array().unwrap();
        ingredients[0]["paint"]["range"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let recommended = series(&result["recommended"]);
    let other = series(&result["alternatives"][0]);
    assert_ne!(recommended, other);
    for part in [
        format!("Recommended, Vallejo {recommended}: "),
        format!("Alternative 1, Vallejo {other}: "),
    ] {
        assert!(
            answer.text.contains(&part),
            "{part} missing in {}",
            answer.text
        );
    }
}

/// From the pot to a recipe and off the shelf again.
#[tokio::test]
async fn a_warpaints_paint_is_used_like_any_other() {
    let session = connect().await;
    let pots = json!({ "paints": [{ "code": "WP3001P" }, { "name": "Uniform Grey" }, { "code": "WP3200" }] });
    let added = session.call("shelf_add", pots).await;
    for part in [
        "The Army Painter WP3001 Matt Black",
        "Uniform Grey",
        "Strong Tone",
    ] {
        assert!(
            added.text.contains(part),
            "{part} missing in {}",
            added.text
        );
    }
    let fanatic = |code: &str| json!({ "vendor": "The Army Painter", "code": code });
    let of = |data: &Value, code: &str| {
        let paints = data["paints"].as_array().unwrap().iter();
        paints.clone().find(|p| p["code"] == code).cloned()
    };
    let shelf = session.call("shelf_list", json!({})).await;
    let grey = of(&shelf.data, "WP3003").unwrap();
    assert_eq!(grey["range"], "Warpaints Fanatic");
    assert_eq!(grey["product_type"], "matte");

    let change = json!({ "paint": fanatic("WP3003"), "details": { "name": "Uniform Gray" } });
    let update = session.call("shelf_update", change).await;
    assert_eq!(update.data["after"]["name"], "Uniform Gray");

    let photo = usual_card(&session, "card.png");
    let wanted = json!([{ "paint": fanatic("WP3003"), "area": cell(2, 2) }]);
    let saved = session
        .call("swatch_save", swatches(&photo, grey_card(), wanted))
        .await;
    assert_eq!(saved.data["saved"][0]["after"]["colour_used"], "photo");

    let recipe = session
        .find(json!([{ "name": "cloak", "colour": "#1E5AA0" }]))
        .await;
    let ingredients = &recipe.data["results"][0]["recommended"]["ingredients"];
    assert_eq!(ingredients.as_array().unwrap().len(), 1, "{}", recipe.text);
    assert_eq!(ingredients[0]["paint"]["code"], "WP3003");

    let gone = json!({ "paint": fanatic("WP3003"), "owned": false });
    session.call("shelf_update", gone).await;
    let shelf = session.call("shelf_list", json!({})).await;
    assert!(of(&shelf.data, "WP3003").is_none());
    assert!(of(&shelf.data, "WP3200").is_some());
}

// Paints that the user cannot get

#[tokio::test]
async fn ways_without_a_paint_are_shown_without_a_project() {
    let session = with_paints(&SHELF).await;
    let input = json!({ "paint": { "code": "72.020" } });
    let answer = session.call("paint_replacements", input.clone()).await;
    assert_eq!(answer.images, 1);
    assert_eq!(answer.data["steps"], json!([]));
    assert_eq!(answer.data["revisions"], json!([]));
    let ways = answer.data["ways"].as_array().unwrap();
    assert!(!ways.is_empty(), "{}", answer.text);
    for way in ways {
        assert!(way["delta_e"].as_f64().unwrap() <= 5.0);
        let kind = way["way"].as_str().unwrap();
        assert!(
            answer.text.contains(&format!("({kind})")),
            "{}",
            answer.text
        );
        assert_eq!(way["recipes"].is_array(), kind == "mix");
        assert_eq!(way["paint"].is_object(), kind != "mix");
    }
    assert!(answer.text.contains("No open step needs it"));
    let same = json!({ "paint": { "code": "72.020" }, "projects": [] });
    assert_eq!(
        session.call("paint_replacements", same).await.text,
        answer.text
    );

    let owned = json!({ "paint": { "code": "72.021" } });
    let answer = session.call("paint_replacements", owned).await;
    assert!(
        answer.text.contains("It is on the shelf"),
        "{}",
        answer.text
    );
    let unknown = json!({ "paint": { "code": "1" } });
    session.fails("paint_replacements", unknown).await;
}

#[tokio::test]
async fn an_own_mix_that_is_too_far_away_is_named() {
    let session = with_paints(&["72.001", "72.051"]).await;
    let input = json!({ "paint": { "code": "72.021" } });
    let answer = session.call("paint_replacements", input).await;
    let ways = answer.data["ways"].as_array().unwrap();
    assert!(ways.iter().all(|w| w["way"] != "mix"));
    assert!(answer.data["far_mix"]["difference"].is_string());
    assert!(answer.text.contains("The best own mix is too far away"));
}

// A photo of a printed sheet

/// Two painted boxes, a dark one and a white one that look empty.
fn sheet_photo(session: &Session) -> String {
    let paints = [
        ("72.021", Some(BLUE)),
        ("72.010", Some(RED)),
        ("72.051", None),
        ("72.001", None),
    ];
    let photo = photo_of_sheet(&paints, &Shot::plain(1));
    let file = photo_of::save(&photo, session.dir.path(), "sheet.jpg");
    file.to_str().unwrap().to_owned()
}

fn codes(paints: &Value) -> Vec<&str> {
    let paints = paints.as_array().unwrap().iter();
    paints.map(|p| p["code"].as_str().unwrap()).collect()
}

fn saved_codes(answer: &Answer) -> Vec<&str> {
    let saved = answer.data["saved"].as_array().unwrap().iter();
    saved
        .map(|c| c["after"]["code"].as_str().unwrap())
        .collect()
}

fn tile_codes(answer: &Answer) -> Vec<&str> {
    let tiles = answer.data["tiles"].as_array().unwrap().iter();
    tiles
        .map(|t| t["paint"]["code"].as_str().unwrap())
        .collect()
}

#[tokio::test]
async fn measures_a_printed_sheet_from_the_photo_alone() {
    let session = with_paints(&["72.021", "72.010", "74.601"]).await;
    let photo = sheet_photo(&session);
    let answer = session
        .call("swatch_measure", json!({ "photo": photo }))
        .await;
    assert_eq!(tile_codes(&answer), ["72.021", "72.010"]);
    assert_eq!(answer.images, 3);
    let sheet = &answer.data["sheet"];
    assert_eq!(sheet["primer"]["code"], "74.601");
    assert_eq!(codes(&sheet["empty"]), ["72.051"]);
    assert_eq!(codes(&sheet["is_painted"]), ["72.001"]);
    assert!(
        answer.text.contains("Not painted: Vallejo 72.051 Black"),
        "{}",
        answer.text
    );
    assert!(answer.text.contains("Ask the user"), "{}", answer.text);

    let vallejo = |code: &str| json!({ "vendor": "Vallejo", "code": code });
    let answers = json!({
        "photo": photo, "leave_out": [vallejo("72.010")], "painted": [vallejo("72.001")],
    });
    let answer = session.call("swatch_measure", answers.clone()).await;
    assert_eq!(tile_codes(&answer), ["72.021", "72.001"]);
    assert!(codes(&answer.data["sheet"]["is_painted"]).is_empty());

    let saved = session.call("swatch_save", answers).await;
    assert_eq!(saved_codes(&saved), ["72.001", "72.021"]);
    let again = session
        .call("swatch_measure", json!({ "photo": photo }))
        .await;
    assert_eq!(again.data["photo"]["saved_before"], true);
    assert_eq!(again.data["photo"]["revision"], saved.data["revision"]);
}

#[tokio::test]
async fn the_paint_of_a_box_can_be_changed() {
    let session = with_paints(&["72.021", "72.010", "74.601"]).await;
    let photo = sheet_photo(&session);
    let answer = session
        .call("swatch_measure", json!({ "photo": photo }))
        .await;
    let mut input = answer.data["input"].clone();
    input["photo"] = json!(photo);
    input["tiles"][1]["paint"] = json!({ "vendor": "Vallejo", "code": "72.012" });
    let saved = session.call("swatch_save", input).await;
    assert_eq!(saved_codes(&saved), ["72.012", "72.021"]);

    // Something neutral instead of the places for the primer.
    let own = json!({ "photo": photo, "references": [
        { "colour": "#C0C0C2", "area": answer.data["input"]["references"][0]["area"] }
    ] });
    let other = session.call("swatch_measure", own).await;
    assert_eq!(tile_codes(&other), ["72.021", "72.010"]);
    assert!(other.text.contains("1 area"), "{}", other.text);
}

#[tokio::test]
async fn says_why_a_sheet_cannot_be_measured() {
    let session = connect().await;
    let code_hidden = Shot {
        covered: Some(([176.0, 30.0], 10.0)),
        ..Shot::plain(1)
    };
    let covered = Shot {
        covered: Some(([8.0, 289.0], 9.0)),
        ..Shot::plain(1)
    };
    for (shot, part) in [(code_hidden, "cannot be read"), (covered, "one corner")] {
        let photo = photo_of_sheet(&[("72.021", Some(BLUE))], &shot);
        let file = photo_of::save(&photo, session.dir.path(), "problem.jpg");
        for tool in ["swatch_measure", "swatch_save"] {
            let message = session.fails(tool, json!({ "photo": file })).await;
            assert!(message.contains(part), "{part}: {message}");
        }
    }
    let photo = sheet_photo(&session);
    let wrong = json!({ "photo": photo, "leave_out": [{ "code": "72.090" }] });
    let message = session.fails("swatch_measure", wrong).await;
    assert!(message.contains("not on the sheet"), "{message}");
}

#[tokio::test]
async fn tells_which_colours_are_estimated_and_how_paints_look() {
    let session = with_paints(&["72.056", "72.021"]).await;
    let found = session
        .call("paint_search", json!({ "query": "72.056" }))
        .await;
    let gold = &found.data["paints"][0];
    assert_eq!(gold["colour_used"], "estimated");
    assert_eq!(gold["estimated_colour"], "#C4905E");
    assert_eq!(gold["estimated_from"], "Vallejo 72.756 Glorious Gold");
    assert_eq!(gold["chart_colour"], "#F4E3C5");
    assert_eq!(gold["look"], "metal");
    let told = "estimated #C4905E from Vallejo 72.756 Glorious Gold (used), chart #F4E3C5";
    assert!(found.text.contains(told), "{}", found.text);
    let blue = session
        .call("paint_search", json!({ "query": "72.021" }))
        .await;
    let blue = &blue.data["paints"][0];
    assert!(blue.get("look").is_none() && blue.get("estimated_colour").is_none());

    let photo = card(
        &session,
        "gold.png",
        &[((0, 0), [192; 3]), ((2, 2), [150, 110, 70])],
    );
    let input = swatches(&photo, grey_card(), tiles(&[("72.056", (2, 2))]));
    let measured = session.call("swatch_measure", input.clone()).await;
    let tile = &measured.data["tiles"][0];
    assert!(tile["catalogue_delta_e"].as_f64().unwrap() > 5.0, "{tile}");
    assert!(tile.get("chart_delta_e").is_none());
    assert!(
        measured.text.contains("estimated #C4905E"),
        "{}",
        measured.text
    );
    session.call("swatch_save", input).await;
    let shelf = session.call("shelf_list", json!({})).await;
    let told = "estimated #C4905E from Vallejo 72.756 Glorious Gold, chart #F4E3C5";
    assert!(shelf.text.contains(told), "{}", shelf.text);
}
