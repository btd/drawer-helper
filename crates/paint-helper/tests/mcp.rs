//! Runs the server in process and talks to it as an MCP client.

use std::{fs, path::PathBuf};

use paint_helper::mcp::PaintServer;
use rmcp::{
    RoleClient, ServiceExt,
    model::{CallToolRequestParams, CallToolResult},
    service::RunningService,
};
use serde_json::{Value, json};
use tempfile::TempDir;

struct Session {
    client: RunningService<RoleClient, ()>,
    dir: TempDir,
}

struct Answer {
    text: String,
    data: Value,
    images: usize,
}

async fn connect() -> Session {
    let dir = tempfile::tempdir().unwrap();
    let (client_io, server_io) = tokio::io::duplex(1 << 20);
    let server = PaintServer::new(dir.path().to_owned());
    tokio::spawn(async move { server.serve(server_io).await.unwrap().waiting().await });
    let client = ().serve(client_io).await.unwrap();
    Session { client, dir }
}

/// A session with these paints already on the shelf.
async fn with_paints(codes: &[&str]) -> Session {
    let session = connect().await;
    session.own(codes).await;
    session
}

const SHELF: [&str; 11] = [
    "72.001", "72.005", "72.008", "72.021", "72.023", "72.051", "72.096", "72.098", "72.101",
    "72.118", "72.119",
];

impl Session {
    async fn request(&self, tool: &'static str, input: Value) -> CallToolResult {
        let input = input.as_object().unwrap().clone();
        let request = CallToolRequestParams::new(tool).with_arguments(input);
        self.client.call_tool(request).await.unwrap()
    }

    async fn call(&self, tool: &'static str, input: Value) -> Answer {
        let result = self.request(tool, input).await;
        let text = result.content[0].as_text().unwrap().text.clone();
        assert_ne!(result.is_error, Some(true), "{text}");
        let images = result.content.iter().filter_map(|c| c.as_image());
        let images = images.inspect(|i| {
            assert_eq!(i.mime_type, "image/png");
            assert!(i.data.starts_with("iVBOR"));
        });
        Answer {
            text,
            images: images.count(),
            data: result.structured_content.unwrap(),
        }
    }

    /// The message of a call that must fail as a tool error.
    async fn fails(&self, tool: &'static str, input: Value) -> String {
        let result = self.request(tool, input).await;
        let text = result.content[0].as_text().unwrap().text.clone();
        assert_eq!(result.is_error, Some(true), "{text}");
        text
    }

    async fn own(&self, codes: &[&str]) {
        let paints: Vec<_> = codes
            .iter()
            .map(|c| json!({ "vendor": "Vallejo", "code": c }))
            .collect();
        self.call("shelf_add", json!({ "paints": paints })).await;
    }

    async fn find(&self, targets: Value) -> Answer {
        self.call("recipe_find", json!({ "targets": targets }))
            .await
    }

    fn shelf_file(&self) -> PathBuf {
        self.dir.path().join("shelf.json")
    }
}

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
            "paint_search",
            "recipe_find",
            "shelf_add",
            "shelf_list",
            "shelf_update"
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
    assert!(text.contains("Stop mixing and buy") && text.contains("not owned"));
    assert!(text.contains("Compare the pot"));
    assert!(text.contains(" than the target."));

    let (result, text) = advice(&session, json!({ "colour": { "lab": [60, -120, 100] } })).await;
    assert_eq!(
        (&result["advice"], &result["suggested"]),
        (&json!("not_reachable"), &Value::Null)
    );
    assert!(text.contains("Not reachable"));
}

#[tokio::test]
async fn names_a_closer_paint_for_a_usable_mix() {
    let session = with_paints(&["72.001"]).await;
    let measured =
        json!({ "paint": { "code": "72.001" }, "measured_colour": { "lab": [50, 0, 0] } });
    session.call("shelf_update", measured).await;
    let extra = json!({ "paints": [{ "vendor": "Mine", "code": "1", "details": {
        "name": "Exact Grey", "product_type": "matte", "chart_colour": { "lab": [54, 0, 0] } } }] });
    session.call("shelf_add", extra).await;
    session
        .call(
            "shelf_update",
            json!({ "paint": { "vendor": "Mine", "code": "1" }, "owned": false }),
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
        json!({ "vendor": "Mine", "code": code, "details": {
            "name": format!("Violet {code}"), "product_type": "matte",
            "chart_colour": { "lab": [l, 90, -110] } } })
    };
    let paints = json!({ "paints": [grey("a", 60.0), grey("b", 61.0), grey("c", 62.0)] });
    session.call("shelf_add", paints).await;
    for code in ["a", "b", "c"] {
        session
            .call(
                "shelf_update",
                json!({ "paint": { "vendor": "Mine", "code": code }, "owned": false }),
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
        .call("paint_search", json!({ "query": "unobtainium" }))
        .await;
    assert_eq!(answer.data, json!({ "paints": [], "total": 0 }));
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
    assert_eq!(list.data, json!({ "paints": [], "mixable_count": 0 }));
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
