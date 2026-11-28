//! The web contract over the real router: read routes, an owner write and the origin guard.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use carvestone_engine::Repo;
use http_body_util::BodyExt;
use serde_json::Value;
use tower::ServiceExt;

static NEXT: AtomicU32 = AtomicU32::new(0);

const GUIDE: &str = "---\ntype: doc\ntitle: Guide\n---\n\nIntro text.\n\n## Install\n\nRun the installer with sudo.\n\n## Usage\n\nCall the tool daily.\n";
const CARGO: &str = "[package]\nname = \"demo\"\nversion = \"0.1.0\"\n";

/// A temp store with prefix `CS`, removed on drop.
struct Store(PathBuf);

impl Store {
    fn new() -> Store {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("stone-server-features-{}-{n}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let store = Store(dir);
        store.write("stone/config.yml", "project: t\ntask_prefix: CS\n");
        store
    }

    fn write(&self, rel: &str, text: &str) {
        let path = self.0.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn read(&self, rel: &str) -> String {
        fs::read_to_string(self.0.join(rel)).unwrap()
    }

    fn exists(&self, rel: &str) -> bool {
        self.0.join(rel).exists()
    }

    fn repo(&self) -> Repo {
        Repo::open(&self.0).unwrap().with_author("test".into())
    }
}

impl Drop for Store {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn task(title: &str, status: &str, depends_on: &str) -> String {
    format!("---\ntype: task\ntitle: {title}\nstatus: {status}\n{depends_on}---\n")
}

/// What a route answered.
struct Answer {
    status: StatusCode,
    etag: Option<String>,
    text: String,
}

impl Answer {
    fn json(&self) -> Value {
        serde_json::from_str(&self.text).unwrap_or_else(|err| panic!("not JSON ({err}): {}", self.text))
    }
}

/// One request to `app`; the `Host` is `localhost` unless the headers name one.
async fn send(app: &Router, method: Method, uri: &str, headers: &[(&str, &str)], body: Option<&str>) -> Answer {
    let mut req = Request::builder().method(method).uri(uri);
    if !headers.iter().any(|(name, _)| *name == "host") {
        req = req.header(header::HOST, "localhost");
    }
    for (name, value) in headers {
        req = req.header(*name, *value);
    }
    let req = req
        .body(body.map_or_else(Body::empty, |text| Body::from(text.to_string())))
        .unwrap();
    let response = app.clone().oneshot(req).await.unwrap();
    let status = response.status();
    let etag = response
        .headers()
        .get(header::ETAG)
        .map(|value| value.to_str().unwrap().to_string());
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    Answer {
        status,
        etag,
        text: String::from_utf8(bytes.to_vec()).unwrap(),
    }
}

async fn get(app: &Router, uri: &str) -> Answer {
    send(app, Method::GET, uri, &[], None).await
}

/// The `id` of every row of a list answer.
fn ids(rows: &Value) -> Vec<&str> {
    rows.as_array()
        .unwrap()
        .iter()
        .map(|r| r["id"].as_str().unwrap())
        .collect()
}

#[tokio::test]
async fn read_routes_answer_with_items_search_hits_and_code() {
    let store = Store::new();
    store.write("stone/config.yml", "project: t\ntask_prefix: CS\ncode_roots: [src/]\n");
    store.write("stone/docs/guide.md", GUIDE);
    store.write("stone/tasks/CS-1.md", &task("First", "done", ""));
    store.write("stone/tasks/CS-2.md", &task("Second", "todo", "depends_on: [CS-1]\n"));
    store.write("Cargo.toml", CARGO);
    store.write("src/lib.rs", "pub mod util;\n");
    store.write("src/util.rs", "pub fn helper() -> u32 {\n    1\n}\n");
    let app = carvestone_server::router(store.repo());

    let todo = get(&app, "/api/items?type=task&status=todo").await;
    assert_eq!(todo.status, StatusCode::OK);
    assert_eq!(ids(&todo.json()), ["tasks/CS-2"]);

    let item = get(&app, "/api/items/CS-1").await;
    assert_eq!(item.status, StatusCode::OK);
    assert_eq!(item.json()["backlinks"][0]["id"], "tasks/CS-2");

    let found = get(&app, "/api/search?q=installer").await;
    assert_eq!(found.status, StatusCode::OK);
    assert_eq!(found.json()["hits"][0]["id"], "docs/guide");

    let code = get(&app, "/api/code/find?target=helper").await;
    assert_eq!(code.status, StatusCode::OK);
    assert_eq!(code.json()["hits"][0]["path"], "src/util.rs");
}

#[tokio::test]
async fn a_patch_and_a_create_save_the_files_and_a_stale_etag_is_refused() {
    let store = Store::new();
    store.write("stone/tasks/CS-2.md", &task("Second", "todo", "depends_on: [CS-1]\n"));
    let app = carvestone_server::router(store.repo());
    let etag = get(&app, "/api/items/CS-2").await.etag.unwrap();
    let if_match = [("if-match", etag.as_str())];
    let body = r#"{"set": {"status": "in-progress"}, "force": true}"#;
    let uri = "/api/items/CS-2";

    let patched = send(&app, Method::PATCH, uri, &if_match, Some(body)).await;
    assert_eq!(patched.status, StatusCode::OK, "{}", patched.text);
    let saved = store.read("stone/tasks/CS-2.md");
    assert!(saved.contains("\nstatus: in-progress\n"), "{saved}");

    // The same etag again is stale, so the second save is refused and the file stays.
    let again = send(&app, Method::PATCH, uri, &if_match, Some(body)).await;
    assert_eq!(again.status, StatusCode::CONFLICT, "{}", again.text);
    assert_eq!(store.read("stone/tasks/CS-2.md"), saved);

    let create = r#"{"type": "task", "title": "Third"}"#;
    let created = send(&app, Method::POST, "/api/items", &[], Some(create)).await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.text);
    let path = created.json()["path"].as_str().unwrap().to_string();
    assert!(store.read(&path).contains("title: Third\n"));
}

#[tokio::test]
async fn the_guard_refuses_a_write_from_another_origin_and_a_foreign_host() {
    let store = Store::new();
    store.write("stone/tasks/CS-1.md", &task("First", "todo", ""));
    let app = carvestone_server::router(store.repo());
    let create = r#"{"type": "task", "title": "Second"}"#;

    let evil = [("origin", "http://evil.example")];
    let cross = send(&app, Method::POST, "/api/items", &evil, Some(create)).await;
    assert_eq!(cross.status, StatusCode::FORBIDDEN);
    assert!(!store.exists("stone/tasks/CS-2.md"));

    let foreign = send(&app, Method::GET, "/api/items", &[("host", "evil.example")], None).await;
    assert_eq!(foreign.status, StatusCode::FORBIDDEN);

    // The same write from the page the server itself serves goes through.
    let own_page = [("origin", "http://localhost:4747")];
    let own = send(&app, Method::POST, "/api/items", &own_page, Some(create)).await;
    assert_eq!(own.status, StatusCode::CREATED);
    assert!(store.exists("stone/tasks/CS-2.md"));
}
