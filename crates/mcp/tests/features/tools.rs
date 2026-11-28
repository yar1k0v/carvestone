//! The read tools over the real protocol: the handshake, answers from the store, and a bad call that
//! leaves the server answering.

use serde_json::json;

use crate::support::{Client, Store};

const GUIDE: &str = "---\ntype: doc\ntitle: Guide\n---\n\nIntro text.\n\n## Install\n\nRun the installer with sudo.\n\n## Usage\n\nCall the tool daily.\n";

#[tokio::test]
async fn initialize_names_the_server_and_lists_the_read_tools() {
    let store = Store::new();
    let mut client = Client::start(store.repo());

    let info = client.initialize().await;
    assert_eq!(info["serverInfo"]["name"], "stone");

    let listed = client.request("tools/list", json!({})).await;
    let tools = listed["tools"].as_array().unwrap();
    assert!(tools.iter().any(|t| t["name"] == "search"), "{listed}");
}

#[tokio::test]
async fn search_and_get_answer_from_the_store() {
    let store = Store::new();
    store.write("stone/docs/guide.md", GUIDE);
    store.write(
        "stone/tasks/CS-1.md",
        "---\ntype: task\ntitle: First\nstatus: done\n---\n",
    );
    let mut client = Client::connect(store.repo()).await;

    let found = client.call("search", json!({"query": "installer"})).await;
    assert!(!found.failed, "{}", found.text);
    assert_eq!(found.json()["hits"][0]["id"], "docs/guide");

    let item = client.call("get", json!({"id": "CS-1"})).await;
    assert!(!item.failed, "{}", item.text);
    assert_eq!(item.json()["fields"]["title"], "First");
}

#[tokio::test]
async fn an_unknown_tool_gets_an_error_reply_and_the_server_keeps_answering() {
    let store = Store::new();
    store.write("stone/docs/guide.md", GUIDE);
    let mut client = Client::connect(store.repo()).await;

    let reply = client.call("write", json!({})).await;
    assert!(reply.failed);

    let next = client.call("search", json!({"query": "installer"})).await;
    assert!(!next.failed, "{}", next.text);
    assert_eq!(next.json()["hits"][0]["id"], "docs/guide");
}
