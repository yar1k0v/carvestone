//! How a one-shot `stone` finds a running `stone serve` and lets it vouch for the index.
//!
//! The server keeps the index current behind its file watcher. It leaves a mark beside the
//! user's project list; a read that finds the mark asks the server to settle the index of its
//! project, and on a yes skips its own refresh (the file listing, the stats and the git calls).
//! Any failure on the way means "not vouched", and the read refreshes as it always did.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::projects;

const MARK: &str = "serve.json";
/// A server on this machine accepts at once; a mark left by a killed one must not cost more.
const CONNECT: Duration = Duration::from_millis(150);
/// Longer than the server waits for its watcher, shorter than a first fill of a large index.
const ANSWER: Duration = Duration::from_secs(5);

#[derive(Serialize, Deserialize)]
struct Mark {
    addr: String,
    pid: u32,
}

#[derive(Deserialize)]
struct Fresh {
    history: bool,
}

fn mark_file() -> Option<PathBuf> {
    Some(projects::default_file().ok()?.parent()?.join(MARK))
}

fn read_mark(file: &Path) -> Option<Mark> {
    serde_json::from_slice(&std::fs::read(file).ok()?).ok()
}

/// Leaves the mark of a server listening on `addr`. Best effort: without it reads refresh
/// themselves. A server other machines can reach leaves none; only loopback is asked.
pub fn write_mark(addr: SocketAddr) {
    if !addr.ip().is_loopback() {
        return;
    }
    let Some(file) = mark_file() else { return };
    let mark = Mark {
        addr: addr.to_string(),
        pid: std::process::id(),
    };
    if let (Some(dir), Ok(json)) = (file.parent(), serde_json::to_vec(&mark)) {
        let _ = std::fs::create_dir_all(dir);
        let _ = std::fs::write(&file, json);
    }
}

/// Removes the mark when it is still the one of the server on `addr`.
pub fn clear_mark(addr: SocketAddr) {
    let Some(file) = mark_file() else { return };
    if read_mark(&file).is_some_and(|mark| mark.addr == addr.to_string()) {
        let _ = std::fs::remove_file(&file);
    }
}

/// `text` as a query value: everything but unreserved characters and `/` and `:` escaped.
fn query_value(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.~/:".contains(&byte) {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// Asks the running server to bring the index of the project in `root` up to date. `Some` when
/// it did, with whether the history cache is whole; `None` when no server vouches for it.
pub fn vouched(root: &Path) -> Option<bool> {
    let file = mark_file()?;
    let addr: SocketAddr = read_mark(&file)?.addr.parse().ok()?;
    if !addr.ip().is_loopback() {
        return None;
    }
    let Ok(mut stream) = TcpStream::connect_timeout(&addr, CONNECT) else {
        // The server went away without clearing its mark: later reads need not ask again.
        let _ = std::fs::remove_file(&file);
        return None;
    };
    stream.set_read_timeout(Some(ANSWER)).ok()?;
    stream.set_write_timeout(Some(ANSWER)).ok()?;
    let root = query_value(&root.display().to_string().replace('\\', "/"));
    let request = format!("GET /api/served?root={root} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n");
    stream.write_all(request.as_bytes()).ok()?;
    let mut reply = String::new();
    stream.read_to_string(&mut reply).ok()?;
    let (head, body) = reply.split_once("\r\n\r\n")?;
    let status = head.lines().next()?.split_whitespace().nth(1)?;
    if status != "200" {
        return None;
    }
    // The body is one JSON object, chunked or not: the object is all that is read.
    let json = body.get(body.find('{')?..=body.rfind('}')?)?;
    Some(serde_json::from_str::<Fresh>(json).ok()?.history)
}
