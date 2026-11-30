//! Memory routes: both banks of the open project, its own bank and the user bank. Edit writes a new
//! memory that supersedes the old one and forget writes a tombstone, as `stone remember --update`
//! and `stone forget` do.

use axum::Json;
use axum::body::Bytes;
use axum::extract::{Path, State};
use carvestone_engine::memory::{self, Bank, Memory, NewMemory};
use carvestone_engine::memory_recall::title_of;
use carvestone_engine::{EngineError, Repo};
use serde::{Deserialize, Serialize};

use crate::AppState;
use crate::error::ApiError;
use crate::extract::{Q, run};

#[derive(Debug, Default, Deserialize)]
pub(crate) struct MemoryParams {
    /// Words that must all appear in the title, body or keys.
    q: Option<String>,
    /// `project` or `user`.
    bank: Option<String>,
    /// Exactly this scope.
    scope: Option<String>,
    kind: Option<String>,
    since: Option<String>,
    until: Option<String>,
    /// Every project's memories of the user bank, not only this project's.
    #[serde(default)]
    all: bool,
}

/// The project's bank, then the user bank when one can be opened.
fn with_banks<T>(repo: &Repo, call: impl FnOnce(&[&Repo]) -> Result<T, EngineError>) -> Result<T, EngineError> {
    let user = memory::open()?;
    call(&[repo, &user])
}

fn project_of(repo: &Repo) -> Option<String> {
    Some(repo.store.config.project.trim().to_string()).filter(|p| !p.is_empty())
}

pub(crate) async fn list(
    State(state): State<AppState>,
    Q(params): Q<MemoryParams>,
) -> Result<Json<Vec<Memory>>, ApiError> {
    let found = run(&state, move |repo| {
        let project = if params.all { None } else { project_of(&repo) };
        let mut found = with_banks(&repo, |banks| memory::list_in(banks, None, project.as_deref()))?;
        let words: Vec<String> = params
            .q
            .as_deref()
            .unwrap_or_default()
            .split_whitespace()
            .map(str::to_lowercase)
            .collect();
        let given = |v: &Option<String>| {
            v.as_deref()
                .map(str::trim)
                .filter(|v| !v.is_empty())
                .map(str::to_string)
        };
        let (bank, scope, kind) = (given(&params.bank), given(&params.scope), given(&params.kind));
        let (since, until) = (given(&params.since), given(&params.until));
        found.retain(|m| {
            let text = format!("{} {} {}", m.title, m.body, m.keys.join(" ")).to_lowercase();
            words.iter().all(|w| text.contains(w.as_str()))
                && bank.as_deref().is_none_or(|b| m.bank.as_str() == b)
                && scope.as_deref().is_none_or(|s| m.scope == s)
                && kind.as_deref().is_none_or(|k| m.kind == k)
                && since.as_deref().is_none_or(|s| m.date() >= s)
                && until.as_deref().is_none_or(|u| m.date() <= u)
        });
        // Newest first: the page reads like a feed.
        found.sort_by(|a, b| (b.created.as_str(), b.id.as_str()).cmp(&(a.created.as_str(), a.id.as_str())));
        Ok(found)
    })
    .await?;
    Ok(Json(found))
}

#[derive(Debug, Deserialize)]
pub(crate) struct UpdateRequest {
    /// The new text; its first line is the title.
    text: String,
    category: Option<String>,
    keys: Option<Vec<String>>,
}

#[derive(Debug, Serialize)]
pub(crate) struct Written {
    id: String,
    bank: Bank,
}

/// `POST /api/memory/<id>` writes a replacement; `POST /api/memory/<id>/forget` forgets it.
pub(crate) async fn write(
    State(state): State<AppState>,
    Path(rest): Path<String>,
    body: Bytes,
) -> Result<Json<Written>, ApiError> {
    if let Some(id) = rest.strip_suffix("/forget") {
        let id = id.to_string();
        let written = run(&state, move |repo| {
            with_banks(&repo, |banks| {
                let holder = memory::holder(banks, &id)
                    .ok_or_else(|| EngineError::Invalid(format!("no bank holds a memory {id}")))?;
                let tombstone = memory::forget(holder, &id)?;
                Ok(Written {
                    id: tombstone.to_string(),
                    bank: memory::bank_of(holder),
                })
            })
        })
        .await?;
        return Ok(Json(written));
    }
    let body: UpdateRequest = serde_json::from_slice(&body)
        .map_err(|err| ApiError::bad_request(format!("send {{text}} to replace the memory: {err}")))?;
    if body.text.trim().is_empty() {
        return Err(ApiError::bad_request("a memory needs text"));
    }
    let id = rest;
    let written = run(&state, move |repo| {
        with_banks(&repo, |banks| {
            let holder = memory::holder(banks, &id)
                .ok_or_else(|| EngineError::Invalid(format!("no bank holds a memory {id}")))?;
            let old = memory::all(holder)?
                .into_iter()
                .find(|m| m.id == id.trim())
                .ok_or_else(|| EngineError::Invalid(format!("no memory {id}")))?;
            let entry = NewMemory {
                title: title_of(&body.text),
                kind: old.kind.clone(),
                scope: old.scope.clone(),
                category: body.category.or(old.category.clone()),
                about: old.about.clone(),
                keys: body.keys.unwrap_or(old.keys.clone()),
                source: Some("web".into()),
                supersedes: Some(old.id.clone()),
                body: body.text,
                ..Default::default()
            };
            let id = memory::write(holder, &entry)?;
            Ok(Written {
                id: id.to_string(),
                bank: memory::bank_of(holder),
            })
        })
    })
    .await?;
    Ok(Json(written))
}
