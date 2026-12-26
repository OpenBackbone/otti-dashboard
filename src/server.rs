//! HTTP server: serves the Otti graph, coordination changes, blast radius and
//! live status from Otti and Prometheus. Everything is read-only.

use std::collections::BTreeSet;
use std::future::Future;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;
use axum::extract::{Path, Query, Request, State};
use axum::http::{header, HeaderName, HeaderValue, Method, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{any, get};
use axum::{Json, Router};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use tokio::net::TcpListener;
use tokio::sync::RwLock;
use tower_http::compression::CompressionLayer;

use crate::constant::{
    StaticAsset, ALLOW_HEADER_GET_HEAD, CACHE_CONTROL_NO_CACHE, CACHE_CONTROL_NO_STORE,
    DEFAULT_LISTEN_ADDRESS, DEFAULT_LISTEN_PORT, ERROR_AMBIGUOUS_NODE_PREFIX,
    ERROR_GRAPH_NOT_LOADED, ERROR_NODE_ID_SUFFIX, ERROR_UNKNOWN_NODE_PREFIX, ETAG_QUOTE,
    HEALTHCHECK_HOST_HEADER_PREFIX, HEALTHCHECK_HOST_HEADER_VALUE, HEALTHCHECK_HTTP_METHOD,
    HEALTHCHECK_HTTP_VERSION, HEALTHCHECK_OK_PREFIXES, HEALTHCHECK_TIMEOUT_SECONDS,
    HOST_PORT_SEPARATOR, HTTP_LINE_SEPARATOR, LISTEN_ENV, LOG_LISTENING_PREFIX,
    LOG_OTTI_CHANGES_LOADED, LOG_OTTI_GRAPH_LOADED, LOG_TASK_RESTART_PREFIX,
    LOG_TASK_RESTART_SUFFIX, LOG_TASK_STOPPED_SUFFIX, LOOPBACK_HOST,
    OBSERVABILITY_GRAPH_PENDING_DELAY_SECONDS, PATH_SEPARATOR, READY_REASON_CHANGES_ERROR_PREFIX,
    READY_REASON_CHANGES_NOT_LOADED, READY_REASON_GRAPH_ERROR_PREFIX,
    READY_REASON_GRAPH_NOT_LOADED, READY_REASON_SEPARATOR, RESPONSE_BODY_OK, ROUTE_PATH_API_BLAST,
    ROUTE_PATH_API_CHANGES, ROUTE_PATH_API_GRAPH, ROUTE_PATH_API_STATUS, ROUTE_PATH_INDEX,
    ROUTE_PATH_STATIC_ASSET_WILDCARD, SECURITY_HEADERS, STATIC_ASSETS,
    SUPERVISOR_RESTART_DELAY_SECONDS, TASK_NAME_OBSERVABILITY, TASK_NAME_OTTI_REFRESH,
    WARNING_OBSERVABILITY_REFRESH_FAILED_PREFIX, WARNING_OTTI_CHANGES_REFRESH_FAILED_PREFIX,
    WARNING_OTTI_GRAPH_REFRESH_FAILED_PREFIX,
};
use crate::graph::{Blast, Edge, Graph, Node, ResolveError, ViolationView};
use crate::live::{self, LiveState, Settings};
use crate::otti::wire::{Change, ChangeState};
use crate::otti::{OttiClient, OttiReader};

/// Server configuration.
pub struct Config {
    /// HTTP listen address.
    pub listen: String,
    /// Live observability settings.
    pub settings: Settings,
    /// Otti client settings.
    pub otti: crate::otti::Settings,
}

/// Last-good Otti graph and changes held by the server.
#[derive(Default)]
pub struct Remote {
    graph: Option<Graph>,
    violations: Vec<ViolationView>,
    revision: Option<String>,
    graph_etag: Option<String>,
    graph_loaded_at: Option<DateTime<Utc>>,
    graph_error: Option<String>,
    changes: Vec<Change>,
    changes_etag: Option<String>,
    changes_revision: Option<String>,
    changes_loaded: bool,
    changes_loaded_at: Option<DateTime<Utc>>,
    changes_error: Option<String>,
}

impl Remote {
    fn is_ready(&self) -> bool {
        self.graph.is_some()
            && self.changes_loaded
            && self.graph_error.is_none()
            && self.changes_error.is_none()
    }
}

/// Shared server state.
pub struct AppState {
    otti: Arc<dyn OttiReader>,
    remote: RwLock<Remote>,
    live: LiveState,
}

/// Shared handle to the server state.
pub type Shared = Arc<AppState>;

/// Builds server state around an Otti reader (the production client or a test double).
pub fn build_state(otti: Arc<dyn OttiReader>, settings: Settings) -> Result<Shared> {
    Ok(Arc::new(AppState {
        otti,
        remote: RwLock::new(Remote::default()),
        live: LiveState::build_live_state(settings)?,
    }))
}

/// Sends a raw HTTP GET to the local health endpoint and reports whether it answered 200.
pub fn check_local_health(path: &str) -> Result<bool> {
    let listen = std::env::var(LISTEN_ENV).unwrap_or_else(|_| DEFAULT_LISTEN_ADDRESS.to_owned());
    let port = listen.rsplit(':').next().unwrap_or(DEFAULT_LISTEN_PORT);
    let mut stream = TcpStream::connect_timeout(
        &format!("{LOOPBACK_HOST}{HOST_PORT_SEPARATOR}{port}").parse()?,
        Duration::from_secs(HEALTHCHECK_TIMEOUT_SECONDS),
    )?;
    stream.set_read_timeout(Some(Duration::from_secs(HEALTHCHECK_TIMEOUT_SECONDS)))?;
    let request = format!(
        "{HEALTHCHECK_HTTP_METHOD} {path} {HEALTHCHECK_HTTP_VERSION}{HTTP_LINE_SEPARATOR}{HEALTHCHECK_HOST_HEADER_PREFIX}{HEALTHCHECK_HOST_HEADER_VALUE}{HTTP_LINE_SEPARATOR}{HTTP_LINE_SEPARATOR}"
    );
    stream.write_all(request.as_bytes())?;
    let mut response = String::new();
    stream.read_to_string(&mut response)?;
    Ok(HEALTHCHECK_OK_PREFIXES
        .iter()
        .any(|prefix| response.starts_with(prefix)))
}

/// Production entry point: builds the HTTP client and serves.
pub async fn serve(config: Config) -> Result<()> {
    let client = OttiClient::build_client(&config.otti)?;
    let state = build_state(Arc::new(client), config.settings)?;
    let listener = TcpListener::bind(&config.listen).await?;
    tracing::info!("{LOG_LISTENING_PREFIX}{}", config.listen);
    serve_with_state(state, listener).await
}

/// Serves the dashboard on an already-bound listener.
pub async fn serve_with_state(state: Shared, listener: TcpListener) -> Result<()> {
    spawn_background_tasks(state.clone());
    let app = build_router(state);
    axum::serve(listener, app)
        .with_graceful_shutdown(wait_for_shutdown_signal())
        .await?;
    Ok(())
}

async fn wait_for_shutdown_signal() {
    let mut terminate =
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).ok();
    tokio::select! {
        _ = tokio::signal::ctrl_c() => {},
        _ = wait_for_terminate_signal(&mut terminate) => {},
    }
}

async fn wait_for_terminate_signal(signal: &mut Option<tokio::signal::unix::Signal>) {
    match signal.as_mut() {
        Some(signal) => {
            signal.recv().await;
        }
        None => std::future::pending().await,
    }
}

/// Builds the dashboard HTTP router.
pub fn build_router(state: Shared) -> Router {
    Router::new()
        .route(ROUTE_PATH_INDEX, get(serve_index))
        .route(crate::constant::HEALTHZ_PATH, get(get_health))
        .route(crate::constant::READYZ_PATH, get(get_readiness))
        .route(ROUTE_PATH_API_STATUS, get(get_api_status))
        .route(ROUTE_PATH_API_GRAPH, get(get_api_graph))
        .route(ROUTE_PATH_API_CHANGES, get(get_api_changes))
        .route(ROUTE_PATH_API_BLAST, get(get_api_blast))
        .route(ROUTE_PATH_STATIC_ASSET_WILDCARD, any(serve_static_asset))
        .layer(CompressionLayer::new())
        .layer(middleware::from_fn(add_security_headers))
        .with_state(state)
}

fn spawn_background_tasks(state: Shared) {
    supervise_task(TASK_NAME_OTTI_REFRESH, state.clone(), run_otti_refresh_loop);
    supervise_task(TASK_NAME_OBSERVABILITY, state, run_observability_loop);
}

async fn run_otti_refresh_loop(state: Shared) {
    loop {
        refresh_otti(&state).await;
        let seconds = state.live.settings.refresh_seconds;
        tokio::time::sleep(Duration::from_secs(seconds)).await;
    }
}

async fn run_observability_loop(state: Shared) {
    loop {
        let graph = state.remote.read().await.graph.clone();
        let Some(graph) = graph else {
            let delay = OBSERVABILITY_GRAPH_PENDING_DELAY_SECONDS;
            tokio::time::sleep(Duration::from_secs(delay)).await;
            continue;
        };
        refresh_observability(&state, &graph).await;
        let seconds = state.live.settings.refresh_seconds;
        tokio::time::sleep(Duration::from_secs(seconds)).await;
    }
}

async fn refresh_observability(state: &Shared, graph: &Graph) {
    match live::discover_live_state(graph, &state.live.client, &state.live.settings).await {
        Ok(discovery) => {
            *state.live.discovery.write().await = Arc::new(discovery);
            *state.live.last_error.write().await = None;
        }
        Err(error) => {
            let message = format!("{error:#}");
            tracing::warn!("{WARNING_OBSERVABILITY_REFRESH_FAILED_PREFIX}{message}");
            *state.live.last_error.write().await = Some(message);
        }
    }
}

/// Runs a background task and restarts it if it ever stops (for example, panics).
fn supervise_task<F, Fut>(name: &'static str, state: Shared, task: F)
where
    F: Fn(Shared) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = ()> + Send + 'static,
{
    tokio::spawn(async move {
        loop {
            let result = tokio::spawn(task(state.clone())).await;
            tracing::error!(
                "{name}{LOG_TASK_STOPPED_SUFFIX}{result:?}{LOG_TASK_RESTART_PREFIX}{SUPERVISOR_RESTART_DELAY_SECONDS}{LOG_TASK_RESTART_SUFFIX}"
            );
            tokio::time::sleep(Duration::from_secs(SUPERVISOR_RESTART_DELAY_SECONDS)).await;
        }
    });
}

async fn refresh_otti(state: &Shared) {
    refresh_otti_graph(state).await;
    refresh_otti_changes(state).await;
}

async fn refresh_otti_graph(state: &Shared) {
    let etag = state.remote.read().await.graph_etag.clone();
    match state.otti.get_graph(etag.as_deref()).await {
        Ok(fetched) => {
            let mut remote = state.remote.write().await;
            if let Some(etag) = fetched.etag {
                remote.graph_etag = Some(etag);
            }
            let Some(wire) = fetched.body else {
                remote.graph_error = None;
                return;
            };
            let (graph, violations) = Graph::build_from_otti(&wire);
            remote.revision = Some(wire.revision.clone());
            remote.graph = Some(graph);
            remote.violations = violations;
            remote.graph_loaded_at = Some(Utc::now());
            remote.graph_error = None;
            tracing::info!(
                revision = %wire.revision,
                nodes = wire.nodes.len(),
                edges = wire.edges.len(),
                LOG_OTTI_GRAPH_LOADED
            );
        }
        Err(error) => {
            let message = format!("{error:#}");
            tracing::warn!("{WARNING_OTTI_GRAPH_REFRESH_FAILED_PREFIX}{message}");
            state.remote.write().await.graph_error = Some(message);
        }
    }
}

async fn refresh_otti_changes(state: &Shared) {
    let etag = state.remote.read().await.changes_etag.clone();
    match state.otti.get_changes(etag.as_deref()).await {
        Ok(fetched) => {
            let mut remote = state.remote.write().await;
            if let Some(etag) = fetched.etag {
                remote.changes_revision = Some(extract_etag_revision(&etag));
                remote.changes_etag = Some(etag);
            }
            if let Some(changes) = fetched.body {
                remote.changes = changes;
                remote.changes_loaded_at = Some(Utc::now());
                remote.changes_loaded = true;
                tracing::info!(count = remote.changes.len(), LOG_OTTI_CHANGES_LOADED);
            }
            remote.changes_error = None;
        }
        Err(error) => {
            let message = format!("{error:#}");
            tracing::warn!("{WARNING_OTTI_CHANGES_REFRESH_FAILED_PREFIX}{message}");
            state.remote.write().await.changes_error = Some(message);
        }
    }
}

/// Extracts the unquoted revision from Otti's `/v1/changes` strong ETag.
fn extract_etag_revision(etag: &str) -> String {
    etag.strip_prefix(ETAG_QUOTE)
        .and_then(|rest| rest.strip_suffix(ETAG_QUOTE))
        .unwrap_or(etag)
        .to_owned()
}

// ---------------------------------------------------------------- assets

fn find_static_asset(path: &str) -> Option<&'static StaticAsset> {
    STATIC_ASSETS.iter().find(|asset| asset.path == path)
}

fn build_asset_response(asset: &StaticAsset) -> Response {
    (
        [
            (header::CONTENT_TYPE, asset.content_type),
            (header::CACHE_CONTROL, CACHE_CONTROL_NO_CACHE),
        ],
        asset.body,
    )
        .into_response()
}

async fn serve_index() -> Response {
    serve_static_asset_for_path(ROUTE_PATH_INDEX)
}

async fn serve_static_asset(method: Method, Path(path): Path<String>) -> Response {
    let request_path = format!("{PATH_SEPARATOR}{path}");
    let Some(asset) = find_static_asset(&request_path) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if matches!(method, Method::GET | Method::HEAD) {
        return build_asset_response(asset);
    }
    (
        StatusCode::METHOD_NOT_ALLOWED,
        [(header::ALLOW, ALLOW_HEADER_GET_HEAD)],
    )
        .into_response()
}

fn serve_static_asset_for_path(request_path: &str) -> Response {
    match find_static_asset(request_path) {
        Some(asset) => build_asset_response(asset),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn add_security_headers(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    for (name, value) in SECURITY_HEADERS {
        headers.insert(
            HeaderName::from_static(name),
            HeaderValue::from_static(value),
        );
    }
    response
}

// ---------------------------------------------------------------- api

/// API error response carrying a single error message.
#[derive(Serialize)]
struct ErrorResponse {
    error: String,
}

/// API error response listing ambiguous resolution candidates.
#[derive(Serialize)]
struct CandidatesErrorResponse {
    error: String,
    candidates: Vec<String>,
}

/// Graph API response, empty before the first Otti load.
#[derive(Serialize)]
struct GraphResponse {
    nodes: Vec<Node>,
    edges: Vec<Edge>,
    revision: Option<String>,
    loaded_at: Option<DateTime<Utc>>,
    violations: Vec<ViolationView>,
    error: Option<String>,
}

/// Changes API response.
#[derive(Serialize)]
struct ChangesResponse {
    changes: Vec<ChangeView>,
    revision: Option<String>,
    loaded_at: Option<DateTime<Utc>>,
    error: Option<String>,
}

/// One change touch with its node resolved to a public ID.
#[derive(Serialize)]
struct TouchView {
    text: String,
    node: String,
    internal_id: String,
}

/// One change exposed through the changes and blast APIs.
#[derive(Serialize)]
struct ChangeView {
    id: String,
    intent: String,
    actor: String,
    state: ChangeState,
    touches: Vec<TouchView>,
    nodes: Vec<String>,
    internal_node_ids: Vec<String>,
    owner_token_id: String,
    opened_at: DateTime<Utc>,
    expires_at: DateTime<Utc>,
    lease_seconds: u32,
    closed_at: Option<DateTime<Utc>>,
    override_reason: Option<String>,
    overrides: Vec<String>,
}

/// Blast-radius API response including touching changes and graph revision.
#[derive(Serialize)]
struct BlastResponse {
    #[serde(flatten)]
    blast: Blast,
    changes: Vec<ChangeView>,
    revision: Option<String>,
}

fn build_error_response(status: StatusCode, message: impl Into<String>) -> Response {
    (
        status,
        Json(ErrorResponse {
            error: message.into(),
        }),
    )
        .into_response()
}

fn build_candidates_error_response(
    status: StatusCode,
    message: impl Into<String>,
    candidates: Vec<String>,
) -> Response {
    (
        status,
        Json(CandidatesErrorResponse {
            error: message.into(),
            candidates,
        }),
    )
        .into_response()
}

async fn get_health() -> Response {
    (
        [(header::CACHE_CONTROL, CACHE_CONTROL_NO_STORE)],
        RESPONSE_BODY_OK,
    )
        .into_response()
}

async fn get_readiness(State(state): State<Shared>) -> Response {
    let remote = state.remote.read().await;
    if remote.is_ready() {
        return (
            [(header::CACHE_CONTROL, CACHE_CONTROL_NO_STORE)],
            RESPONSE_BODY_OK,
        )
            .into_response();
    }
    let reasons = collect_readiness_reasons(&remote);
    (
        StatusCode::SERVICE_UNAVAILABLE,
        [(header::CACHE_CONTROL, CACHE_CONTROL_NO_STORE)],
        reasons.join(READY_REASON_SEPARATOR),
    )
        .into_response()
}

fn collect_readiness_reasons(remote: &Remote) -> Vec<String> {
    let mut reasons = Vec::new();
    if remote.graph.is_none() {
        reasons.push(READY_REASON_GRAPH_NOT_LOADED.to_owned());
    }
    if !remote.changes_loaded {
        reasons.push(READY_REASON_CHANGES_NOT_LOADED.to_owned());
    }
    if let Some(error) = &remote.graph_error {
        reasons.push(format!("{READY_REASON_GRAPH_ERROR_PREFIX}{error}"));
    }
    if let Some(error) = &remote.changes_error {
        reasons.push(format!("{READY_REASON_CHANGES_ERROR_PREFIX}{error}"));
    }
    reasons
}

async fn get_api_graph(State(state): State<Shared>) -> Response {
    let remote = state.remote.read().await;
    let (nodes, edges, error) = match &remote.graph {
        Some(graph) => (
            graph.nodes.clone(),
            graph.edges.clone(),
            remote.graph_error.clone(),
        ),
        None => (
            Vec::new(),
            Vec::new(),
            remote
                .graph_error
                .clone()
                .or_else(|| Some(ERROR_GRAPH_NOT_LOADED.to_owned())),
        ),
    };
    let response = GraphResponse {
        nodes,
        edges,
        revision: remote.revision.clone(),
        loaded_at: remote.graph_loaded_at,
        violations: remote.violations.clone(),
        error,
    };
    (
        [(header::CACHE_CONTROL, CACHE_CONTROL_NO_STORE)],
        Json(response),
    )
        .into_response()
}

#[derive(Deserialize)]
struct ChangesQuery {
    node: Option<String>,
}

async fn get_api_changes(
    State(state): State<Shared>,
    Query(parameters): Query<ChangesQuery>,
) -> Response {
    let remote = state.remote.read().await;
    let graph = remote.graph.as_ref();
    let all_changes = build_changes(&remote.changes, graph);
    let changes = match parameters.node.as_deref() {
        Some(node) => match filter_changes_for_node(all_changes, graph, node) {
            Ok(filtered) => filtered,
            Err(response) => return response,
        },
        None => all_changes,
    };
    let response = ChangesResponse {
        changes,
        revision: remote.changes_revision.clone(),
        loaded_at: remote.changes_loaded_at,
        error: remote.changes_error.clone(),
    };
    (
        [(header::CACHE_CONTROL, CACHE_CONTROL_NO_STORE)],
        Json(response),
    )
        .into_response()
}

fn filter_changes_for_node(
    changes: Vec<ChangeView>,
    graph: Option<&Graph>,
    node: &str,
) -> Result<Vec<ChangeView>, Response> {
    let resolved_internal = match graph {
        Some(graph) => match graph.resolve_node(node) {
            Ok(resolved) => Some(resolved.internal_id.clone()),
            Err(ResolveError::NotFound) => None,
            Err(ResolveError::Ambiguous { candidates }) => {
                let message = format!("{ERROR_AMBIGUOUS_NODE_PREFIX}{node}{ERROR_NODE_ID_SUFFIX}");
                return Err(build_candidates_error_response(
                    StatusCode::CONFLICT,
                    message,
                    candidates,
                ));
            }
        },
        None => None,
    };
    Ok(changes
        .into_iter()
        .filter(|change| change_matches_node(change, resolved_internal.as_deref(), node))
        .collect())
}

fn change_matches_node(change: &ChangeView, resolved_internal: Option<&str>, node: &str) -> bool {
    change.touches.iter().any(|touch| match resolved_internal {
        Some(internal) => touch.internal_id == internal,
        None => touch.internal_id == node || touch.node == node,
    })
}

async fn get_api_status(State(state): State<Shared>) -> Response {
    let (graph, revision) = {
        let remote = state.remote.read().await;
        (remote.graph.clone(), remote.revision.clone())
    };
    let snapshot = live::build_snapshot(&state.live, graph.as_ref(), revision.as_deref()).await;
    (
        [(header::CACHE_CONTROL, CACHE_CONTROL_NO_STORE)],
        Json(snapshot),
    )
        .into_response()
}

async fn get_api_blast(State(state): State<Shared>, Path(node_id): Path<String>) -> Response {
    let remote = state.remote.read().await;
    let Some(graph) = remote.graph.as_ref() else {
        return build_error_response(StatusCode::SERVICE_UNAVAILABLE, ERROR_GRAPH_NOT_LOADED);
    };
    let blast = match graph.build_blast(&node_id) {
        Ok(blast) => blast,
        Err(ResolveError::NotFound) => {
            return build_error_response(
                StatusCode::NOT_FOUND,
                format!("{ERROR_UNKNOWN_NODE_PREFIX}{node_id}{ERROR_NODE_ID_SUFFIX}"),
            );
        }
        Err(ResolveError::Ambiguous { candidates }) => {
            return build_candidates_error_response(
                StatusCode::CONFLICT,
                format!("{ERROR_AMBIGUOUS_NODE_PREFIX}{node_id}{ERROR_NODE_ID_SUFFIX}"),
                candidates,
            );
        }
    };
    let mut touched_internal: BTreeSet<String> = blast
        .affected
        .iter()
        .map(|affected| affected.internal_id.clone())
        .collect();
    touched_internal.insert(blast.internal_id.clone());
    let changes: Vec<ChangeView> = build_changes(&remote.changes, Some(graph))
        .into_iter()
        .filter(|change| change_touches_any(change, &touched_internal))
        .collect();
    let response = BlastResponse {
        blast,
        changes,
        revision: remote.revision.clone(),
    };
    (
        [(header::CACHE_CONTROL, CACHE_CONTROL_NO_STORE)],
        Json(response),
    )
        .into_response()
}

fn change_touches_any(change: &ChangeView, touched_internal: &BTreeSet<String>) -> bool {
    change
        .touches
        .iter()
        .any(|touch| touched_internal.contains(&touch.internal_id))
}

fn build_changes(changes: &[Change], graph: Option<&Graph>) -> Vec<ChangeView> {
    changes
        .iter()
        .map(|change| build_change_view(change, graph))
        .collect()
}

fn build_change_view(change: &Change, graph: Option<&Graph>) -> ChangeView {
    let touches: Vec<TouchView> = change
        .touches
        .iter()
        .map(|touch| {
            let public_id = graph
                .and_then(|graph| graph.get_public_id_for_internal(&touch.node))
                .unwrap_or(&touch.node);
            TouchView {
                text: touch.text.clone(),
                node: public_id.to_owned(),
                internal_id: touch.node.clone(),
            }
        })
        .collect();
    let nodes: Vec<String> = touches.iter().map(|touch| touch.node.clone()).collect();
    let internal_node_ids: Vec<String> = touches
        .iter()
        .map(|touch| touch.internal_id.clone())
        .collect();
    ChangeView {
        id: change.id.clone(),
        intent: change.intent.clone(),
        actor: change.actor.clone(),
        state: change.state,
        touches,
        nodes,
        internal_node_ids,
        owner_token_id: change.owner_token_id.clone(),
        opened_at: change.opened_at,
        expires_at: change.expires_at,
        lease_seconds: change.lease_seconds,
        closed_at: change.closed_at,
        override_reason: change.override_reason.clone(),
        overrides: change.overrides.clone(),
    }
}
