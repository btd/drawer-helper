#![allow(dead_code)]

use std::path::PathBuf;

use base64::{Engine, prelude::BASE64_STANDARD};
use paint_helper::mcp::PaintServer;
use rmcp::{
    RoleClient, ServiceExt,
    model::{CallToolRequestParams, CallToolResult},
    service::RunningService,
};
use serde_json::{Value, json};
use tempfile::TempDir;

pub struct Session {
    pub client: RunningService<RoleClient, ()>,
    pub dir: TempDir,
}

pub struct Answer {
    pub text: String,
    pub data: Value,
    pub images: usize,
    pub formats: Vec<String>,
    /// Content of the images.
    pub files: Vec<Vec<u8>>,
}

pub async fn connect() -> Session {
    let dir = tempfile::tempdir().unwrap();
    let (client_io, server_io) = tokio::io::duplex(1 << 20);
    let server = PaintServer::new(dir.path().to_owned());
    tokio::spawn(async move { server.serve(server_io).await.unwrap().waiting().await });
    let client = ().serve(client_io).await.unwrap();
    Session { client, dir }
}

/// A session with these paints already on the shelf.
pub async fn with_paints(codes: &[&str]) -> Session {
    let session = connect().await;
    session.own(codes).await;
    session
}

pub const SHELF: [&str; 11] = [
    "72.001", "72.005", "72.008", "72.021", "72.023", "72.051", "72.096", "72.098", "72.101",
    "72.118", "72.119",
];

impl Session {
    pub async fn request(&self, tool: &'static str, input: Value) -> CallToolResult {
        let input = input.as_object().unwrap().clone();
        let request = CallToolRequestParams::new(tool).with_arguments(input);
        self.client.call_tool(request).await.unwrap()
    }

    pub async fn call(&self, tool: &'static str, input: Value) -> Answer {
        let result = self.request(tool, input).await;
        let text = result.content[0].as_text().unwrap().text.clone();
        assert_ne!(result.is_error, Some(true), "{text}");
        let images = || result.content.iter().filter_map(|c| c.as_image());
        let files = images().map(|i| BASE64_STANDARD.decode(&i.data).unwrap());
        let files = files.collect();
        let formats: Vec<_> = images()
            .map(|i| {
                let start = if i.mime_type == "image/png" {
                    "iVBOR"
                } else {
                    "/9j/"
                };
                assert!(i.data.starts_with(start));
                i.mime_type.clone()
            })
            .collect();
        Answer {
            text,
            images: formats.len(),
            formats,
            files,
            data: result.structured_content.unwrap(),
        }
    }

    /// The message of a call that must fail as a tool error.
    pub async fn fails(&self, tool: &'static str, input: Value) -> String {
        let result = self.request(tool, input).await;
        let text = result.content[0].as_text().unwrap().text.clone();
        assert_eq!(result.is_error, Some(true), "{text}");
        text
    }

    pub async fn own(&self, codes: &[&str]) {
        let paints: Vec<_> = codes
            .iter()
            .map(|c| json!({ "vendor": "Vallejo", "code": c }))
            .collect();
        self.call("shelf_add", json!({ "paints": paints })).await;
    }

    pub async fn find(&self, targets: Value) -> Answer {
        self.call("recipe_find", json!({ "targets": targets }))
            .await
    }

    pub fn shelf_file(&self) -> PathBuf {
        self.dir.path().join("shelf.json")
    }
}

pub type Box4 = [f64; 4];
pub const CLOAK: Box4 = [0.0, 0.0, 0.5, 1.0];
pub const ARMOUR: Box4 = [0.5, 0.0, 1.0, 0.9];
pub const BELT: Box4 = [0.5, 0.9, 0.9, 1.0];

/// A blue cloak in three tones, grey armour in three tones and an even brown belt.
pub fn knight(session: &Session) -> String {
    let picture = image::RgbImage::from_fn(200, 200, |x, y| {
        let tone = (x % 3) as usize;
        image::Rgb(if x < 100 {
            [[45, 70, 95], [80, 110, 140], [125, 155, 185]][tone]
        } else if y < 180 {
            [[85; 3], [128; 3], [175; 3]][tone]
        } else {
            [96, 66, 44]
        })
    });
    let path = session.dir.path().join("knight.png");
    picture.save(&path).unwrap();
    path.to_str().unwrap().to_owned()
}

pub fn area(name: &str, [left, top, right, bottom]: Box4, more: Value) -> Value {
    let corners = json!([[left, top], [right, top], [right, bottom], [left, bottom]]);
    let mut area = json!({ "name": name, "outlines": [corners] });
    let more = more.as_object().unwrap().clone();
    area.as_object_mut().unwrap().extend(more);
    area
}
