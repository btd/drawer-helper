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
    assert_eq!(opened.formats, ["image/png", "image/png", "image/jpeg"]);
    // The same pictures as those of the plan, in the other order.
    assert_eq!(opened.files[..2], plan.files[1..]);
    assert_eq!(opened.files[2], plan.files[0]);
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
            "Knight: 0 of 7 steps done",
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
async fn a_project_can_start_without_areas() {
    let session = painter().await;
    let pictures = json!([
        { "label": "front", "file": knight(&session) }, { "label": "back", "file": back(&session) }
    ]);
    let input = json!({ "name": "Knight", "pictures": pictures });
    let saved = session.call("project_save", input.clone()).await;
    has(
        &saved.text,
        &[
            "Saved as Knight",
            "no areas yet",
            "project_replan",
            "2 pictures",
        ],
    );
    assert!(!saved.text.contains("bought"), "{}", saved.text);
    let empty = with(input, json!({ "name": "Orc", "areas": [] }));
    session.call("project_save", empty).await;
    let error = session
        .fails("project_save", json!({ "name": "Elf" }))
        .await;
    has(&error, &["no picture given"]);

    let list = session.call("project_list", json!({})).await;
    has(&list.text, &["Knight: no areas yet, 2 pictures"]);
    assert_eq!(list.data["projects"][0]["total"], 0);
    let opened = session.open("Knight").await;
    has(
        &opened.text,
        &["Knight: no areas yet", "project_replan", "front, back"],
    );
    for wrong in ["steps done", "Take from the shelf", "dry swatch"] {
        assert!(!opened.text.contains(wrong), "{}", opened.text);
    }
    assert_eq!(opened.formats, ["image/jpeg", "image/jpeg"]);
    let next = json!({ "project": "Knight", "next": true });
    let next = session.call("project_open", next).await;
    has(&next.text, &["no areas yet"]);
    assert_eq!(next.images, 0);
    let shopping = session.call("project_shopping", json!({})).await;
    has(
        &shopping.text,
        &["Nothing needs to be bought for 2 projects"],
    );
    let noted = json!({ "notes": [{ "text": "gift" }] });
    let noted = session.change("project_update", noted).await;
    has(&noted.text, &["no areas yet"]);
    let error = json!({ "done": [{ "area": "cloak" }] });
    let error = session.change_fails("project_update", error).await;
    has(&error, &["\"Knight\" has no areas yet"]);

    let first = area("cloak", CLOAK, json!({ "picture": "front" }));
    let more = json!({ "areas": [first] });
    let added = session.change("project_replan", more).await;
    has(&added.text, &["cloak base added", "Knight: 0 of 3 steps"]);
    assert_eq!(added.formats, ["image/png", "image/png", "image/jpeg"]);

    let plan = json!({ "picture": knight(&session) });
    has(
        &session.fails("reference_plan", plan).await,
        &["no areas given"],
    );
}

#[tokio::test]
async fn all_areas_can_be_removed() {
    let session = painter().await;
    session.save("Knight").await;
    let all = json!({ "remove_areas": ["cloak", "armour", "belt"] });
    let preview = with(all.clone(), json!({ "preview": true }));
    let preview = session.change("project_replan", preview).await;
    assert_eq!(preview.formats, ["image/jpeg"]);
    let removed = session.change("project_replan", all).await;
    has(
        &removed.text,
        &["cloak base removed", "Knight: no areas yet"],
    );
    assert_eq!(removed.data["areas"], json!([]));
    assert_eq!(removed.formats, ["image/jpeg"]);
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
    has(&error, &["1 of 7 steps", "another name", "replace"]);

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
            "Orc: 0 of 7 steps",
            "Knight: 3 of 7 steps done, finished",
        ],
    );
    let knight = &list.data["projects"][1];
    let expected = (&json!(true), &json!(3), &json!(7), &json!(1));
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
    assert_eq!(opened.formats, ["image/png", "image/png"]);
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
    assert_eq!(changed.formats, ["image/png", "image/png", "image/jpeg"]);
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
async fn highlights_are_changed_marked_and_taken_back() {
    let session = painter().await;
    session.save("Knight").await;
    let before = session.open("Knight").await.data["areas"].clone();
    let steps = json!(["shadow", "base", "highlight", "dry_brush", "edges"]);
    let more = json!({ "areas": [{ "name": "armour", "steps": steps }] });
    let changed = session.change("project_replan", more).await;
    has(&changed.text, &["- armour dry_brush", "- armour edges"]);
    let armour = |data: &Value| -> Vec<Value> {
        let steps = data["areas"][1]["steps"].as_array().unwrap();
        steps.iter().map(|s| s["step"].clone()).collect()
    };
    assert_eq!(json!(armour(&changed.data)), steps);
    let opened = session.open("Knight").await;
    has(
        &opened.text,
        &["Highlight · dry brush", "Highlight · edges"],
    );

    let done = json!({ "done": [{ "area": "armour", "step": "dry_brush" }] });
    session.change("project_update", done).await;
    let done = session.open("Knight").await;
    assert_eq!(done.data["areas"][1]["steps"][3]["done"], true);
    session.change("project_undo", json!({})).await;

    // Without chosen steps they are suggested again.
    let none = json!({ "areas": [{ "name": "armour", "steps": null }] });
    session.change("project_replan", none).await;
    assert_eq!(session.open("Knight").await.data["areas"], before);
}

#[tokio::test]
async fn an_area_moves_to_a_new_picture() {
    let session = painter().await;
    session.save("Knight").await;
    let moved = area("cloak", CLOAK, json!({ "picture": "back" }));
    let more =
        json!({ "areas": [moved], "pictures": [{ "label": "back", "file": back(&session) }] });
    let changed = session.change("project_replan", more).await;
    assert_eq!(
        changed.formats,
        ["image/png", "image/png", "image/jpeg", "image/jpeg"]
    );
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
    // Before highlights could be chosen, those of a flat area were optional.
    let folder = fs::read_dir(session.dir.path().join("projects")).unwrap();
    let file = folder.map(|e| e.unwrap().path().join("project.json"));
    let file = file.into_iter().find(|f| f.is_file()).unwrap();
    let mut saved: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    for n in [0, 2] {
        saved["areas"][1]["steps"][n]["optional"] = json!(true);
    }
    fs::write(&file, saved.to_string()).unwrap();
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
    assert_eq!(next.formats, ["image/png", "image/png", "image/jpeg"]);
    in_order(
        &next.text,
        &[
            "1 of 5",
            "Next: cloak base",
            "- Base: ",
            "Then: cloak dry_brush",
        ],
    );
    assert!(!next.text.contains("armour"), "{}", next.text);
    assert_eq!(next.data["areas"].as_array().unwrap().len(), 1);
    assert_eq!(next.data["areas"][0]["steps"][0]["done"], true);

    let more = json!({ "done": [{ "area": "cloak" }], "not_done": [{ "area": "Cloak", "step": "dry_brush" }] });
    let marked = session.change("project_update", more).await;
    assert_eq!(marked.data["progress"]["done"], 2);
    let more = json!({ "done": [{ "area": "cloak" }] });
    session.change("project_update", more).await;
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
        &["Only optional steps are open: armour shadow, armour edges"],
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
    assert_eq!(opened.images, 3);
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
    assert!(shown.data.get("painted").is_none());
    let paint = |label: &str| json!({ "project": "Knight", "picture": label, "painted": true });
    let painted = session.call("project_picture", paint("reference")).await;
    let names = opened.data["areas"].as_array().unwrap().iter();
    let names: Vec<_> = names.map(|a| a["name"].clone()).collect();
    assert_eq!(painted.data["painted"], json!(names));
    assert_eq!(painted.data["colour_not_known"], json!([]));
    has(&painted.text, &["in their planned colours"]);
    let plain = session.call("project_picture", look("reference")).await;
    assert_ne!(painted.files[0], plain.files[0]);
    let empty = session.call("project_picture", paint("Day 1")).await;
    has(&empty.text, &["nothing to paint"]);
    let one = |area: &str| json!({ "project": "Knight", "highlights": area });
    let choices = session.call("project_picture", one("Cloak")).await;
    assert_eq!(choices.formats, ["image/jpeg"]);
    assert_eq!(choices.data["area"], "cloak");
    assert_eq!(choices.data["in_use"], json!(["shadow", "dry_brush"]));
    assert_eq!(choices.data["suggested"], json!(["dry_brush"]));
    assert_eq!(choices.data["reason"], "textured");
    has(
        &choices.text,
        &[
            "Knight: cloak with a shadow, with layers",
            "in use: ",
            "Suggested: dry brush, because it is textured",
        ],
    );
    has(
        &session.fails("project_picture", one("boots")).await,
        &["no area \"boots\"", "cloak"],
    );
    let both = json!({ "project": "Knight", "highlights": "cloak", "painted": true });
    has(
        &session.fails("project_picture", both).await,
        &["without picture, painted, clean and effects"],
    );
    let all = session
        .call("project_picture", json!({ "project": "Knight" }))
        .await;
    assert_eq!((all.images, &all.data["areas"]), (1, &json!(names)));
    assert_eq!(
        all.data["pictures"],
        json!([{ "label": "reference", "painted": names, "effects": [] }])
    );
    has(&all.text, &["areas together, painted in: reference"]);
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
    let copies = || {
        fs::read_dir(session.folder().join("pictures"))
            .unwrap()
            .count()
    };
    assert_eq!(copies(), 2, "for taking the change back");
    session
        .change("project_update", json!({ "finished": true }))
        .await;
    assert_eq!(copies(), 1);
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

#[tokio::test]
async fn a_measured_recipe_is_marked_and_shows_its_real_colour() {
    let session = painter().await;
    session.save("Knight").await;
    let before = session.open("Knight").await;
    assert!(!before.text.contains("(measured mix)"));
    let all = recipes(&before.data);
    let mixed = all.iter().position(|r| {
        let parts = r["recommended"]["ingredients"].as_array();
        parts.is_some_and(|p| p.len() > 1)
    });
    let mixed = mixed.unwrap();
    let parts = all[mixed]["recommended"]["ingredients"].as_array().unwrap();
    let part = |i: &Value| {
        let paint = json!({ "vendor": i["paint"]["vendor"], "code": i["paint"]["code"] });
        json!({ "paint": paint, "drops": i["drops"] })
    };
    let mix: Vec<_> = parts.iter().map(part).collect();
    let photo = json!({
        "photo": session.dir.path().join("knight.png"),
        "references": [{ "colour": "#808080", "area": [0.6, 0.1, 0.9, 0.8] }],
        "tiles": [{ "mix": mix, "area": [0.1, 0.1, 0.4, 0.8] }],
    });
    let saved = session.call("swatch_save", photo).await;
    let real = &saved.data["mixes"][0]["colour"];

    let after = session.open("Knight").await;
    let recipe = &recipes(&after.data)[mixed]["recommended"];
    assert_eq!(recipe["measured"], true);
    assert_eq!(&recipe["predicted_hex"], real);
    has(
        &after.text,
        &["(measured mix)", "with what is known about the paints now"],
    );
}

// Names of areas

#[tokio::test]
async fn renamed_areas_keep_recipes_notes_and_progress() {
    let session = painter().await;
    session.save("Knight").await;
    let more = json!({
        "done": [{ "area": "cloak", "step": "shadow" }],
        "notes": [{ "area": "cloak", "text": "thin" }],
        "recipes": [{ "area": "cloak", "step": "base", "ingredients": [{ "paint": { "code": "72.021" }, "drops": 1 }] }],
    });
    session.change("project_update", more).await;
    let before = session.open("Knight").await;

    let more = json!({ "rename_areas": [{ "name": "Cloak", "new_name": " cape " }] });
    let renamed = session.change("project_replan", more).await;
    has(
        &renamed.text,
        &["cloak is called cape now", "No recipe changes"],
    );
    assert_eq!(
        renamed.data["renamed"],
        json!([{ "name": "cloak", "new_name": "cape" }])
    );
    let after = session.open("Knight").await;
    let mut expected = before.data["areas"][0].clone();
    expected["name"] = json!("cape");
    assert_eq!(after.data["areas"][0], expected);

    // Two areas can swap their names, and order uses the new ones.
    let more = json!({
        "rename_areas": [
            { "name": "cape", "new_name": "armour" }, { "name": "armour", "new_name": "cape" }
        ],
        "order": ["belt", "armour", "cape"],
    });
    let swapped = session.change("project_replan", more).await;
    let areas = &swapped.data["areas"];
    assert_eq!(areas[1]["steps"], before.data["areas"][0]["steps"]);
    assert_eq!(areas[2]["steps"], before.data["areas"][1]["steps"]);

    // A new recipe under a new name.
    let more = json!({
        "rename_areas": [{ "name": "belt", "new_name": "strap" }],
        "areas": [{ "name": "belt", "colours": { "base": "#804020" } }],
    });
    let changed = session.change("project_replan", more).await;
    has(
        &changed.text,
        &["belt is called strap now", "- strap base\n  before:"],
    );
}

#[tokio::test]
async fn explains_names_it_cannot_give() {
    let session = painter().await;
    session.save("Knight").await;
    let revision = session.revision("Knight").await;
    let one = |name: &str, new: &str| json!({ "name": name, "new_name": new });
    let table = [
        (json!([one("boots", "x")]), json!([]), "cloak, armour, belt"),
        (json!([one("belt", " ")]), json!([]), "empty"),
        (json!([one("belt", "Cloak")]), json!([]), "Cloak"),
        (
            json!([one("belt", "x"), one("cloak", "X")]),
            json!([]),
            "twice",
        ),
        (
            json!([one("belt", "x"), one("Belt", "y")]),
            json!([]),
            "twice",
        ),
        (json!([one("belt", "x")]), json!(["belt"]), "remove_areas"),
    ];
    for (names, remove, expected) in table {
        let more = json!({ "rename_areas": names, "remove_areas": remove });
        let error = session.change_fails("project_replan", more).await;
        assert!(error.contains(expected), "{names}: {error}");
        assert_eq!(session.revision("Knight").await, revision);
    }
}

// Taking back

#[tokio::test]
async fn the_last_change_is_taken_back_and_brought_back() {
    let session = painter().await;
    let saved = session.save("Knight").await;
    assert!(!saved.text.contains("project_undo"), "{}", saved.text);
    let before = session.open("Knight").await;
    let error = session.change_fails("project_undo", json!({})).await;
    has(&error, &["Only its last change", "made with this program"]);

    let more = json!({ "done": [{ "area": "cloak" }], "rename": "Paladin" });
    let updated = session.change("project_update", more).await;
    has(&updated.text, &["To take this back, use project_undo"]);
    let undo = |name: &str, revision: &Value| json!({ "project": name, "revision": revision });
    let undone = session
        .call("project_undo", undo("Paladin", &updated.data["revision"]))
        .await;
    has(
        &undone.text,
        &[
            "Taken back.",
            "Renamed to Knight",
            "Not done: cloak shadow, cloak base, cloak dry_brush",
            "0 of 7 steps done",
        ],
    );
    assert_eq!(undone.images, 0);
    assert_eq!(undone.data["revision"], before.data["revision"]);
    assert_eq!(session.open("Knight").await.data, before.data);

    let old = undo("Knight", &updated.data["revision"]);
    let error = session.fails("project_undo", old).await;
    has(&error, &["Nothing was changed", "project_open"]);
    let again = session
        .call("project_undo", undo("Knight", &undone.data["revision"]))
        .await;
    assert_eq!(again.data["revision"], updated.data["revision"]);
    assert_eq!(again.data["progress"]["done"], 3);

    // A new plan and a replaced project say it too, but a preview does not.
    let more = json!({ "project": "Paladin", "revision": again.data["revision"], "remove_areas": ["belt"] });
    let preview = with(more.clone(), json!({ "preview": true }));
    let preview = session.call("project_replan", preview).await;
    assert!(!preview.text.contains("project_undo"));
    let changed = session.call("project_replan", more).await;
    has(&changed.text, &["project_undo"]);
    let replace = json!({ "replace": changed.data["revision"], "lose_done": true });
    let replaced = with(request(&session, "Paladin"), replace);
    let replaced = session.call("project_save", replaced).await;
    has(&replaced.text, &["project_undo"]);
    let undone = session
        .call("project_undo", undo("Paladin", &replaced.data["revision"]))
        .await;
    has(&undone.text, &["Area belt removed"]);
    assert_eq!(undone.data["revision"], changed.data["revision"]);
}

#[tokio::test]
async fn a_former_name_in_use_is_named() {
    let session = painter().await;
    session.save("Knight").await;
    let renamed = session
        .change("project_update", json!({ "rename": "Paladin" }))
        .await;
    session.save("Knight").await;
    let input = json!({ "project": "Paladin", "revision": renamed.data["revision"] });
    let error = session.fails("project_undo", input).await;
    has(&error, &["\"Knight\"", "Nothing was changed"]);
}

// Trying a mix

#[tokio::test]
async fn a_mix_is_compared_with_a_step_and_nothing_is_saved() {
    let session = painter().await;
    let saved = session.save("Knight").await;
    let ingredients = json!([
        { "paint": { "code": "72.021" }, "drops": 2 }, { "paint": { "code": "72.001" }, "drops": 2 }
    ]);
    let step = json!({ "project": "knight", "area": "cloak", "step": "base" });
    let input = json!({ "ingredients": ingredients, "wanted": step });
    let tried = session.call("mix_try", input.clone()).await;
    assert_eq!(tried.formats, ["image/png"]);
    has(
        &tried.text,
        &[
            "Wanted: cloak base",
            "2 drops Vallejo 72.021",
            "than wanted",
            "with fewer drops: 1 drop",
            "With one more drop of:\n- Vallejo 72.021",
        ],
    );
    assert_eq!(tried.data["one_more_drop"].as_array().unwrap().len(), 2);
    assert!(tried.data["delta_e"].is_number());
    assert_eq!(session.revision("Knight").await, saved.data["revision"]);

    // Saved as the recipe of the step, it has the same colour.
    let more = json!({ "recipes": [
        { "area": "cloak", "step": "base", "ingredients": ingredients }
    ] });
    session.change("project_update", more).await;
    let opened = session.open("Knight").await;
    let recipe = &opened.data["areas"][0]["steps"][1]["recommended"];
    assert_eq!(recipe["predicted_hex"], tried.data["predicted_hex"]);
    assert_eq!(recipe["delta_e"], tried.data["delta_e"]);
    let again = session.call("mix_try", input).await;
    assert_eq!(again.data, tried.data);
}

#[tokio::test]
async fn a_mix_is_compared_with_a_colour_or_a_paint() {
    let session = painter().await;
    let mix = json!([{ "paint": { "code": "72.021" }, "drops": 6 }]);
    let with_wanted = |wanted: Value| json!({ "ingredients": mix, "wanted": wanted });
    let alone = session.call("mix_try", json!({ "ingredients": mix })).await;
    assert!(!alone.text.contains("delta E"), "{}", alone.text);
    assert_eq!(alone.data["one_more_drop"], json!([]));
    assert!(alone.data.get("delta_e").is_none());
    has(&alone.text, &["at most 6 drops"]);

    let colour = json!({ "colour": alone.data["predicted_hex"] });
    let same = session.call("mix_try", with_wanted(colour)).await;
    assert_eq!(same.data["verdict"], "close");
    assert_eq!(same.data["difference"], Value::Null);
    let paint = json!({ "paint": { "code": "72.024" } });
    let other = session.call("mix_try", with_wanted(paint)).await;
    has(&other.text, &["Wanted: Vallejo 72.024"]);

    session.save("Knight").await;
    let table = [
        (json!({}), "exactly one"),
        (
            json!({ "colour": "#112233", "paint": { "code": "72.021" } }),
            "exactly one",
        ),
        (
            json!({ "project": "Knight", "area": "cloak" }),
            "exactly one",
        ),
        (json!({ "colour": "blueish" }), "#133C7D"),
        (
            json!({ "paint": { "code": "72.052" } }),
            "cannot look like it",
        ),
        (
            json!({ "project": "Orc", "area": "cloak", "step": "base" }),
            "Knight",
        ),
        (
            json!({ "project": "Knight", "area": "boots", "step": "base" }),
            "cloak, armour, belt",
        ),
        (
            json!({ "project": "Knight", "area": "belt", "step": "shadow" }),
            "Its steps: base",
        ),
    ];
    for (wanted, expected) in table {
        let error = session.fails("mix_try", with_wanted(wanted.clone())).await;
        assert!(error.contains(expected), "{wanted}: {error}");
    }
    let too_many = json!({ "ingredients": [{ "paint": { "code": "72.021" }, "drops": 7 }] });
    has(
        &session.fails("mix_try", too_many).await,
        &["7 drops, and at most 6"],
    );
}

// Keeping recipes

#[tokio::test]
async fn declined_changes_are_remembered_for_both() {
    let session = painter().await;
    session.save("Knight").await;
    let opened = session.open("Knight").await;
    let code = first_code(&opened.data, 0, 1);
    session.lose(&code).await;

    let kept = session
        .change("project_replan", json!({ "use_shelf": true, "keep": true }))
        .await;
    in_order(
        &kept.text,
        &["Saved.", "The recipes stay as they are", "project_undo"],
    );
    assert_eq!(recipes(&kept.data).len(), recipes(&opened.data).len());
    let codes = |data: &Value| first_code(data, 0, 1);
    assert_eq!(codes(&kept.data), code);
    // It is still a fact that the paint is missing.
    assert_ne!(kept.data["shelf_changes"], json!([]));

    let preview = json!({ "use_shelf": true, "preview": true });
    let preview = session.change("project_replan", preview).await;
    in_order(
        &preview.text,
        &["No recipe changes.", "Also would change", "- cloak base"],
    );
    let changes = preview.data["changes"].as_array().unwrap();
    assert!(!changes.is_empty() && changes.iter().all(|c| c["declined"] == true));

    let undone = session.change("project_undo", json!({})).await;
    has(&undone.text, &["cloak base no longer marked as kept"]);
    let error = session
        .change_fails("project_replan", json!({ "keep": true, "order": ["belt"] }))
        .await;
    has(&error, &["belongs to use_shelf"]);
}

#[tokio::test]
async fn a_colour_comes_from_a_point_in_a_picture() {
    let session = painter().await;
    session.save("Knight").await;
    let given = |colour: Value| json!([{ "name": "cloak", "colours": { "base": colour } }]);
    let more = json!({
        "pictures": [{ "label": "found", "file": back(&session) }],
        "areas": given(json!({ "picture": "found", "at": [0.42, 0.31] })),
    });
    let changed = session.change("project_replan", more).await;
    let [point] = changed.data["points"].as_array().unwrap().as_slice() else {
        panic!("one point");
    };
    assert_eq!(point["name"], "cloak base");
    assert_eq!(point["picture"], "found");
    assert_eq!(point["at"], json!([0.42, 0.31]));
    let hex = point["hex"].as_str().unwrap();
    has(
        &changed.text,
        &["cloak base: ", hex, "[0.42, 0.31] of found"],
    );
    assert_eq!(
        changed.formats,
        ["image/png", "image/png", "image/jpeg", "image/jpeg"],
        "plan, what is not close, outlines, marked place"
    );
    let marked = image::load_from_memory(&changed.files[3]).unwrap();
    assert_eq!((marked.width(), marked.height()), (1200, 400));
    let base = &changed.data["areas"][0]["steps"][1];
    assert_eq!(base["step"], "base");
    assert_eq!(base["source"], "given");

    let file = fs::read_to_string(session.folder().join("project.json")).unwrap();
    assert!(!file.contains("\"at\""), "only the colour is saved");
    let opened = session.open("Knight").await;
    assert_eq!(opened.data["points"], Value::Null);
    assert_eq!(opened.data["areas"], changed.data["areas"]);

    for (colour, expected) in [
        (
            json!({ "picture": "top", "at": [0.5, 0.5] }),
            "reference, found",
        ),
        (json!({ "at": [0.5, 0.5] }), "reference, found"),
        (json!({ "picture": "found" }), "no point"),
        (json!({ "picture": "found", "at": [0.5, 2] }), "from 0 to 1"),
    ] {
        let more = json!({ "areas": given(colour) });
        let error = session.change_fails("project_replan", more).await;
        has(&error, &["cloak base: ", expected]);
    }
}

#[tokio::test]
async fn a_plan_with_points_is_saved_as_it_was_planned() {
    let session = painter().await;
    let mut areas = areas();
    areas[0]["colours"] = json!({ "base": { "at": [0.1, 0.5] }, "shadow": { "at": [0.2, 0.5] } });
    let request = json!({ "picture": knight(&session), "areas": areas });
    let planned = session.call("reference_plan", request.clone()).await;
    assert_eq!(
        planned.formats,
        ["image/jpeg", "image/png", "image/png", "image/jpeg"]
    );
    assert_eq!(planned.data["points"].as_array().unwrap().len(), 2);

    let named = with(request, json!({ "name": "Knight" }));
    let saved = session.call("project_save", named).await;
    assert_eq!(saved.data["points"], planned.data["points"]);
    assert_eq!(saved.formats, ["image/jpeg"]);
    let opened = session.open("Knight").await;
    assert_eq!(recipes(&opened.data), recipes(&planned.data));
}

#[tokio::test]
async fn a_wash_and_a_metallic_of_warpaints_are_used_as_they_are() {
    let session = connect().await;
    let pots =
        json!({ "paints": [{ "code": "WP3200P" }, { "code": "WP3181" }, { "code": "WP3001" }] });
    session.call("shelf_add", pots).await;
    let whole = |name: &str, place, code: &str| {
        area(
            name,
            place,
            json!({ "paint": { "code": code }, "steps": ["base"] }),
        )
    };
    let knight = json!({ "name": "Knight", "picture": knight(&session), "areas": [
        whole("cloak", CLOAK, "WP3200"), whole("armour", ARMOUR, "WP3181"),
    ] });
    session.call("project_save", knight).await;
    has(
        &session.open("Knight").await.text,
        &[
            "WP3200 Strong Tone, use it as it is",
            "WP3181 Rough Iron, use it as it is",
        ],
    );

    session.lose("WP3181").await;
    let opened = session.open("Knight").await;
    let missing = opened.data["shelf_changes"].as_array().unwrap();
    assert_eq!(missing.len(), 1, "{}", opened.text);
    assert_eq!(missing[0]["area"], "armour");
    let list = session.call("project_shopping", json!({})).await;
    assert_eq!(list.data["needed"][0]["paint"]["code"], "WP3181");
}

#[tokio::test]
async fn a_paint_that_cannot_be_got_is_replaced_and_comes_back() {
    let session = painter().await;
    session.save("Knight").await;
    session.save("Paladin").await;
    let code = first_code(&session.open("Knight").await.data, 1, 1);
    session.lose(&code).await;
    let mark = json!({ "paint": { "code": code }, "unavailable": true });
    session.call("shelf_update", mark).await;
    let list = session.call("project_shopping", json!({})).await;
    let wants = list.data["needed"].as_array().unwrap().iter();
    let mut wants = wants.chain(list.data["optional"].as_array().unwrap());
    if let Some(want) = wants.find(|w| w["paint"]["code"] == code) {
        assert_eq!(want["paint"]["unavailable"], true);
        has(&list.text, &["which the user cannot get"]);
    }

    let input = json!({ "paint": { "code": code } });
    let found = session.call("paint_replacements", input.clone()).await;
    let steps = found.data["steps"].as_array().unwrap();
    assert!(steps.iter().any(|s| s["project"] == "Paladin"));
    assert_eq!(found.data["revisions"].as_array().unwrap().len(), 2);
    assert_eq!(found.images, 1);
    let ways: Vec<_> = found.data["ways"].as_array().unwrap().clone();
    let ways: Vec<_> = ways.iter().map(|w| w["way"].as_str().unwrap()).collect();
    assert!(!ways.is_empty(), "{}", found.text);
    has(&found.text, &["Knight", "Paladin", "revision", &code]);

    for way in ["mix", "same_series", "other_series"] {
        let replace = json!({ "replace": { "paint": { "code": code }, "with": way } });
        let before = session.open("Knight").await;
        let one = json!({ "paint": { "code": code }, "projects": ["Knight"] });
        let here = session.call("paint_replacements", one).await;
        let here = here.data["ways"].as_array().unwrap().clone();
        if !here.iter().any(|w| w["way"] == way) {
            let error = session.change_fails("project_update", replace).await;
            has(&error, &[&format!("nothing of {way} comes near"), &code]);
            continue;
        }
        let taken = session.change("project_update", replace.clone()).await;
        has(&taken.text, &["Recipe saved for", "project_undo"]);
        let after = session.call("paint_replacements", input.clone()).await;
        let left = after.data["steps"].as_array().unwrap();
        assert!(left.iter().all(|s| s["project"] == "Paladin"));
        let error = session.change_fails("project_update", replace).await;
        has(&error, &["no open step needs", &code]);

        let undone = session.change("project_undo", json!({})).await;
        has(&undone.text, &["Taken back", "Recipe saved for", &code]);
        assert_eq!(session.open("Knight").await.data, before.data);
    }
}

#[tokio::test]
async fn a_metallic_is_replaced_by_another_one() {
    let session = painter().await;
    let whole = json!({ "paint": { "code": "72.053" }, "steps": ["base"] });
    let knight = json!({ "name": "Knight", "picture": knight(&session), "areas": [area("armour", ARMOUR, whole)] });
    session.call("project_save", knight).await;
    let input = json!({ "paint": { "code": "72.053" } });
    let found = session.call("paint_replacements", input).await;
    let ways = found.data["ways"].as_array().unwrap();
    assert!(
        ways.iter()
            .all(|w| w["way"] != "mix" && w["paint"]["product_type"] == "metallic")
    );
    let way = &ways[0];
    let replace = json!({ "replace": { "paint": { "code": "72.053" }, "with": way["way"] } });
    let taken = session.change("project_update", replace).await;
    has(
        &taken.text,
        &[way["paint"]["code"].as_str().unwrap(), "as it is"],
    );
    let list = session.call("project_shopping", json!({})).await;
    assert!(!list.text.contains("72.053"), "{}", list.text);
}

/// The user takes a paint to buy for a step that nothing owned is close to.
#[tokio::test]
async fn a_paint_to_buy_is_taken_for_a_step() {
    let session = with_paints(&["72.001", "72.005", "72.026", "72.051"]).await;
    let green = json!({ "steps": ["base"], "colours": { "base": "#00FF40" } });
    let input = json!({ "name": "Knight", "picture": knight(&session),
        "areas": [area("cloak", CLOAK, green)] });
    session.call("project_save", input).await;
    let opened = session.open("Knight").await;
    let base = &opened.data["areas"][0]["steps"][0];
    assert_eq!(base["advice"], "not_reachable");
    has(
        &opened.text,
        &["Nothing owned is close. Closer, but no match: "],
    );
    let offered = &base["closer"][0]["recipe"]["ingredients"];
    let [new, own] = offered.as_array().unwrap().as_slice() else {
        panic!("{offered}")
    };
    let code = |part: &Value| json!({ "code": part["paint"]["code"] });
    let with = json!({ "drops": new["drops"], "paint": code(own), "paint_drops": own["drops"] });
    let buy = |paint: Value, with: Value| {
        let step = json!({ "area": "cloak", "step": "base", "paint": paint, "with": with });
        json!({ "buy": [step] })
    };
    let error = buy(code(own), Value::Null);
    let error = session.change_fails("project_update", error).await;
    has(&error, &["cloak base cannot wait for this paint"]);

    let taken = session.change("project_update", buy(code(new), with)).await;
    has(&taken.text, &["(to buy)", "Bile Green"]);
    let opened = session.open("Knight").await;
    let base = &opened.data["areas"][0]["steps"][0];
    assert_eq!(
        (&base["advice"], &base["suggested"]["paint"]),
        (&json!("buy"), &new["paint"])
    );
    assert_eq!(base["suggested_mix"]["ingredients"], *offered);
    has(
        &opened.text,
        &["Nothing owned is close. Waits for 2 drops Vallejo 72.122 Bile Green"],
    );
    let list = session.call("project_shopping", json!({})).await;
    has(&list.text, &["72.122 Bile Green"]);

    session.own(&["72.122"]).await;
    let opened = session.open("Knight").await;
    let base = &opened.data["areas"][0]["steps"][0];
    assert_eq!(base["advice"], "use_owned");
    assert_eq!(
        base["recommended"]["ingredients"].as_array().unwrap().len(),
        2
    );
}

#[tokio::test]
async fn the_few_paints_worth_a_swatch_are_named() {
    let session = with_paints(&SHELF).await;
    let none = session.call("swatch_list", json!({})).await;
    assert_eq!(none.data["worth_a_swatch"], json!([]));
    assert!(!none.text.contains("Worth a swatch"));
    assert_eq!(none.data["project_mixes"], json!([]));

    let plan = json!({ "name": "Knight", "picture": knight(&session), "areas": areas() });
    session.call("project_save", plan).await;
    let list = session.call("swatch_list", json!({})).await;
    let worth = list.data["worth_a_swatch"].as_array().unwrap();
    let first = &worth[0];
    assert_eq!(first["projects"], json!(["Knight"]));
    assert_eq!(first["paint"]["colour_used"], "chart");
    let name = first["paint"]["name"].as_str().unwrap();
    has(
        &list.text,
        &["Worth a swatch for the projects: Vallejo ", name],
    );
    let steps = |w: &Value| w["steps"].as_u64().unwrap();
    assert!(worth.iter().map(steps).is_sorted_by(|a, b| a >= b));

    let one = json!({ "paint": { "code": "72.021" } });
    let one = session.call("swatch_list", one).await;
    assert!(one.data.get("worth_a_swatch").is_none());

    let mixes = list.data["project_mixes"].as_array().unwrap();
    let proposed: Vec<_> = mixes.iter().filter(|m| m["proposed"] == true).collect();
    assert_eq!(proposed.len(), 1);
    assert_eq!(proposed[0]["measured"], false);
    assert_eq!(proposed[0]["projects"], json!(["Knight"]));
    has(
        &list.text,
        &["Mixes of the projects:", "worth measuring first"],
    );
    session.own(&["74.601"]).await;
    let sheet = session.call("swatch_sheet", json!({})).await;
    assert_eq!(sheet.data["mixes"], json!([proposed[0]["mix"]]));
    assert_eq!(sheet.data["paints"].as_array().unwrap().len(), worth.len());
}
