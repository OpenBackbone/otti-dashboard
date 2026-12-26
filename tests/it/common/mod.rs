//! Shared helpers for integration tests against local mock servers.

pub mod constant;

use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::extract::{Query, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use otti_dashboard::constant::{
    ACCESS_MFA, BEARER_PREFIX, ERROR_SNIPPET_MAX_CHARS, ETAG_HEADER, HTTP_ACCEPT_JSON,
    NODE_KIND_CONTAINER, NODE_KIND_MACHINE, NODE_KIND_ROUTE, NODE_KIND_SERVICE, NODE_KIND_VM,
    OTTI_CHANGES_PATH, OTTI_GRAPH_PATH, PROMETHEUS_LABEL_HOST, PROMETHEUS_LABEL_KIND,
    PROMETHEUS_LABEL_KIND_EXTERNAL, PROMETHEUS_LABEL_NAME, PROMETHEUS_LABEL_ROUTE,
    PROMETHEUS_LABEL_SERVICE, PROMETHEUS_QUERY_CONTAINER_MISSING,
    PROMETHEUS_QUERY_CONTAINER_RUNNING, PROMETHEUS_QUERY_CONTAINER_UNHEALTHY,
    PROMETHEUS_QUERY_HOST_LAST_SEEN, PROMETHEUS_QUERY_HOST_MISSING, PROMETHEUS_QUERY_PARAM,
    PROMETHEUS_QUERY_PATH, PROMETHEUS_QUERY_PROBE_LATENCY, PROMETHEUS_QUERY_PROBE_SUCCESS,
    PROMETHEUS_RESPONSE_SUCCESS, READYZ_PATH, RESPONSE_BODY_OK,
};
use otti_dashboard::otti::wire::{
    Change, ChangeState, ChangeTouch, Edge, EdgeKind, Graph as WireGraph, Node, NodeState,
    Severity, Violation,
};
use serde::Serialize;
use serde_json::Value;
use tokio::net::TcpListener;
use tokio::sync::Notify;

use self::constant::*;

/// Builds a no-proxy HTTP client with the test timeout.
pub fn build_text_client() -> reqwest::Client {
    reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(TEST_HTTP_TIMEOUT_SECONDS))
        .build()
        .unwrap()
}

/// Reads a UTF-8 fixture file relative to the package root.
pub fn read_fixture_file(path: &str) -> String {
    let fixture_path = Path::new(env!("CARGO_MANIFEST_DIR")).join(path);
    std::fs::read_to_string(&fixture_path)
        .unwrap_or_else(|error| panic!("read fixture {}: {error}", fixture_path.display()))
}

/// Fetches a response body as text.
pub async fn get_text(client: &reqwest::Client, url: &str) -> (StatusCode, String) {
    let response = client.get(url).send().await.unwrap();
    let status = response.status();
    (status, response.text().await.unwrap())
}

/// Fetches and decodes a JSON response body.
pub async fn get_json(client: &reqwest::Client, url: &str) -> (StatusCode, Value) {
    let response = client.get(url).send().await.unwrap();
    let status = response.status();
    let text = response.text().await.unwrap();
    let body = serde_json::from_str(&text).unwrap_or_else(|error| {
        panic!("{url} returned {status} with invalid JSON: {error}: {text:?}")
    });
    (status, body)
}

/// Binds a mock server listener on an ephemeral loopback port.
pub async fn bind_test_listener() -> (TcpListener, std::net::SocketAddr) {
    let listener = TcpListener::bind(TEST_BIND_ADDRESS).await.unwrap();
    let address = listener.local_addr().unwrap();
    (listener, address)
}

/// Polls the readiness endpoint until it returns `200 ok`.
pub async fn wait_for_ready(client: &reqwest::Client, base_url: &str) -> bool {
    let ready_url = format!("{base_url}{READYZ_PATH}");
    for _ in 0..TEST_WAIT_ATTEMPTS {
        let (status, body) = get_text(client, &ready_url).await;
        if status == StatusCode::OK && body == RESPONSE_BODY_OK {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(TEST_POLL_INTERVAL_MILLIS)).await;
    }
    false
}

/// Builds one fixture change matching Otti v0.2.0 `crates/otti-api/src/change.rs`
/// (`opened_at`/`expires_at` use RFC 3339 per `crates/otti-api/src/timestamp.rs`).
pub fn build_change(
    id: &str,
    intent: &str,
    text: &str,
    node_internal_id: &str,
    opened_at: &str,
    expires_at: &str,
) -> Change {
    Change {
        id: id.to_owned(),
        intent: intent.to_owned(),
        actor: TEST_ACTOR.to_owned(),
        state: ChangeState::Open,
        touches: vec![ChangeTouch {
            text: text.to_owned(),
            node: node_internal_id.to_owned(),
        }],
        owner_token_id: TEST_OWNER_TOKEN_ID.to_owned(),
        opened_at: opened_at.parse().unwrap(),
        expires_at: expires_at.parse().unwrap(),
        lease_seconds: TEST_LEASE_SECONDS,
        closed_at: None,
        override_reason: None,
        overrides: Vec::new(),
    }
}

/// Builds the primary fixture wire graph matching `OpenBackbone/otti` v0.2.0
/// `GET /v1/graph` (`crates/otti-api/src/graph.rs`); `tests/it/data/otti_graph.json`
/// is the raw wire fixture for that response.
pub fn build_wire_graph() -> WireGraph {
    WireGraph {
        revision: TEST_GRAPH_REVISION.to_owned(),
        nodes: vec![
            Node {
                id: TEST_HOST_INTERNAL_ID.to_owned(),
                public_id: TEST_HOST_ID.to_owned(),
                aliases: Vec::new(),
                kind: NODE_KIND_MACHINE.to_owned(),
                state: NodeState::Alive,
                reporter: Some(TEST_HOST_REPORTER.to_owned()),
                metadata: BTreeMap::new(),
            },
            Node {
                id: TEST_VM_INTERNAL_ID.to_owned(),
                public_id: TEST_VM_ID.to_owned(),
                aliases: Vec::new(),
                kind: NODE_KIND_VM.to_owned(),
                state: NodeState::Alive,
                reporter: None,
                metadata: BTreeMap::new(),
            },
            Node {
                id: TEST_WEB_INTERNAL_ID.to_owned(),
                public_id: TEST_WEB_ID.to_owned(),
                aliases: Vec::new(),
                kind: NODE_KIND_CONTAINER.to_owned(),
                state: NodeState::Alive,
                reporter: None,
                metadata: BTreeMap::from([(
                    TEST_METADATA_KEY_DOCKER_IMAGE.to_owned(),
                    Value::from(TEST_DOCKER_IMAGE),
                )]),
            },
            Node {
                id: TEST_NATIVE_INTERNAL_ID.to_owned(),
                public_id: TEST_NATIVE_ID.to_owned(),
                aliases: Vec::new(),
                kind: NODE_KIND_SERVICE.to_owned(),
                state: NodeState::Alive,
                reporter: None,
                metadata: BTreeMap::from([(
                    TEST_METADATA_KEY_DESIGNATION.to_owned(),
                    Value::from(TEST_DESIGNATION),
                )]),
            },
            Node {
                id: TEST_ROUTE_INTERNAL_ID.to_owned(),
                public_id: TEST_ROUTE_ID.to_owned(),
                aliases: Vec::new(),
                kind: NODE_KIND_ROUTE.to_owned(),
                state: NodeState::Unknown,
                reporter: None,
                metadata: BTreeMap::from([(
                    TEST_METADATA_KEY_ACCESS.to_owned(),
                    Value::from(ACCESS_MFA),
                )]),
            },
        ],
        edges: vec![
            // Otti direction is host -> child.
            Edge {
                from: TEST_HOST_INTERNAL_ID.to_owned(),
                to: TEST_VM_INTERNAL_ID.to_owned(),
                kind: EdgeKind::Hosts,
                note: None,
            },
            Edge {
                from: TEST_HOST_INTERNAL_ID.to_owned(),
                to: TEST_WEB_INTERNAL_ID.to_owned(),
                kind: EdgeKind::Hosts,
                note: None,
            },
            Edge {
                from: TEST_HOST_INTERNAL_ID.to_owned(),
                to: TEST_NATIVE_INTERNAL_ID.to_owned(),
                kind: EdgeKind::Hosts,
                note: None,
            },
            Edge {
                from: TEST_ROUTE_INTERNAL_ID.to_owned(),
                to: TEST_WEB_INTERNAL_ID.to_owned(),
                kind: EdgeKind::RouteDestination,
                note: None,
            },
        ],
        violations: vec![Violation {
            rule: TEST_VIOLATION_RULE.to_owned(),
            severity: Severity::Warning,
            node: Some(TEST_WEB_INTERNAL_ID.to_owned()),
            key: None,
            value: None,
            candidates: Vec::new(),
        }],
    }
}

/// Builds the primary fixture changes matching `OpenBackbone/otti` v0.2.0
/// `GET /v1/changes` (`crates/otti-api/src/change.rs`); `tests/it/data/otti_changes.json`
/// is the raw wire fixture for that response.
pub fn build_wire_changes() -> Vec<Change> {
    vec![build_change(
        TEST_CHANGE_ID,
        TEST_CHANGE_INTENT,
        TEST_CHANGE_TOUCH_TEXT,
        TEST_WEB_INTERNAL_ID,
        TEST_CHANGE_OPENED_AT,
        TEST_CHANGE_EXPIRES_AT,
    )]
}

/// Response mode of the mock Otti conditional endpoints.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mock304Behavior {
    /// Answer conditional requests with `304 Not Modified` and the same ETag.
    Conditional,
    /// Answer conditional requests with a `304 Not Modified` without an ETag.
    ConditionalWithoutEtag,
    /// Answer every request with `304 Not Modified`, even without `If-None-Match`.
    Unsolicited,
    /// Answer matching conditional requests with a different strong ETag.
    Mismatched,
}

/// Shared mock Otti server state.
pub struct MockOtti {
    /// Wire graph served at `/v1/graph`.
    pub graph: WireGraph,
    /// Strong ETag served with the graph.
    pub graph_etag: String,
    changes: Mutex<(String, Vec<Change>)>,
    /// Bearer token the mock requires.
    pub token: String,
    /// Number of graph requests answered with `304 Not Modified`.
    pub graph_304: AtomicUsize,
    /// Number of changes requests answered with `304 Not Modified`.
    pub changes_304: AtomicUsize,
    /// Makes graph requests fail with a reflected problem response.
    pub fail_graph: AtomicBool,
    /// Makes changes requests fail with a reflected problem response.
    pub fail_changes: AtomicBool,
    graph_304_behavior: Mutex<Mock304Behavior>,
    changes_304_behavior: Mutex<Mock304Behavior>,
    gate_open: AtomicBool,
    gate: Notify,
}

impl MockOtti {
    /// Builds a mock Otti server with the primary fixture data.
    pub fn build(token: &str) -> Arc<Self> {
        Self::build_with_data(
            token,
            build_wire_graph(),
            TEST_GRAPH_ETAG,
            TEST_CHANGES_ETAG,
            build_wire_changes(),
        )
    }

    /// Builds a mock Otti server with explicit fixture data.
    pub fn build_with_data(
        token: &str,
        graph: WireGraph,
        graph_etag: &str,
        changes_etag: &str,
        changes: Vec<Change>,
    ) -> Arc<Self> {
        Arc::new(Self {
            graph,
            graph_etag: graph_etag.to_owned(),
            changes: Mutex::new((changes_etag.to_owned(), changes)),
            token: token.to_owned(),
            graph_304: AtomicUsize::new(0),
            changes_304: AtomicUsize::new(0),
            fail_graph: AtomicBool::new(false),
            fail_changes: AtomicBool::new(false),
            graph_304_behavior: Mutex::new(Mock304Behavior::Conditional),
            changes_304_behavior: Mutex::new(Mock304Behavior::Conditional),
            gate_open: AtomicBool::new(false),
            gate: Notify::new(),
        })
    }

    /// Replaces the changes ETag and body served by the mock.
    pub fn update_changes(&self, etag: &str, changes: Vec<Change>) {
        *self.changes.lock().unwrap() = (etag.to_owned(), changes);
    }

    /// Sets how the mock graph endpoint answers conditional requests.
    pub fn set_graph_304_behavior(&self, behavior: Mock304Behavior) {
        *self.graph_304_behavior.lock().unwrap() = behavior;
    }

    /// Sets how the mock changes endpoint answers conditional requests.
    pub fn set_changes_304_behavior(&self, behavior: Mock304Behavior) {
        *self.changes_304_behavior.lock().unwrap() = behavior;
    }

    /// Builds the mock Otti router.
    pub fn build_router(self: &Arc<Self>) -> Router {
        Router::new()
            .route(OTTI_GRAPH_PATH, get(handle_mock_graph))
            .route(OTTI_CHANGES_PATH, get(handle_mock_changes))
            .with_state(self.clone())
    }

    /// Opens the first-request gate.
    pub fn open_gate(&self) {
        self.gate_open.store(true, Ordering::SeqCst);
        self.gate.notify_waiters();
    }

    /// Waits until the gate is open before answering a graph request.
    pub async fn wait_for_gate(&self) {
        loop {
            let notified = self.gate.notified();
            if self.gate_open.load(Ordering::SeqCst) {
                return;
            }
            notified.await;
        }
    }
}

/// RFC 9457 problem body returned by the mock Otti server.
#[derive(Serialize)]
struct ProblemResponse<'a> {
    #[serde(rename = "type")]
    problem_type: &'a str,
    title: String,
    status: u16,
    detail: String,
    code: &'a str,
}

fn build_problem_response(problem: ProblemResponse<'_>) -> Response {
    let status = StatusCode::from_u16(problem.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    (
        status,
        [(header::CONTENT_TYPE, TEST_PROBLEM_MEDIA_TYPE)],
        Json(problem),
    )
        .into_response()
}

fn get_authorization(headers: &HeaderMap) -> String {
    headers
        .get(TEST_HEADER_AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("")
        .to_owned()
}

/// Checks the bearer token and returns an unauthorized problem response on mismatch.
pub fn check_authorization(headers: &HeaderMap, state: &MockOtti) -> Option<Response> {
    let expected = format!("{BEARER_PREFIX}{}", state.token);
    let actual = headers
        .get(TEST_HEADER_AUTHORIZATION)
        .and_then(|value| value.to_str().ok());
    if actual == Some(expected.as_str()) {
        return None;
    }
    Some(build_problem_response(ProblemResponse {
        problem_type: TEST_PROBLEM_TYPE,
        title: TEST_PROBLEM_TITLE_UNAUTHORIZED.to_owned(),
        status: StatusCode::UNAUTHORIZED.as_u16(),
        detail: TEST_PROBLEM_DETAIL_UNAUTHORIZED.to_owned(),
        code: TEST_PROBLEM_CODE_UNAUTHORIZED,
    }))
}

fn build_not_modified_response(etag: Option<&str>) -> Response {
    let mut response = StatusCode::NOT_MODIFIED.into_response();
    if let Some(etag) = etag {
        response
            .headers_mut()
            .insert(ETAG_HEADER, HeaderValue::from_str(etag).unwrap());
    }
    response
}

fn build_behavior_304_response(
    behavior: Mock304Behavior,
    if_none_match: Option<&str>,
    etag: &str,
) -> Option<Response> {
    let matches = if_none_match == Some(etag);
    match behavior {
        Mock304Behavior::Conditional if matches => Some(build_not_modified_response(Some(etag))),
        Mock304Behavior::ConditionalWithoutEtag if matches => {
            Some(build_not_modified_response(None))
        }
        Mock304Behavior::Mismatched if matches => {
            Some(build_not_modified_response(Some(TEST_MISMATCHED_ETAG)))
        }
        Mock304Behavior::Unsolicited => Some(build_not_modified_response(Some(etag))),
        _ => None,
    }
}

/// Builds a conditional GET response with a strong ETag.
pub fn build_etag_response(headers: &HeaderMap, etag: &str, body: &impl Serialize) -> Response {
    let if_none_match = headers
        .get(TEST_HEADER_IF_NONE_MATCH)
        .and_then(|value| value.to_str().ok());
    if if_none_match == Some(etag) {
        return build_not_modified_response(Some(etag));
    }
    let mut response = Json(body).into_response();
    response
        .headers_mut()
        .insert(ETAG_HEADER, HeaderValue::from_str(etag).unwrap());
    response
}

fn build_raw_json_response(etag: Option<&str>, body: &str) -> Response {
    let mut response =
        ([(header::CONTENT_TYPE, HTTP_ACCEPT_JSON)], body.to_owned()).into_response();
    if let Some(etag) = etag {
        response
            .headers_mut()
            .insert(ETAG_HEADER, HeaderValue::from_str(etag).unwrap());
    }
    response
}

/// Raw Otti JSON fixture bodies served with their strong ETags.
struct RawOttiFixtures {
    graph: String,
    changes: String,
    graph_etag: String,
    changes_etag: String,
}

async fn handle_raw_graph_fixture(State(state): State<Arc<RawOttiFixtures>>) -> Response {
    build_raw_json_response(Some(&state.graph_etag), &state.graph)
}

async fn handle_raw_changes_fixture(State(state): State<Arc<RawOttiFixtures>>) -> Response {
    build_raw_json_response(Some(&state.changes_etag), &state.changes)
}

/// Builds a mock Otti router serving raw fixture JSON files with strong ETags.
pub fn build_raw_otti_fixture_router(
    graph_fixture_path: &str,
    graph_etag: &str,
    changes_fixture_path: &str,
    changes_etag: &str,
) -> Router {
    let state = Arc::new(RawOttiFixtures {
        graph: read_fixture_file(graph_fixture_path),
        changes: read_fixture_file(changes_fixture_path),
        graph_etag: graph_etag.to_owned(),
        changes_etag: changes_etag.to_owned(),
    });
    Router::new()
        .route(OTTI_GRAPH_PATH, get(handle_raw_graph_fixture))
        .route(OTTI_CHANGES_PATH, get(handle_raw_changes_fixture))
        .with_state(state)
}

/// Builds an error response that reflects the request Authorization header.
pub fn build_reflected_failure_response(
    status: StatusCode,
    source: &str,
    headers: &HeaderMap,
) -> Response {
    let authorization = get_authorization(headers);
    build_problem_response(ProblemResponse {
        problem_type: TEST_PROBLEM_TYPE,
        title: format!(
            "{TEST_REFLECTED_FAILURE_TITLE_PREFIX}{source}{TEST_REFLECTED_FAILURE_TITLE_SOURCE_SUFFIX}{authorization}{TEST_CLOSING_PARENTHESIS}"
        ),
        status: status.as_u16(),
        detail: format!("{TEST_REFLECTED_FAILURE_DETAIL_PREFIX}{authorization}"),
        code: TEST_PROBLEM_CODE_INTERNAL,
    })
}

/// Handles the mock graph endpoint.
pub async fn handle_mock_graph(State(state): State<Arc<MockOtti>>, headers: HeaderMap) -> Response {
    state.wait_for_gate().await;
    if let Some(response) = check_authorization(&headers, &state) {
        return response;
    }
    if state.fail_graph.load(Ordering::SeqCst) {
        return build_reflected_failure_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            TEST_PROBLEM_SOURCE_GRAPH,
            &headers,
        );
    }
    let behavior = *state.graph_304_behavior.lock().unwrap();
    let if_none_match = headers
        .get(TEST_HEADER_IF_NONE_MATCH)
        .and_then(|value| value.to_str().ok());
    if let Some(response) = build_behavior_304_response(behavior, if_none_match, &state.graph_etag)
    {
        if if_none_match == Some(state.graph_etag.as_str()) {
            state.graph_304.fetch_add(1, Ordering::SeqCst);
        }
        return response;
    }
    build_etag_response(&headers, &state.graph_etag, &state.graph)
}

/// Handles the mock changes endpoint.
pub async fn handle_mock_changes(
    State(state): State<Arc<MockOtti>>,
    headers: HeaderMap,
) -> Response {
    if let Some(response) = check_authorization(&headers, &state) {
        return response;
    }
    if state.fail_changes.load(Ordering::SeqCst) {
        return build_reflected_failure_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            TEST_PROBLEM_SOURCE_CHANGES,
            &headers,
        );
    }
    let (etag, changes) = {
        let guard = state.changes.lock().unwrap();
        (guard.0.clone(), guard.1.clone())
    };
    let behavior = *state.changes_304_behavior.lock().unwrap();
    let if_none_match = headers
        .get(TEST_HEADER_IF_NONE_MATCH)
        .and_then(|value| value.to_str().ok());
    if let Some(response) = build_behavior_304_response(behavior, if_none_match, &etag) {
        if if_none_match == Some(etag.as_str()) {
            state.changes_304.fetch_add(1, Ordering::SeqCst);
        }
        return response;
    }
    build_etag_response(&headers, &etag, &changes)
}

/// Handles a problem response that reflects the request Authorization header.
pub async fn handle_reflected_problem(headers: HeaderMap) -> Response {
    let authorization = get_authorization(&headers);
    build_problem_response(ProblemResponse {
        problem_type: TEST_PROBLEM_TYPE,
        title: format!("{TEST_REFLECTED_UNAUTHORIZED_TITLE_PREFIX}{authorization}"),
        status: StatusCode::UNAUTHORIZED.as_u16(),
        detail: format!("{TEST_REFLECTED_UNAUTHORIZED_DETAIL_PREFIX}{authorization}"),
        code: TEST_PROBLEM_CODE_UNAUTHORIZED,
    })
}

/// Handles a graph response carrying two `ETag` header fields.
pub async fn handle_duplicate_etag() -> Response {
    let mut response = Json(build_wire_graph()).into_response();
    response
        .headers_mut()
        .append(ETAG_HEADER, HeaderValue::from_str(TEST_GRAPH_ETAG).unwrap());
    response
        .headers_mut()
        .append(ETAG_HEADER, HeaderValue::from_str(TEST_GRAPH_ETAG).unwrap());
    response
}

/// Handles a graph response carrying a strong ETag with UTF-8 obs-text bytes.
pub async fn handle_utf8_etag() -> Response {
    let mut response = Json(build_wire_graph()).into_response();
    response.headers_mut().insert(
        ETAG_HEADER,
        HeaderValue::from_bytes(TEST_UTF8_ETAG.as_bytes()).unwrap(),
    );
    response
}

/// Handles a raw text response that reflects the request Authorization header.
pub async fn handle_reflected_text(headers: HeaderMap) -> Response {
    let authorization = get_authorization(&headers);
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        format!("{TEST_REFLECTED_TEXT_PREFIX}{authorization}"),
    )
        .into_response()
}

/// Returns an error body whose token straddles the snippet truncation boundary.
pub async fn handle_boundary_token_error(headers: HeaderMap) -> Response {
    let authorization = get_authorization(&headers);
    let visible_token_chars = TEST_BOUNDARY_TOKEN.len() / 2;
    let padding_length = ERROR_SNIPPET_MAX_CHARS
        .saturating_sub(BEARER_PREFIX.len())
        .saturating_sub(visible_token_chars);
    let padding = TEST_BOUNDARY_PADDING.repeat(padding_length);
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        [padding.as_str(), authorization.as_str()].concat(),
    )
        .into_response()
}

/// One sample in a Prometheus `GET /api/v1/query` instant vector result
/// (`data.result[]`: metric labels and `[timestamp, "sample value"]`).
#[derive(Serialize)]
struct PrometheusSample {
    metric: BTreeMap<String, String>,
    value: (u64, &'static str),
}

/// Prometheus query response payload; `result_type` serializes as the API's
/// `data.resultType`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PrometheusResponseData {
    result_type: &'static str,
    result: Vec<PrometheusSample>,
}

/// Response envelope of Prometheus `GET /api/v1/query` (`status`, `data`).
#[derive(Serialize)]
struct PrometheusResponse {
    status: &'static str,
    data: PrometheusResponseData,
}

fn build_prometheus_sample(labels: &[(&str, &str)], value: &'static str) -> PrometheusSample {
    let metric = labels
        .iter()
        .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
        .collect();
    PrometheusSample {
        metric,
        value: (TEST_SAMPLE_TIMESTAMP, value),
    }
}

/// One Prometheus query answered with raw JSON fixture text.
struct RawQueryFixture {
    query: String,
    body: String,
}

/// Shared mock Prometheus server state.
#[derive(Default)]
pub struct MockPrometheus {
    /// Makes every Prometheus query fail.
    pub fail: AtomicBool,
    raw_query_fixture: Mutex<Option<RawQueryFixture>>,
}

impl MockPrometheus {
    /// Builds the mock Prometheus router.
    pub fn build_router(self: &Arc<Self>) -> Router {
        Router::new()
            .route(PROMETHEUS_QUERY_PATH, get(handle_mock_query))
            .with_state(self.clone())
    }

    /// Answers one Prometheus query with the raw JSON body of a fixture file.
    pub fn serve_raw_query_fixture(&self, query: &str, fixture_path: &str) {
        *self.raw_query_fixture.lock().unwrap() = Some(RawQueryFixture {
            query: query.to_owned(),
            body: read_fixture_file(fixture_path),
        });
    }
}

/// Handles one Prometheus query request.
pub async fn handle_mock_query(
    State(state): State<Arc<MockPrometheus>>,
    Query(parameters): Query<HashMap<String, String>>,
) -> Response {
    if state.fail.load(Ordering::SeqCst) {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    let query = parameters
        .get(PROMETHEUS_QUERY_PARAM)
        .map(String::as_str)
        .unwrap_or("");
    {
        let raw_query_fixture = state.raw_query_fixture.lock().unwrap();
        if let Some(fixture) = raw_query_fixture
            .as_ref()
            .filter(|fixture| fixture.query == query)
        {
            return build_raw_json_response(None, &fixture.body);
        }
    }
    let result = match query {
        PROMETHEUS_QUERY_CONTAINER_RUNNING => vec![
            build_prometheus_sample(
                &[
                    (PROMETHEUS_LABEL_HOST, TEST_HOST_ID),
                    (PROMETHEUS_LABEL_NAME, TEST_WEB_CONTAINER_NAME),
                ],
                TEST_PROMETHEUS_VALUE_ONE,
            ),
            // An extra sample with no Otti node: graceful warning, not a crash.
            build_prometheus_sample(
                &[
                    (PROMETHEUS_LABEL_HOST, TEST_HOST_ID),
                    (PROMETHEUS_LABEL_NAME, TEST_GHOST_CONTAINER_NAME),
                ],
                TEST_PROMETHEUS_VALUE_ONE,
            ),
        ],
        PROMETHEUS_QUERY_CONTAINER_MISSING
        | PROMETHEUS_QUERY_CONTAINER_UNHEALTHY
        | PROMETHEUS_QUERY_HOST_MISSING => Vec::new(),
        PROMETHEUS_QUERY_HOST_LAST_SEEN => vec![build_prometheus_sample(
            &[(PROMETHEUS_LABEL_HOST, TEST_HOST_ID)],
            TEST_PROMETHEUS_VALUE_ONE,
        )],
        PROMETHEUS_QUERY_PROBE_SUCCESS => vec![build_prometheus_sample(
            &[
                (PROMETHEUS_LABEL_KIND, PROMETHEUS_LABEL_KIND_EXTERNAL),
                (PROMETHEUS_LABEL_ROUTE, TEST_ROUTE_ID),
                (PROMETHEUS_LABEL_SERVICE, TEST_WEB_PROBE_IDENTIFIER),
            ],
            TEST_PROMETHEUS_VALUE_ONE,
        )],
        PROMETHEUS_QUERY_PROBE_LATENCY => vec![build_prometheus_sample(
            &[
                (PROMETHEUS_LABEL_KIND, PROMETHEUS_LABEL_KIND_EXTERNAL),
                (PROMETHEUS_LABEL_ROUTE, TEST_ROUTE_ID),
                (PROMETHEUS_LABEL_SERVICE, TEST_WEB_PROBE_IDENTIFIER),
            ],
            TEST_SAMPLE_LATENCY_SECONDS,
        )],
        _ => Vec::new(),
    };
    Json(PrometheusResponse {
        status: PROMETHEUS_RESPONSE_SUCCESS,
        data: PrometheusResponseData {
            result_type: TEST_PROMETHEUS_RESULT_TYPE_VECTOR,
            result,
        },
    })
    .into_response()
}

/// Builds the duplicate-identity fixture wire graph.
pub fn build_duplicate_wire_graph() -> WireGraph {
    WireGraph {
        revision: TEST_DUPLICATE_REVISION.to_owned(),
        nodes: vec![
            Node {
                id: TEST_DUPLICATE_HOST_INTERNAL_A.to_owned(),
                public_id: TEST_DUPLICATE_HOST_ID.to_owned(),
                aliases: vec![TEST_DUPLICATE_SHARED_ALIAS.to_owned()],
                kind: NODE_KIND_MACHINE.to_owned(),
                state: NodeState::Alive,
                reporter: Some(TEST_DUPLICATE_REPORTER_A.to_owned()),
                metadata: BTreeMap::new(),
            },
            Node {
                id: TEST_DUPLICATE_HOST_INTERNAL_B.to_owned(),
                public_id: TEST_DUPLICATE_HOST_ID.to_owned(),
                aliases: vec![TEST_DUPLICATE_SHARED_ALIAS.to_owned()],
                kind: NODE_KIND_MACHINE.to_owned(),
                state: NodeState::Alive,
                reporter: Some(TEST_DUPLICATE_REPORTER_B.to_owned()),
                metadata: BTreeMap::new(),
            },
            Node {
                id: TEST_DUPLICATE_CHILD_INTERNAL_A.to_owned(),
                public_id: TEST_DUPLICATE_CHILD_ID_A.to_owned(),
                aliases: Vec::new(),
                kind: NODE_KIND_SERVICE.to_owned(),
                state: NodeState::Alive,
                reporter: None,
                metadata: BTreeMap::new(),
            },
            Node {
                id: TEST_DUPLICATE_CHILD_INTERNAL_B.to_owned(),
                public_id: TEST_DUPLICATE_CHILD_ID_B.to_owned(),
                aliases: Vec::new(),
                kind: NODE_KIND_SERVICE.to_owned(),
                state: NodeState::Alive,
                reporter: None,
                metadata: BTreeMap::new(),
            },
        ],
        edges: vec![
            Edge {
                from: TEST_DUPLICATE_HOST_INTERNAL_A.to_owned(),
                to: TEST_DUPLICATE_CHILD_INTERNAL_A.to_owned(),
                kind: EdgeKind::Hosts,
                note: None,
            },
            Edge {
                from: TEST_DUPLICATE_HOST_INTERNAL_B.to_owned(),
                to: TEST_DUPLICATE_CHILD_INTERNAL_B.to_owned(),
                kind: EdgeKind::Hosts,
                note: None,
            },
        ],
        violations: Vec::new(),
    }
}

/// Builds the duplicate-identity fixture changes.
pub fn build_duplicate_changes() -> Vec<Change> {
    vec![
        build_change(
            TEST_DUPLICATE_CHANGE_A,
            TEST_DUPLICATE_CHANGE_INTENT_A,
            TEST_DUPLICATE_HOST_ID,
            TEST_DUPLICATE_HOST_INTERNAL_A,
            TEST_CHANGE_OPENED_AT,
            TEST_CHANGE_EXPIRES_AT,
        ),
        build_change(
            TEST_DUPLICATE_CHANGE_B,
            TEST_DUPLICATE_CHANGE_INTENT_B,
            TEST_DUPLICATE_HOST_ID,
            TEST_DUPLICATE_HOST_INTERNAL_B,
            TEST_CHANGE_OPENED_AT,
            TEST_CHANGE_EXPIRES_AT,
        ),
    ]
}
