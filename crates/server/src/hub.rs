//! One server for every listed project. `/p/<name>/api/...` goes to that project's own API (its
//! own watcher and cache, opened on the first request), `/p/<name>/...` is the web UI of that
//! project, `/api/projects` lists and adds projects, and `/` goes to the project the server was
//! started in. The old `/api/...` keeps answering for that project.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use axum::Json;
use axum::Router;
use axum::body::Body;
use axum::extract::{Path, Request, State};
use axum::http::Uri;
use axum::middleware::from_fn_with_state;
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::{any, get};
use carvestone_engine::Repo;
use carvestone_engine::create::init_with;
use carvestone_engine::projects::{self, ListedProject};
use serde::{Deserialize, Serialize};
use tower::ServiceExt;

use crate::error::ApiError;
use crate::extract::{Body as JsonBody, Q};
use crate::guard::{AllowedHosts, guard_hosts};
use crate::watch::Watcher;
use crate::{AppState, app, events, lasting, local_state, native};

/// The projects a server answers for.
pub(crate) struct Hub {
    /// The user's project list; `None` when no home folder is known.
    list_file: Option<PathBuf>,
    /// The project `stone serve` started in.
    home: ListedProject,
    hosts: Arc<AllowedHosts>,
    watch: bool,
    max_age: std::time::Duration,
    life: Arc<crate::Life>,
    /// Opened projects by lower-case name; the watcher lives as long as the entry.
    opened: Mutex<HashMap<String, (Router, Option<Watcher>)>>,
}

#[derive(Clone)]
struct Shared(Arc<Hub>);

impl Hub {
    pub(crate) fn new(
        home_repo: &Repo,
        home_router: Router,
        hosts: Arc<AllowedHosts>,
        watch: bool,
        max_age: std::time::Duration,
        life: Arc<crate::Life>,
    ) -> Hub {
        let list_file = projects::default_file().ok();
        let root = home_repo.store.layout.root.clone();
        let listed = list_file
            .as_deref()
            .and_then(|file| projects::load(file).ok())
            .and_then(|list| projects::find_by_path(&list, &root));
        let home = listed.unwrap_or_else(|| ListedProject {
            name: projects::url_name(home_repo, &root),
            path: root.display().to_string().replace('\\', "/"),
            present: true,
        });
        let mut opened = HashMap::new();
        opened.insert(home.name.to_lowercase(), (home_router, None));
        Hub {
            list_file,
            home,
            hosts,
            watch,
            max_age,
            life,
            opened: Mutex::new(opened),
        }
    }

    pub(crate) fn home_name(&self) -> &str {
        &self.home.name
    }

    fn listed(&self) -> Vec<ListedProject> {
        self.list_file
            .as_deref()
            .and_then(|file| projects::load(file).ok())
            .unwrap_or_default()
    }

    /// The API router of project `name`, opening it on first use.
    fn router(&self, name: &str) -> Result<Router, ApiError> {
        let key = name.to_lowercase();
        if let Some((router, _)) = self.opened.lock().unwrap_or_else(PoisonError::into_inner).get(&key) {
            return Ok(router.clone());
        }
        let project = self
            .listed()
            .into_iter()
            .find(|p| p.name.eq_ignore_ascii_case(name))
            .ok_or_else(|| ApiError::not_found(format!("no listed project is named {name}")))?;
        self.open(&project)
    }

    /// The API router of the project a one-shot `stone` asks about. A background server asked by
    /// another build stops, so the next run starts its own build; `same_build` refuses another
    /// build on any server, for answers whose shape the two builds may not share.
    fn asked(&self, query: &ServedQuery, same_build: bool) -> Result<Router, ApiError> {
        let life = &self.life;
        let other = matches!((&query.v, &life.version), (Some(asks), Some(runs)) if asks != runs);
        if other && life.background {
            life.stop.notify_one();
        }
        if other && (life.background || same_build) {
            return Err(ApiError::not_found("this server is another build"));
        }
        let root = std::path::Path::new(&query.root);
        let home = std::slice::from_ref(&self.home);
        let listed = projects::find_by_path(home, root).or_else(|| projects::find_by_path(&self.listed(), root));
        let project = match listed {
            Some(project) => project,
            None if root.is_absolute() && root.join("stone").join("config.yml").is_file() => {
                let path = root.display().to_string().replace('\\', "/");
                ListedProject {
                    // No listed name starts with `@`: a name is one URL segment.
                    name: format!("@{path}"),
                    path,
                    present: true,
                }
            }
            None => return Err(ApiError::not_found("this server holds no project in that folder")),
        };
        self.open(&project)
    }

    /// The API router of `project`, listed or not, opening it on first use.
    fn open(&self, project: &ListedProject) -> Result<Router, ApiError> {
        let key = project.name.to_lowercase();
        if let Some((router, _)) = self.opened.lock().unwrap_or_else(PoisonError::into_inner).get(&key) {
            return Ok(router.clone());
        }
        let repo = Repo::open(std::path::Path::new(&project.path)).map_err(ApiError::from)?;
        let state = lasting(
            AppState {
                hosts: Arc::clone(&self.hosts),
                bus: events::Bus::new(),
                native: native::Native::default(),
                ..local_state(repo)
            },
            self.max_age,
            self.watch,
        );
        let watcher = if self.watch {
            Some(
                crate::watch::start(
                    state.repo.clone(),
                    state.bus.clone(),
                    state.native.clone(),
                    state.quiet.clone(),
                )
                .map_err(|e| ApiError::internal(e.to_string()))?,
            )
        } else {
            None
        };
        let router = app(state);
        let mut opened = self.opened.lock().unwrap_or_else(PoisonError::into_inner);
        let entry = opened.entry(key).or_insert((router, watcher));
        Ok(entry.0.clone())
    }
}

/// What `/api/projects` answers: the project the server started in first, then the listed ones.
#[derive(Debug, Serialize)]
struct ProjectsReply {
    home: String,
    projects: Vec<ListedProject>,
}

async fn list(State(hub): State<Shared>) -> Json<ProjectsReply> {
    let hub = hub.0;
    let mut projects = hub.listed();
    if !projects.iter().any(|p| p.name.eq_ignore_ascii_case(&hub.home.name)) {
        projects.insert(0, hub.home.clone());
    }
    Json(ProjectsReply {
        home: hub.home.name.clone(),
        projects,
    })
}

#[derive(Debug, Deserialize)]
struct AddRequest {
    path: String,
}

/// Lists a folder as `stone project add` does, creating its store when missing.
async fn add(State(hub): State<Shared>, JsonBody(body): JsonBody<AddRequest>) -> Result<Json<ListedProject>, ApiError> {
    let Some(file) = hub.0.list_file.clone() else {
        return Err(ApiError::internal("no home folder; set STONE_PROJECTS"));
    };
    let root = PathBuf::from(body.path.trim());
    if !root.is_absolute() || !root.is_dir() {
        return Err(ApiError::bad_request(format!(
            "{} is not a folder; give a full path",
            body.path.trim()
        )));
    }
    let added = tokio::task::spawn_blocking(move || {
        if !root.join("stone").join("config.yml").is_file() {
            init_with(&root, None, false)?;
        }
        projects::add(&file, &root)
    })
    .await
    .map_err(|e| ApiError::internal(e.to_string()))?
    .map_err(ApiError::from)?;
    Ok(Json(added.project))
}

async fn project_api(State(hub): State<Shared>, Path((name, rest)): Path<(String, String)>, req: Request) -> Response {
    let router = match hub.0.router(&name) {
        Ok(router) => router,
        Err(err) => return err.into_response(),
    };
    let query = req.uri().query().map(|q| format!("?{q}")).unwrap_or_default();
    let Ok(uri) = format!("/api/{rest}{query}").parse::<Uri>() else {
        return ApiError::bad_request("bad path").into_response();
    };
    let (mut parts, body) = req.into_parts();
    parts.uri = uri;
    // The hub's own path parameters must not reach the project's routes, whose extractors would
    // read them as their own.
    parts.extensions = Default::default();
    match router.oneshot(Request::from_parts(parts, body)).await {
        Ok(response) => response,
        Err(never) => match never {},
    }
}

#[derive(Deserialize)]
struct ServedQuery {
    root: String,
    /// The build that asks.
    v: Option<String>,
}

/// Settles the index of the project whose folder is `root`, for a one-shot `stone` that then
/// reads it without a refresh of its own. A folder with a store that is not listed is opened for
/// as long as the server runs; a folder without one gets a 404, and that run refreshes itself.
/// A background server asked by another build stops, so the next run starts its own build.
async fn served(State(hub): State<Shared>, Q(query): Q<ServedQuery>, req: Request) -> Response {
    let router = match hub.0.asked(&query, false) {
        Ok(router) => router,
        Err(err) => return err.into_response(),
    };
    forward(router, req.headers(), Uri::from_static("/api/fresh")).await
}

/// `stone code find` and `stone history <file>` answered here for a one-shot `stone` of the same
/// build: the index is settled first, then the answer comes from this process, which keeps the
/// file list, the repos and the items between calls.
async fn served_op(
    State(hub): State<Shared>,
    Path(op): Path<String>,
    Q(query): Q<ServedQuery>,
    req: Request,
) -> Response {
    let api = match op.as_str() {
        "code/find" => "/api/code/find",
        "why" => "/api/why",
        "search" => "/api/search",
        _ => return ApiError::not_found(format!("no answer is served for {op}")).into_response(),
    };
    let router = match hub.0.asked(&query, true) {
        Ok(router) => router,
        Err(err) => return err.into_response(),
    };
    let fresh = forward(router.clone(), req.headers(), Uri::from_static("/api/fresh")).await;
    if !fresh.status().is_success() {
        return fresh;
    }
    let Ok(uri) = format!("{api}?{}", req.uri().query().unwrap_or_default()).parse::<Uri>() else {
        return ApiError::bad_request("the query cannot be read").into_response();
    };
    forward(router, req.headers(), uri).await
}

/// A GET of `uri` on a project's own API, with the caller's headers (the host check reads them).
async fn forward(router: Router, headers: &axum::http::HeaderMap, uri: Uri) -> Response {
    let mut request = Request::new(Body::empty());
    *request.uri_mut() = uri;
    *request.headers_mut() = headers.clone();
    match router.oneshot(request).await {
        Ok(response) => response,
        Err(never) => match never {},
    }
}

/// The web UI of a project; the client router reads the project from the URL.
async fn project_page(State(hub): State<Shared>, Path(params): Path<Vec<(String, String)>>) -> Response {
    let name = params.first().map(|(_, v)| v.clone()).unwrap_or_default();
    if let Err(err) = hub.0.router(&name) {
        return err.into_response();
    }
    crate::ui::page("/")
}

async fn home(State(hub): State<Shared>) -> Redirect {
    Redirect::temporary(&format!("/p/{}/", hub.0.home.name))
}

/// The routes of `hub` in front of `fallback`, the router of the project the server started in.
pub(crate) fn routes(hub: Arc<Hub>, fallback: Router) -> Router {
    let hosts = Arc::clone(&hub.hosts);
    let projects = Router::new()
        .route("/api/projects", get(list).post(add))
        .route("/api/served", get(served))
        .route("/api/served/{*op}", get(served_op))
        .route("/p/{name}/api/projects", get(list).post(add))
        .route("/p/{name}/api/{*rest}", any(project_api))
        .route("/p/{name}", get(project_page))
        .route("/p/{name}/", get(project_page))
        .route("/p/{name}/{*rest}", get(project_page))
        .route("/", get(home))
        .with_state(Shared(hub));
    projects
        .fallback_service(fallback.into_service::<Body>())
        .layer(from_fn_with_state(hosts, guard_hosts))
}
