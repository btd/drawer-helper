//! Projects through the MCP server.

mod common;

use std::{fs, path::PathBuf};

use common::{ARMOUR, Answer, BELT, CLOAK, SHELF, Session, area, connect, knight, with_paints};
use serde_json::{Value, json};

/// A picture of a brown back.
fn back(session: &Session) -> String {
    let path = session.dir.path().join("back.png");
    let brown = image::RgbImage::from_fn(300, 100, |x, _| {
        image::Rgb([[90, 60, 38], [120, 80, 50], [160, 115, 80]][(x % 3) as usize])
    });
    brown.save(&path).unwrap();
    path.to_str().unwrap().to_owned()
}

fn areas() -> Value {
    json!([
        area("cloak", CLOAK, json!({ "surface": "textured" })),
        area("armour", ARMOUR, json!({ "surface": "flat" })),
        area("belt", BELT, json!({ "share": 0.03 })),
    ])
}

fn request(session: &Session, name: &str) -> Value {
    json!({ "name": name, "picture": knight(session), "areas": areas() })
}

fn with(mut input: Value, more: Value) -> Value {
    let more = more.as_object().unwrap().clone();
    input.as_object_mut().unwrap().extend(more);
    input
}

impl Session {
    async fn save(&self, name: &str) -> Answer {
        self.call("project_save", request(self, name)).await
    }

    async fn open(&self, name: &str) -> Answer {
        self.call("project_open", json!({ "project": name })).await
    }

    async fn revision(&self, name: &str) -> Value {
        self.open(name).await.data["revision"].clone()
    }

    /// Changes "Knight" with its latest revision.
    async fn change(&self, tool: &'static str, more: Value) -> Answer {
        let own = json!({ "project": "Knight", "revision": self.revision("Knight").await });
        self.call(tool, with(own, more)).await
    }

    async fn change_fails(&self, tool: &'static str, more: Value) -> String {
        let own = json!({ "project": "Knight", "revision": self.revision("Knight").await });
        self.fails(tool, with(own, more)).await
    }

    async fn lose(&self, code: &str) {
        let input = json!({ "paint": { "code": code }, "owned": false });
        self.call("shelf_update", input).await;
    }

    fn projects(&self) -> PathBuf {
        self.dir.path().join("projects")
    }

    fn folder(&self) -> PathBuf {
        let mut folders = fs::read_dir(self.projects()).unwrap();
        folders.next().unwrap().unwrap().path()
    }
}

async fn painter() -> Session {
    with_paints(&SHELF).await
}

fn has(text: &str, parts: &[&str]) {
    for part in parts {
        assert!(text.contains(part), "\"{part}\" missing in:\n{text}");
    }
}

/// The parts of a text in their order.
fn in_order(text: &str, parts: &[&str]) {
    let mut from = 0;
    for part in parts {
        let at = text[from..].find(part);
        from += at.unwrap_or_else(|| panic!("\"{part}\" missing or too early in:\n{text}"));
    }
}

/// The steps without what depends on the shelf.
fn recipes(data: &Value) -> Vec<Value> {
    let areas = data["areas"].as_array().unwrap().iter();
    areas
        .flat_map(|a| a["steps"].as_array().unwrap())
        .map(|s| {
            let fields = [
                "step",
                "verdict",
                "advice",
                "recommended",
                "alternatives",
                "suggested",
                "aim",
                "original_colour",
                "optional",
                "source",
                "original_delta_e",
                "confidence",
                "difference",
            ];
            fields
                .iter()
                .map(|f| ((*f).to_owned(), s[f].clone()))
                .collect()
        })
        .collect()
}

fn first_code(session_data: &Value, area: usize, step: usize) -> String {
    let recipe = &session_data["areas"][area]["steps"][step]["recommended"];
    recipe["ingredients"][0]["paint"]["code"]
        .as_str()
        .unwrap()
        .to_owned()
}

// Saving and opening

#[tokio::test]
async fn a_saved_plan_opens_with_the_same_recipes() {
    let session = painter().await;
    let plan = json!({ "picture": knight(&session), "areas": areas() });
    let plan = session.call("reference_plan", plan).await;
    let shelf = fs::read(session.shelf_file()).unwrap();
    let original = fs::read(session.dir.path().join("knight.png")).unwrap();

    let saved = session.save("Knight").await;
    assert_eq!(saved.images, 0);
    in_order(
        &saved.text,
        &[
            "Saved as Knight",
            "3 areas, 7 steps, 1 picture",
            "to buy",
            "Revision: ",
        ],
    );
    assert!(saved.text.lines().count() <= 5, "{}", saved.text);
    let drops = |step: &Value| {
        let used = step["recommended"]["ingredients"]
            .as_array()
            .unwrap()
            .iter();
        used.map(|i| json!({ "code": i["paint"]["code"], "name": i["paint"]["name"], "drops": i["drops"] }))
            .collect::<Vec<_>>()
    };
    let areas = plan.data["areas"].as_array().unwrap().iter();
    let planned: Vec<_> = areas
        .flat_map(|a| a["steps"].as_array().unwrap())
        .map(drops)
        .collect();
    let areas = saved.data["areas"].as_array().unwrap().iter();
    let steps = areas.flat_map(|a| a["steps"].as_array().unwrap());
    assert_eq!(
        steps.map(|s| s["recipe"].clone()).collect::<Value>(),
        json!(planned)
    );
    assert!(saved.data.to_string().len() < 5000);
    assert_eq!(fs::read(session.shelf_file()).unwrap(), shelf);
    assert_eq!(
        fs::read(session.dir.path().join("knight.png")).unwrap(),
        original
    );
    assert!(!session.dir.path().join("swatches.json").exists());

    fs::remove_file(session.dir.path().join("knight.png")).unwrap();
    let opened = session.open("knight").await;
    assert_eq!(recipes(&opened.data), recipes(&plan.data));
    assert_eq!(opened.data["revision"], saved.data["revision"]);
    assert_eq!(opened.formats, ["image/png", "image/jpeg"]);
    // The same pictures as those of the plan, in the other order.
    assert!(opened.files[0] == plan.files[1] && opened.files[1] == plan.files[0]);
    for text in ["shopping_list", "take_from_shelf", "alike"] {
        assert_eq!(opened.data[text], plan.data[text], "{text}");
    }
    let picture = &opened.data["pictures"][0];
    assert_eq!(
        (&picture["label"], &picture["kind"]),
        (&json!("reference"), &json!("reference"))
    );
    in_order(
        &opened.text,
        &[
            "Knight: 0 of 5 steps done",
            "Next: cloak shadow",
            "- Shadow: ",
            "cloak (",
            "armour (",
            "belt (",
            "Take from the shelf",
            "1 reference picture: reference",
            "before painting the model.",
        ],
    );
    assert!(!opened.text.contains("Changed on the shelf"));
}

#[tokio::test]
async fn an_area_that_cannot_be_planned_saves_nothing() {
    let session = painter().await;
    let mut input = request(&session, "Knight");
    input["areas"][1]["steps"] = json!([]);
    let error = session.fails("project_save", input).await;
    has(&error, &["armour: steps is empty", "Nothing was saved"]);
    assert!(!session.projects().exists());
    for (name, expected) in [("", "no name"), ("x".repeat(81).as_str(), "80")] {
        let error = session.fails("project_save", request(&session, name)).await;
        has(&error, &[expected]);
    }
}

#[tokio::test]
async fn chosen_recipes_and_a_note_are_saved_with_the_plan() {
    let session = painter().await;
    let own = |paints: Value| json!([{ "area": "cloak", "step": "base", "ingredients": paints }]);
    let used = json!([
        { "paint": { "code": "72.021" }, "drops": 2 }, { "paint": { "code": "72.001" }, "drops": 2 }
    ]);
    let more = json!({ "recipes": own(used), "note": "for the club" });
    let input = with(request(&session, "Knight"), more);
    let saved = session.call("project_save", input).await;
    let base = &saved.data["areas"][0]["steps"][1];
    assert_eq!(base["recipe_from"], "own");
    assert_eq!(base["recipe"][0]["drops"], 1);
    let opened = session.open("Knight").await;
    has(
        &opened.text,
        &["Note: for the club", "Your recipe: 1 drop Vallejo 72.021"],
    );

    let wrong = own(json!([{ "paint": { "code": "72.024" }, "drops": 1 }]));
    let input = with(request(&session, "Orc"), json!({ "recipes": wrong }));
    has(
        &session.fails("project_save", input).await,
        &["cloak base", "shelf_add"],
    );
    assert_eq!(fs::read_dir(session.projects()).unwrap().count(), 1);
}

#[tokio::test]
async fn a_name_that_is_taken_can_be_replaced() {
    let session = painter().await;
    session.save("Knight").await;
    session
        .change("project_update", json!({ "done": [{ "area": "belt" }] }))
        .await;
    let error = session
        .fails("project_save", request(&session, "knight"))
        .await;
    has(&error, &["1 of 5 steps", "another name", "replace"]);

    let revision = session.revision("Knight").await;
    let replace = with(request(&session, "Knight"), json!({ "replace": revision }));
    let error = session.fails("project_save", replace.clone()).await;
    has(&error, &["belt base", "lose_done", "Nothing was changed"]);
    let agreed = with(replace, json!({ "lose_done": true }));
    let saved = session.call("project_save", agreed).await;
    assert_eq!(saved.data["progress"]["done"], 0);
}

#[tokio::test]
async fn projects_are_listed_with_their_progress() {
    let session = painter().await;
    let empty = session.call("project_list", json!({})).await;
    has(
        &empty.text,
        &["No projects yet", "reference_plan", "project_save"],
    );
    assert_eq!(empty.data, json!({ "projects": [], "damaged": [] }));

    session.save("Knight").await;
    session
        .change(
            "project_update",
            json!({ "done": [{ "area": "cloak" }], "finished": true }),
        )
        .await;
    session.save("Orc").await;
    let list = session.call("project_list", json!({})).await;
    in_order(
        &list.text,
        &[
            "2 projects",
            "Orc: 0 of 5 steps",
            "Knight: 3 of 5 steps done, finished",
        ],
    );
    let knight = &list.data["projects"][1];
    let expected = (&json!(true), &json!(3), &json!(5), &json!(1));
    assert_eq!(
        (
            &knight["finished"],
            &knight["done"],
            &knight["total"],
            &knight["pictures"]
        ),
        expected
    );
    assert_eq!(list.images, 0);
}

#[tokio::test]
async fn a_damaged_project_does_not_stop_the_others() {
    let session = painter().await;
    session.save("Knight").await;
    let file = session.folder().join("project.json");
    let broken = fs::read_to_string(&file)
        .unwrap()
        .replace("\"share\":", "\"part\":");
    fs::write(&file, &broken).unwrap();
    session.save("Orc").await;
    let list = session.call("project_list", json!({})).await;
    has(
        &list.text,
        &["Orc", "Cannot be read", "project.json", "area 1 (cloak)"],
    );
    assert_eq!(list.data["damaged"].as_array().unwrap().len(), 1);
    let error = session
        .fails("project_open", json!({ "project": "Knight" }))
        .await;
    has(&error, &["Orc", "area 1 (cloak)"]);
    assert_eq!(fs::read_to_string(&file).unwrap(), broken);
    let shopping = session.call("project_shopping", json!({})).await;
    assert_eq!(shopping.data["not_read"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn a_missing_copy_is_named_and_the_rest_is_shown() {
    let session = painter().await;
    session.save("Knight").await;
    for copy in fs::read_dir(session.folder().join("pictures")).unwrap() {
        fs::remove_file(copy.unwrap().path()).unwrap();
    }
    let opened = session.open("Knight").await;
    assert_eq!(opened.formats, ["image/png"]);
    has(
        &opened.text,
        &["Next: cloak shadow", "reference cannot be shown"],
    );
    assert!(opened.data["pictures"][0]["problem"].is_string());
    let next = json!({ "project": "Knight", "next": true });
    has(
        &session.call("project_open", next).await.text,
        &["picture cannot be shown"],
    );
}

#[tokio::test]
async fn a_project_is_deleted_with_its_pictures() {
    let session = painter().await;
    session.save("Knight").await;
    let old = json!({ "project": "Knight", "revision": "123" });
    has(
        &session.fails("project_delete", old).await,
        &["Nothing was changed", "project_open"],
    );
    has(
        &session
            .fails("project_delete", json!({ "project": "Knight" }))
            .await,
        &["project_open"],
    );
    fs::write(session.folder().join("my.txt"), "x").unwrap();
    let deleted = session.change("project_delete", json!({})).await;
    has(&deleted.text, &["Deleted Knight with 1 picture", "my.txt"]);
    assert_eq!(deleted.data["deleted_pictures"], 1);
    let error = session
        .fails("project_open", json!({ "project": "Knight" }))
        .await;
    has(&error, &["none is saved yet"]);
    assert!(session.dir.path().join("knight.png").exists());
}

#[tokio::test]
async fn a_failed_save_says_the_previous_state_is_intact() {
    let session = connect().await;
    fs::write(session.projects(), "not a folder").unwrap();
    let input = json!({ "name": "Knight", "picture": knight(&session), "areas": [
        { "name": "cloak", "colours": { "base": "#336699" } }
    ] });
    let error = session.fails("project_save", input).await;
    has(&error, &["projects"]);
}

// Changing the plan

#[tokio::test]
async fn one_area_changes_and_the_others_stay() {
    let session = painter().await;
    session.save("Knight").await;
    let saved = session.open("Knight").await;
    let changed = session
        .change("project_replan", json!({ "areas": [{ "name": "armour", "surface": null, "colours": { "base": "#804020" } }] }))
        .await;
    in_order(
        &changed.text,
        &[
            "Saved.",
            "Changes:",
            "- armour base",
            "before:",
            "now:",
            "Knight: 0 of",
        ],
    );
    assert_eq!(changed.data["saved"], true);
    assert_eq!(changed.formats, ["image/png", "image/jpeg"]);
    assert_ne!(changed.data["revision"], saved.data["revision"]);
    for n in [0, 2] {
        assert_eq!(
            changed.data["areas"][n]["steps"],
            saved.data["areas"][n]["steps"]
        );
    }
    let kinds = changed.data["changes"].as_array().unwrap().iter();
    assert!(kinds.clone().all(|c| c["area"] == "armour"));
    let base = kinds.clone().find(|c| c["step"] == "base").unwrap();
    assert_eq!(base["change"], "changed");
    assert_ne!(base["before"]["recommended"], base["after"]["recommended"]);
    assert_eq!(
        session.open("Knight").await.data["areas"],
        changed.data["areas"]
    );
}

#[tokio::test]
async fn an_area_moves_to_a_new_picture() {
    let session = painter().await;
    session.save("Knight").await;
    let moved = area("cloak", CLOAK, json!({ "picture": "back" }));
    let more =
        json!({ "areas": [moved], "pictures": [{ "label": "back", "file": back(&session) }] });
    let changed = session.change("project_replan", more).await;
    assert_eq!(changed.formats, ["image/png", "image/jpeg", "image/jpeg"]);
    assert_eq!(changed.data["areas"][0]["picture"], "back");
    has(
        &changed.text,
        &["picture: back", "2 reference pictures: reference, back"],
    );

    // Both ways of naming an unknown picture list the known ones.
    let unknown = json!({ "areas": [area("cloak", CLOAK, json!({ "picture": "top" }))] });
    let error = session.change_fails("project_replan", unknown).await;
    has(&error, &["reference, back", "Nothing was changed"]);
}

#[tokio::test]
async fn a_preview_saves_nothing_and_done_steps_stay() {
    let session = painter().await;
    session.save("Knight").await;
    let done = session
        .change(
            "project_update",
            json!({ "done": [{ "area": "cloak", "step": "shadow" }] }),
        )
        .await;
    let before = done.data["revision"].clone();
    let code = first_code(&session.open("Knight").await.data, 0, 1);
    session.lose(&code).await;

    let opened = session.open("Knight").await;
    in_order(
        &opened.text,
        &[
            "Changed on the shelf",
            "not owned any more",
            "use_shelf",
            "Next: ",
        ],
    );
    has(&opened.text, &["not owned)"]);
    let missing = opened.data["shelf_changes"].as_array().unwrap();
    assert!(
        missing
            .iter()
            .any(|c| c["change"] == "paint_missing" && c["paints"][0]["code"] == code)
    );
    assert!(
        missing
            .iter()
            .all(|c| c["area"] != "cloak" || c["step"] != "shadow")
    );

    let preview = session
        .change(
            "project_replan",
            json!({ "use_shelf": true, "preview": true }),
        )
        .await;
    in_order(
        &preview.text,
        &[
            "nothing is saved yet",
            "cloak shadow stays, because it is done",
        ],
    );
    assert_eq!(
        (&preview.data["saved"], &preview.data["revision"]),
        (&json!(false), &before)
    );
    assert_eq!(session.revision("Knight").await, before);

    let updated = session
        .change("project_replan", json!({ "use_shelf": true }))
        .await;
    assert_eq!(updated.data["areas"], preview.data["areas"]);
    assert_eq!(updated.data["shelf_changes"], json!([]));
    let shadow =
        |data: &Value| data["areas"][0]["steps"][0]["recommended"]["predicted_hex"].clone();
    assert_eq!(shadow(&updated.data), shadow(&opened.data));
}

#[tokio::test]
async fn areas_with_done_steps_are_removed_only_after_a_yes() {
    let session = painter().await;
    session.save("Knight").await;
    session
        .change("project_update", json!({ "done": [{ "area": "belt" }] }))
        .await;
    let error = session
        .change_fails("project_replan", json!({ "remove_areas": ["belt"] }))
        .await;
    has(&error, &["belt base", "lose_done"]);
    let removed = session
        .change(
            "project_replan",
            json!({ "remove_areas": ["belt"], "lose_done": true, "order": ["armour", "cloak"] }),
        )
        .await;
    has(&removed.text, &["belt base removed"]);
    assert_eq!(removed.data["areas"][0]["name"], "armour");
    let all = json!({ "remove_areas": ["armour", "cloak"] });
    has(
        &session.change_fails("project_replan", all).await,
        &["project_delete"],
    );
    has(
        &session.change_fails("project_replan", json!({})).await,
        &["nothing to change"],
    );
}

// Painting

#[tokio::test]
async fn marking_a_step_names_the_next_one() {
    let session = painter().await;
    session.save("Knight").await;
    let more = json!({ "done": [{ "area": "cloak", "step": "shadow" }] });
    let marked = session.change("project_update", more).await;
    has(
        &marked.text,
        &["Done: cloak shadow", "1 of 5 steps done. Next: cloak base"],
    );
    assert_eq!(marked.images, 0);
    assert_eq!(marked.data["next"]["area"], "cloak");
    assert_eq!(marked.data["next"]["step"], "base");

    let next = json!({ "project": "Knight", "next": true });
    let next = session.call("project_open", next).await;
    assert_eq!(next.formats, ["image/png", "image/jpeg"]);
    in_order(
        &next.text,
        &[
            "1 of 5",
            "Next: cloak base",
            "- Base: ",
            "Then: cloak highlight",
        ],
    );
    assert!(!next.text.contains("armour"), "{}", next.text);
    assert_eq!(next.data["areas"].as_array().unwrap().len(), 1);
    assert_eq!(next.data["areas"][0]["steps"][0]["done"], true);

    let more = json!({ "done": [{ "area": "cloak" }], "not_done": [{ "area": "Cloak", "step": "highlight" }] });
    let marked = session.change("project_update", more).await;
    assert_eq!(marked.data["progress"]["done"], 2);
    let more = json!({ "done": [{ "area": "cloak" }] });
    session.change("project_update", more).await;
    // The armour is flat, so its shadow is optional.
    let opened = session.open("Knight").await;
    assert_eq!(opened.data["next"]["optional_before"], json!(["shadow"]));
    has(
        &opened.text,
        &["Optional before it: shadow", "Shadow (done)"],
    );

    let more = json!({ "done": [{ "area": "armour", "step": "base" }, { "area": "belt" }] });
    let marked = session.change("project_update", more).await;
    has(
        &marked.text,
        &["Only optional steps are open: armour shadow, armour highlight"],
    );
    let next = json!({ "project": "Knight", "next": true });
    let next = session.call("project_open", next).await;
    assert_eq!((next.images, &next.data["next"]), (0, &Value::Null));
    let more = json!({ "done": [{ "area": "armour" }] });
    let marked = session.change("project_update", more).await;
    has(
        &marked.text,
        &[
            "and 2 optional steps",
            "All steps are done",
            "finished true",
        ],
    );
    let finished = session
        .change("project_update", json!({ "finished": true }))
        .await;
    assert!(
        !finished.text.contains("finished true"),
        "{}",
        finished.text
    );
    let again = session
        .change("project_update", json!({ "finished": false }))
        .await;
    assert_eq!(again.data["finished"], false);
}

#[tokio::test]
async fn what_was_really_used_is_recorded() {
    let session = painter().await;
    session.save("Knight").await;
    let ingredients = json!([
        { "paint": { "code": "72.021" }, "drops": 2 }, { "paint": { "code": "72.051" }, "drops": 1 }
    ]);
    let own = json!({ "area": "cloak", "step": "base", "ingredients": ingredients });
    let more = json!({
        "done": [{ "area": "cloak", "step": "base" }], "recipes": [own],
        "notes": [{ "area": "cloak", "text": "a drop of water" }, { "text": "gift" }],
    });
    let updated = session.change("project_update", more).await;
    has(
        &updated.text,
        &[
            "Recipe saved for cloak base: 2 drops Vallejo 72.021",
            "Note saved for cloak",
        ],
    );
    let opened = session.open("Knight").await;
    has(
        &opened.text,
        &[
            "Your recipe: 2 drops",
            "Your note: a drop of water",
            "Note: gift",
        ],
    );
    let base = &opened.data["areas"][0]["steps"][1];
    assert_eq!(
        (&base["done"], &base["recipe_from"]),
        (&json!(true), &json!("own"))
    );
    let cleared = session
        .change(
            "project_update",
            json!({ "notes": [{ "area": "cloak", "text": "" }] }),
        )
        .await;
    has(&cleared.text, &["Note removed from cloak"]);

    // A step can be done without owning its paint.
    session.lose(&first_code(&opened.data, 0, 0)).await;
    let more = json!({ "done": [{ "area": "cloak", "step": "shadow" }] });
    let marked = session.change("project_update", more).await;
    has(&marked.text, &["not on the shelf", "shelf_add"]);
    assert_eq!(marked.data["not_owned"][0]["step"], "shadow");
}

#[tokio::test]
async fn all_changes_of_a_call_are_saved_or_none() {
    let session = painter().await;
    session.save("Knight").await;
    session.save("Orc").await;
    let before = session.revision("Knight").await;
    let done = json!([{ "area": "cloak", "step": "base" }]);
    let table = [
        (
            json!({ "done": [{ "area": "boots" }] }),
            "cloak, armour, belt",
        ),
        (
            json!({ "done": [{ "area": "belt", "step": "shadow" }] }),
            "Its steps: base",
        ),
        (
            json!({ "notes": [{ "area": "boots", "text": "x" }] }),
            "cloak, armour, belt",
        ),
        (json!({ "rename": "orc" }), "already a project"),
        (json!({ "rename": " " }), "no name"),
        (
            json!({ "remove_pictures": ["reference"] }),
            "cloak, armour, belt",
        ),
        (
            json!({ "remove_pictures": ["top"] }),
            "Its pictures: reference",
        ),
        (
            json!({ "change_pictures": [{ "label": "reference" }] }),
            "new_label or kind",
        ),
        (
            json!({ "add_pictures": [{ "label": "", "file": "/x.png" }] }),
            "no label",
        ),
        (
            json!({ "add_pictures": [{ "label": "x", "file": "/x.png" }] }),
            "/x.png",
        ),
        (
            json!({ "add_pictures": [{ "label": "Reference", "file": back(&session) }] }),
            "another label",
        ),
    ];
    for (more, expected) in table {
        let more = with(json!({ "done": done }), more);
        let error = session.change_fails("project_update", more.clone()).await;
        assert!(error.contains(expected), "{more}: {error}");
        assert_eq!(session.revision("Knight").await, before);
    }
    has(
        &session.change_fails("project_update", json!({})).await,
        &["nothing to change"],
    );
    let old = json!({ "project": "Knight", "revision": "abc", "done": done });
    has(
        &session.fails("project_update", old).await,
        &["Nothing was changed", "project_open"],
    );

    let renamed = session
        .change("project_update", json!({ "rename": "Paladin" }))
        .await;
    has(&renamed.text, &["Renamed to Paladin"]);
    assert_eq!(session.open("paladin").await.data["name"], "Paladin");
}

#[tokio::test]
async fn pictures_are_added_shown_changed_and_removed() {
    let session = painter().await;
    session.save("Knight").await;
    let saved = session.open("Knight").await;
    let large = session.dir.path().join("large.jpg");
    image::RgbImage::from_pixel(2000, 1000, image::Rgb([90; 3]))
        .save(&large)
        .unwrap();
    let more = json!({ "add_pictures": [
        { "label": "day 1", "file": large, "kind": "progress" },
        { "label": "again", "file": knight(&session) },
    ] });
    let added = session.change("project_update", more).await;
    has(
        &added.text,
        &[
            "Picture day 1 (progress photo) added",
            "again is the same file as reference",
        ],
    );
    let opened = session.open("Knight").await;
    assert_eq!(opened.data["areas"], saved.data["areas"]);
    assert_eq!(opened.images, 2);
    has(&opened.text, &["- 1 progress photo: day 1"]);

    let look = |label: &str| json!({ "project": "Knight", "picture": label });
    let shown = session.call("project_picture", look("Day 1")).await;
    assert_eq!(shown.formats, ["image/jpeg"]);
    let image = image::load_from_memory(&shown.files[0]).unwrap();
    assert_eq!((image.width(), image.height()), (1600, 800));
    assert_eq!(
        (&shown.data["label"], &shown.data["kind"]),
        (&json!("day 1"), &json!("progress"))
    );
    has(
        &session.fails("project_picture", look("top")).await,
        &["reference, day 1"],
    );

    let more = json!({ "change_pictures": [
        { "label": "reference", "new_label": "front" }, { "label": "day 1", "kind": "own_model" }
    ] });
    let changed = session.change("project_update", more).await;
    has(
        &changed.text,
        &[
            "reference changed to front (reference picture)",
            "photo of the user's model",
        ],
    );
    assert_eq!(
        session.open("Knight").await.data["areas"][0]["picture"],
        "front"
    );
    session
        .change("project_update", json!({ "remove_pictures": ["day 1"] }))
        .await;
    assert_eq!(
        fs::read_dir(session.folder().join("pictures"))
            .unwrap()
            .count(),
        1
    );
}

// Shopping

#[tokio::test]
async fn one_shopping_list_for_all_projects() {
    let session = painter().await;
    let none = session.call("project_shopping", json!({})).await;
    has(&none.text, &["No unfinished projects"]);
    assert_eq!(
        none.data,
        json!({ "needed": [], "optional": [], "not_read": [] })
    );

    let simple = |name: &str, paint: &str, steps: Value| {
        json!({ "name": name, "picture": knight(&session), "areas": [
            { "name": "blade", "paint": { "code": paint }, "steps": steps }
        ] })
    };
    session
        .call("project_save", simple("Orc", "72.021", json!(["base"])))
        .await;
    let owned = session
        .call("project_shopping", json!({ "projects": ["orc"] }))
        .await;
    has(&owned.text, &["Nothing needs to be bought for 1 project"]);
    session
        .call("project_save", simple("Knight", "72.054", Value::Null))
        .await;
    session
        .call("project_save", simple("Elf", "72.054", Value::Null))
        .await;
    let list = session.call("project_shopping", json!({})).await;
    let needed = list.data["needed"].as_array().unwrap();
    assert_eq!(needed.len(), 1);
    assert_eq!(needed[0]["paint"]["code"], "72.054");
    let reasons = needed[0]["for"].as_array().unwrap();
    assert_eq!(reasons.len(), 2);
    assert_eq!(
        (&reasons[0]["area"], &reasons[0]["step"]),
        (&json!("blade"), &json!("base"))
    );
    has(
        &list.text,
        &["for 3 projects", "Knight (blade base)", "Elf (blade base)"],
    );
    let unknown = json!({ "projects": ["ghost"] });
    has(
        &session.fails("project_shopping", unknown).await,
        &["Orc", "Knight", "Elf"],
    );
}

#[tokio::test]
async fn the_input_of_changes_is_described() {
    let session = connect().await;
    let tools = session.client.list_all_tools().await.unwrap();
    let schema = |name: &str| {
        let tool = tools.iter().find(|t| t.name == name).unwrap();
        Value::Object(tool.input_schema.as_ref().clone())
    };
    for name in ["project_replan", "project_update", "project_delete"] {
        let required = schema(name)["required"].clone();
        assert_eq!(required, json!(["project", "revision"]), "{name}");
    }
    let replan = schema("project_replan");
    let change = &replan["$defs"]["AreaChange"];
    assert_eq!(change["required"], json!(["name"]));
    let nullable = change["properties"]["outlines"]["type"].clone();
    assert_eq!(nullable, json!(["array", "null"]));
}

#[tokio::test]
async fn rough_colours_are_marked_in_plans_and_projects() {
    let session = painter().await;
    session.save("Knight").await;
    let before = session.open("Knight").await;
    let code = first_code(&before.data, 0, 0);
    let is_rough = |data: &Value| -> Vec<bool> {
        recipes(data)
            .iter()
            .filter_map(|r| r["recommended"]["ingredients"].as_array().cloned())
            .flatten()
            .filter(|i| i["paint"]["code"] == json!(code))
            .map(|i| i["paint"]["rough"].as_bool().unwrap())
            .collect()
    };
    let ingredients = is_rough(&before.data);
    assert!(!ingredients.is_empty() && ingredients.iter().all(|r| !r));
    assert!(!before.text.contains("rough colour"));

    let area = json!([0.1, 0.1, 0.4, 0.8]);
    let photo = json!({
        "photo": session.dir.path().join("knight.png"),
        "references": [{ "colour": "#808080", "estimated": true, "area": [0.6, 0.1, 0.9, 0.8] }],
        "tiles": [{ "paint": { "vendor": "Vallejo", "code": code }, "area": area }],
    });
    session.call("swatch_save", photo).await;
    let after = session.open("Knight").await;
    let ingredients = is_rough(&after.data);
    assert!(!ingredients.is_empty() && ingredients.iter().all(|r| *r));
    assert!(after.text.contains("(rough colour)"), "{}", after.text);

    let request = json!({ "picture": knight(&session), "areas": areas() });
    let plan = session.call("reference_plan", request).await;
    let codes = is_rough(&plan.data);
    assert!(codes.iter().all(|r| *r));
    assert_eq!(plan.text.contains("(rough colour)"), !codes.is_empty());
}
