use std::sync::Arc;
use std::time::Duration;

use axum::http::header;
use axum::http::{HeaderMap, StatusCode};
use otti_dashboard::constant::{
    ACCESS_MFA, ALLOW_HEADER_GET_HEAD, CACHE_CONTROL_NO_CACHE, DEFAULT_GRAFANA_DASHBOARD,
    DEFAULT_ROUTE_PATH, EDGE_KIND_ROUTES_TO, EDGE_KIND_RUNS_ON, HEALTHZ_PATH, NODE_STATE_ALIVE,
    PATH_SEPARATOR, READYZ_PATH, REDACTION_PLACEHOLDER, RESPONSE_BODY_OK, ROUTE_PATH_API_CHANGES,
    ROUTE_PATH_API_GRAPH, ROUTE_PATH_API_STATUS, ROUTE_PATH_INDEX, SECURITY_HEADERS, STATIC_ASSETS,
    URL_HTTPS_PREFIX, URL_HTTP_PREFIX, WARNING_OBSERVABILITY_REFRESH_FAILED_PREFIX,
};
use otti_dashboard::live::Settings;
use otti_dashboard::otti::{OttiClient, Settings as OttiSettings};
use otti_dashboard::server;
use serde_json::Value;

use crate::common::constant::*;
use crate::common::{
    bind_test_listener, build_change, build_duplicate_changes, build_duplicate_wire_graph,
    build_text_client, build_wire_changes, get_json, get_text, wait_for_ready, Mock304Behavior,
    MockOtti, MockPrometheus,
};

struct RunningServer {
    base_url: String,
    http: reqwest::Client,
    tasks: Vec<tokio::task::JoinHandle<()>>,
}

impl RunningServer {
    async fn start(token: &str, otti: Arc<MockOtti>, prometheus: Arc<MockPrometheus>) -> Self {
        let (otti_listener, otti_address) = bind_test_listener().await;
        let otti_app = otti.build_router();
        let otti_task = tokio::spawn(async move {
            axum::serve(otti_listener, otti_app).await.unwrap();
        });
        let (prometheus_listener, prometheus_address) = bind_test_listener().await;
        let prometheus_app = prometheus.build_router();
        let prometheus_task = tokio::spawn(async move {
            axum::serve(prometheus_listener, prometheus_app)
                .await
                .unwrap();
        });
        let live_settings = Settings {
            refresh_seconds: TEST_REFRESH_SECONDS_FAST,
            prometheus_url: format!("{URL_HTTP_PREFIX}{prometheus_address}"),
            grafana_url: Some(TEST_GRAFANA_URL.to_owned()),
            grafana_dashboard: DEFAULT_GRAFANA_DASHBOARD.to_owned(),
        };
        let client = Arc::new(
            OttiClient::build_client(&OttiSettings {
                base_url: Some(format!("{URL_HTTP_PREFIX}{otti_address}")),
                read_token: Some(token.to_owned()),
            })
            .unwrap(),
        );
        let state = server::build_state(client, live_settings).unwrap();
        let (listener, address) = bind_test_listener().await;
        let server_task = tokio::spawn(async move {
            server::serve_with_state(state, listener).await.unwrap();
        });
        Self {
            base_url: format!("{URL_HTTP_PREFIX}{address}"),
            http: build_text_client(),
            tasks: vec![otti_task, prometheus_task, server_task],
        }
    }

    fn build_url(&self, path: &str) -> String {
        format!("{}{path}", self.base_url)
    }

    fn abort(&self) {
        for task in &self.tasks {
            task.abort();
        }
    }
}

async fn wait_for_json(
    http: &reqwest::Client,
    url: &str,
    mut predicate: impl FnMut(&Value) -> bool,
) -> Value {
    for _ in 0..TEST_WAIT_ATTEMPTS {
        let (status, value) = get_json(http, url).await;
        assert_eq!(status, StatusCode::OK);
        if predicate(&value) {
            return value;
        }
        tokio::time::sleep(Duration::from_millis(TEST_POLL_INTERVAL_MILLIS)).await;
    }
    panic!("condition not met for {url}");
}

fn build_primary_mock() -> Arc<MockOtti> {
    let mock = MockOtti::build(TEST_BASIC_TOKEN);
    mock.open_gate();
    mock
}

async fn start_primary_server() -> RunningServer {
    let otti = build_primary_mock();
    let prometheus = Arc::new(MockPrometheus::default());
    RunningServer::start(TEST_BASIC_TOKEN, otti, prometheus).await
}

async fn start_duplicate_server() -> RunningServer {
    let mock = MockOtti::build_with_data(
        TEST_DUPLICATE_TOKEN,
        build_duplicate_wire_graph(),
        TEST_GRAPH_ETAG,
        TEST_CHANGES_ETAG,
        build_duplicate_changes(),
    );
    mock.open_gate();
    let prometheus = Arc::new(MockPrometheus::default());
    RunningServer::start(TEST_DUPLICATE_TOKEN, mock, prometheus).await
}

#[tokio::test]
async fn check_health_and_readiness_transition() {
    let mock_otti = MockOtti::build(TEST_BASIC_TOKEN);
    let prometheus = Arc::new(MockPrometheus::default());
    let running = RunningServer::start(TEST_BASIC_TOKEN, mock_otti.clone(), prometheus).await;

    let (status, body) = get_text(&running.http, &running.build_url(HEALTHZ_PATH)).await;
    assert_eq!((status, body.as_str()), (StatusCode::OK, RESPONSE_BODY_OK));
    let (status, _) = get_text(&running.http, &running.build_url(READYZ_PATH)).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);

    mock_otti.open_gate();
    assert!(
        wait_for_ready(&running.http, &running.base_url).await,
        "server did not become ready"
    );
    let (status, body) = get_text(&running.http, &running.build_url(READYZ_PATH)).await;
    assert_eq!((status, body.as_str()), (StatusCode::OK, RESPONSE_BODY_OK));
    running.abort();
}

#[tokio::test]
async fn check_graph_translation_changes_and_blast_api() {
    let running = start_primary_server().await;
    assert!(wait_for_ready(&running.http, &running.base_url).await);

    let (status, graph) = get_json(&running.http, &running.build_url(ROUTE_PATH_API_GRAPH)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(graph[TEST_JSON_FIELD_REVISION], TEST_GRAPH_REVISION);
    assert_eq!(
        graph[TEST_JSON_FIELD_VIOLATIONS][0][TEST_JSON_FIELD_RULE],
        TEST_VIOLATION_RULE
    );
    assert_eq!(
        graph[TEST_JSON_FIELD_VIOLATIONS][0][TEST_JSON_FIELD_NODE],
        TEST_WEB_ID
    );
    let runs: Vec<_> = graph[TEST_JSON_FIELD_EDGES]
        .as_array()
        .unwrap()
        .iter()
        .filter(|edge| edge[TEST_JSON_FIELD_KIND] == EDGE_KIND_RUNS_ON)
        .collect();
    assert!(runs.iter().any(|edge| {
        edge[TEST_JSON_FIELD_FROM] == TEST_VM_ID && edge[TEST_JSON_FIELD_TO] == TEST_HOST_ID
    }));
    assert!(runs.iter().any(|edge| {
        edge[TEST_JSON_FIELD_FROM] == TEST_WEB_ID && edge[TEST_JSON_FIELD_TO] == TEST_HOST_ID
    }));
    assert!(graph[TEST_JSON_FIELD_EDGES]
        .as_array()
        .unwrap()
        .iter()
        .any(|edge| edge[TEST_JSON_FIELD_KIND] == EDGE_KIND_ROUTES_TO
            && edge[TEST_JSON_FIELD_FROM] == TEST_ROUTE_ID
            && edge[TEST_JSON_FIELD_TO] == TEST_WEB_ID));

    let web_node = graph[TEST_JSON_FIELD_NODES]
        .as_array()
        .unwrap()
        .iter()
        .find(|node| node[TEST_JSON_FIELD_ID] == TEST_WEB_ID)
        .expect("web node");
    assert_eq!(web_node[TEST_JSON_FIELD_INTERNAL_ID], TEST_WEB_INTERNAL_ID);
    assert_eq!(
        web_node[TEST_JSON_FIELD_HOST_INTERNAL_ID],
        TEST_HOST_INTERNAL_ID
    );
    assert_eq!(
        graph[TEST_JSON_FIELD_EDGES]
            .as_array()
            .unwrap()
            .iter()
            .find(|edge| edge[TEST_JSON_FIELD_KIND] == EDGE_KIND_ROUTES_TO
                && edge[TEST_JSON_FIELD_FROM_INTERNAL_ID] == TEST_ROUTE_INTERNAL_ID
                && edge[TEST_JSON_FIELD_TO_INTERNAL_ID] == TEST_WEB_INTERNAL_ID)
            .map(|edge| {
                (
                    edge[TEST_JSON_FIELD_FROM].as_str(),
                    edge[TEST_JSON_FIELD_TO].as_str(),
                )
            }),
        Some((Some(TEST_ROUTE_ID), Some(TEST_WEB_ID)))
    );

    let (status, changes) =
        get_json(&running.http, &running.build_url(ROUTE_PATH_API_CHANGES)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(changes[TEST_JSON_FIELD_REVISION], TEST_CHANGES_REVISION);
    assert_eq!(
        changes[TEST_JSON_FIELD_CHANGES][0][TEST_JSON_FIELD_ID],
        TEST_CHANGE_ID
    );
    assert_eq!(
        changes[TEST_JSON_FIELD_CHANGES][0][TEST_JSON_FIELD_NODES][0],
        TEST_WEB_ID
    );
    assert_eq!(
        changes[TEST_JSON_FIELD_CHANGES][0][TEST_JSON_FIELD_TOUCHES][0]
            [TEST_JSON_FIELD_INTERNAL_ID],
        TEST_WEB_INTERNAL_ID
    );
    assert_eq!(
        changes[TEST_JSON_FIELD_CHANGES][0][TEST_JSON_FIELD_INTERNAL_NODE_IDS][0],
        TEST_WEB_INTERNAL_ID
    );
    let web_changes_url = running.build_url(&format!(
        "{ROUTE_PATH_API_CHANGES}{TEST_CHANGES_NODE_QUERY_PREFIX}{TEST_WEB_ID}"
    ));
    let (_, filtered_changes) = get_json(&running.http, &web_changes_url).await;
    assert_eq!(
        filtered_changes[TEST_JSON_FIELD_CHANGES]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let vm_changes_url = running.build_url(&format!(
        "{ROUTE_PATH_API_CHANGES}{TEST_CHANGES_NODE_QUERY_PREFIX}{TEST_VM_ID}"
    ));
    let (_, no_changes) = get_json(&running.http, &vm_changes_url).await;
    assert_eq!(
        no_changes[TEST_JSON_FIELD_CHANGES]
            .as_array()
            .unwrap()
            .len(),
        0
    );

    let web_blast_url = running.build_url(&format!(
        "{TEST_API_BLAST_PREFIX}{PATH_SEPARATOR}{TEST_WEB_ID}"
    ));
    let (status, blast) = get_json(&running.http, &web_blast_url).await;
    assert_eq!(status, StatusCode::OK);
    let affected: Vec<&str> = blast[TEST_JSON_FIELD_AFFECTED]
        .as_array()
        .unwrap()
        .iter()
        .map(|affected| affected[TEST_JSON_FIELD_ID].as_str().unwrap())
        .collect();
    assert!(affected.contains(&TEST_ROUTE_ID), "{affected:?}");
    assert_eq!(blast[TEST_JSON_FIELD_CHANGES].as_array().unwrap().len(), 1);
    let host_blast_url = running.build_url(&format!(
        "{TEST_API_BLAST_PREFIX}{PATH_SEPARATOR}{TEST_HOST_ID}"
    ));
    let (_, host_blast) = get_json(&running.http, &host_blast_url).await;
    let host_affected: Vec<&str> = host_blast[TEST_JSON_FIELD_AFFECTED]
        .as_array()
        .unwrap()
        .iter()
        .map(|affected| affected[TEST_JSON_FIELD_ID].as_str().unwrap())
        .collect();
    assert!(host_affected.contains(&TEST_VM_ID));
    assert!(host_affected.contains(&TEST_WEB_ID));
    let unknown_blast_url = running.build_url(&format!(
        "{TEST_API_BLAST_PREFIX}{PATH_SEPARATOR}{TEST_UNKNOWN_NODE_ID}"
    ));
    let (status, _) = get_json(&running.http, &unknown_blast_url).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    running.abort();
}

fn assert_security_headers(headers: &HeaderMap) {
    for (name, value) in SECURITY_HEADERS {
        assert_eq!(
            headers.get(name).unwrap().to_str().unwrap(),
            value,
            "security header {name}"
        );
    }
}

#[tokio::test]
async fn serve_every_registered_static_asset() {
    let running = start_primary_server().await;
    assert!(wait_for_ready(&running.http, &running.base_url).await);
    for asset in STATIC_ASSETS {
        let response = running
            .http
            .get(running.build_url(asset.path))
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK, "{}", asset.path);
        assert_eq!(
            response
                .headers()
                .get(header::CONTENT_TYPE)
                .unwrap()
                .to_str()
                .unwrap(),
            asset.content_type,
            "{}",
            asset.path
        );
        assert_eq!(
            response
                .headers()
                .get(header::CACHE_CONTROL)
                .unwrap()
                .to_str()
                .unwrap(),
            CACHE_CONTROL_NO_CACHE,
            "{}",
            asset.path
        );
        assert_security_headers(response.headers());
        assert_eq!(response.text().await.unwrap(), asset.body, "{}", asset.path);
    }
    running.abort();
}

#[tokio::test]
async fn enforce_static_asset_not_found_and_method_not_allowed() {
    let running = start_primary_server().await;
    assert!(wait_for_ready(&running.http, &running.base_url).await);
    let unknown_url = running.build_url(TEST_UNKNOWN_ASSET_PATH);
    for response in [
        running.http.get(&unknown_url).send().await.unwrap(),
        running.http.post(&unknown_url).send().await.unwrap(),
    ] {
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        assert_security_headers(response.headers());
    }

    let known_asset = STATIC_ASSETS
        .iter()
        .find(|asset| asset.path != ROUTE_PATH_INDEX)
        .unwrap();
    let known_url = running.build_url(known_asset.path);
    let response = running.http.head(&known_url).send().await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let response = running.http.post(&known_url).send().await.unwrap();
    assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(
        response
            .headers()
            .get(header::ALLOW)
            .unwrap()
            .to_str()
            .unwrap(),
        ALLOW_HEADER_GET_HEAD
    );
    assert_security_headers(response.headers());
    running.abort();
}

#[tokio::test]
async fn check_removed_endpoints_return_not_found() {
    let running = start_primary_server().await;
    assert!(wait_for_ready(&running.http, &running.base_url).await);
    for path in [TEST_REMOVED_ANNOTATIONS_PATH, TEST_REMOVED_MODEL_PATH] {
        let (status, _) = get_text(&running.http, &running.build_url(path)).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{path}");
    }
    running.abort();
}

#[tokio::test]
async fn check_changes_revision_updates_independently_and_recovers() {
    let otti = build_primary_mock();
    let prometheus = Arc::new(MockPrometheus::default());
    let running = RunningServer::start(TEST_BASIC_TOKEN, otti.clone(), prometheus).await;
    assert!(wait_for_ready(&running.http, &running.base_url).await);

    let mut second_changes = build_wire_changes();
    second_changes.push(build_change(
        TEST_CHANGE_ID_SECOND,
        TEST_CHANGE_INTENT_SECOND,
        TEST_CHANGE_TOUCH_TEXT_SECOND,
        TEST_VM_INTERNAL_ID,
        TEST_CHANGE_SECOND_OPENED_AT,
        TEST_CHANGE_SECOND_EXPIRES_AT,
    ));
    otti.update_changes(TEST_CHANGES_ETAG_SECOND, second_changes);
    let changes_url = running.build_url(ROUTE_PATH_API_CHANGES);
    let changes = wait_for_json(&running.http, &changes_url, |value| {
        value[TEST_JSON_FIELD_REVISION] == TEST_CHANGES_REVISION_SECOND
    })
    .await;
    assert_eq!(
        changes[TEST_JSON_FIELD_CHANGES].as_array().unwrap().len(),
        2
    );
    let graph_url = running.build_url(ROUTE_PATH_API_GRAPH);
    let (_, graph) = get_json(&running.http, &graph_url).await;
    assert_eq!(graph[TEST_JSON_FIELD_REVISION], TEST_GRAPH_REVISION);
    assert!(graph[TEST_JSON_FIELD_ERROR].is_null());

    otti.fail_changes
        .store(true, std::sync::atomic::Ordering::SeqCst);
    let changes = wait_for_json(&running.http, &changes_url, |value| {
        value[TEST_JSON_FIELD_ERROR].is_string()
    })
    .await;
    let error = changes[TEST_JSON_FIELD_ERROR].as_str().unwrap();
    assert!(error.contains("500"), "{error}");
    assert!(!error.contains(TEST_BASIC_TOKEN), "token leaked: {error}");
    assert!(error.contains(REDACTION_PLACEHOLDER), "{error}");
    assert_eq!(
        changes[TEST_JSON_FIELD_REVISION],
        TEST_CHANGES_REVISION_SECOND
    );
    assert_eq!(
        changes[TEST_JSON_FIELD_CHANGES].as_array().unwrap().len(),
        2
    );
    let (_, graph) = get_json(&running.http, &graph_url).await;
    assert_eq!(graph[TEST_JSON_FIELD_REVISION], TEST_GRAPH_REVISION);
    assert!(graph[TEST_JSON_FIELD_ERROR].is_null());
    let (status, body) = get_text(&running.http, &running.build_url(READYZ_PATH)).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert!(body.contains("changes:"), "{body}");
    assert!(!body.contains(TEST_BASIC_TOKEN), "token leaked: {body}");

    otti.fail_changes
        .store(false, std::sync::atomic::Ordering::SeqCst);
    assert!(
        wait_for_ready(&running.http, &running.base_url).await,
        "changes-only failure did not recover"
    );
    let (_, changes) = get_json(&running.http, &changes_url).await;
    assert!(changes[TEST_JSON_FIELD_ERROR].is_null());
    assert_eq!(
        changes[TEST_JSON_FIELD_REVISION],
        TEST_CHANGES_REVISION_SECOND
    );
    assert_eq!(
        changes[TEST_JSON_FIELD_CHANGES].as_array().unwrap().len(),
        2
    );
    running.abort();
}

#[tokio::test]
async fn check_live_status_and_observability_failure_fallback() {
    let prometheus = Arc::new(MockPrometheus::default());
    let otti = build_primary_mock();
    let running = RunningServer::start(TEST_BASIC_TOKEN, otti, prometheus.clone()).await;
    assert!(wait_for_ready(&running.http, &running.base_url).await);

    let status_url = running.build_url(ROUTE_PATH_API_STATUS);
    let status_json = wait_for_json(&running.http, &status_url, |value| {
        value[TEST_JSON_FIELD_SERVICES]
            .as_array()
            .is_some_and(|list| list.len() >= 2)
    })
    .await;
    let services = status_json[TEST_JSON_FIELD_SERVICES].as_array().unwrap();
    let web = services
        .iter()
        .find(|service| service[TEST_JSON_FIELD_ID] == TEST_WEB_ID)
        .expect("web tile");
    assert_eq!(web[TEST_JSON_FIELD_ID], TEST_WEB_ID);
    assert_eq!(web[TEST_JSON_FIELD_INTERNAL_ID], TEST_WEB_INTERNAL_ID);
    assert_eq!(web[TEST_JSON_FIELD_STATUS], "up");
    assert_eq!(
        web[TEST_JSON_FIELD_CONTAINERS][0][TEST_JSON_FIELD_NAME],
        TEST_WEB_CONTAINER_NAME
    );
    assert_eq!(
        web[TEST_JSON_FIELD_CONTAINERS][0][TEST_JSON_FIELD_STATUS],
        "up"
    );
    let expected_external_url = format!("{URL_HTTPS_PREFIX}{TEST_ROUTE_ID}{DEFAULT_ROUTE_PATH}");
    assert_eq!(web[TEST_JSON_FIELD_EXTERNAL_URL], expected_external_url);
    assert_eq!(
        web[TEST_JSON_FIELD_EXTERNALS][0][TEST_JSON_FIELD_STATUS],
        "up"
    );
    assert_eq!(web[TEST_JSON_FIELD_ACCESS], ACCESS_MFA);
    let native = services
        .iter()
        .find(|service| service[TEST_JSON_FIELD_ID] == TEST_NATIVE_ID)
        .expect("native tile");
    assert_eq!(native[TEST_JSON_FIELD_STATUS], "up");
    assert_eq!(native[TEST_JSON_FIELD_INTERNAL_ID], TEST_NATIVE_INTERNAL_ID);
    let hosts = status_json[TEST_JSON_FIELD_HOSTS].as_array().unwrap();
    let host = hosts
        .iter()
        .find(|host| host[TEST_JSON_FIELD_ID] == TEST_HOST_ID)
        .unwrap();
    assert_eq!(host[TEST_JSON_FIELD_INTERNAL_ID], TEST_HOST_INTERNAL_ID);
    assert_eq!(host[TEST_JSON_FIELD_STATUS], "up");
    assert_eq!(host[TEST_JSON_FIELD_STATE], NODE_STATE_ALIVE);
    assert_eq!(
        status_json[TEST_JSON_FIELD_NODES][TEST_WEB_INTERNAL_ID],
        "up"
    );
    assert_eq!(
        status_json[TEST_JSON_FIELD_NODES][TEST_HOST_INTERNAL_ID],
        "up"
    );
    let warnings = status_json[TEST_JSON_FIELD_WARNINGS].as_array().unwrap();
    assert!(
        warnings.iter().any(|warning| warning
            .as_str()
            .unwrap()
            .contains(TEST_GHOST_CONTAINER_NAME)),
        "{warnings:?}"
    );

    prometheus
        .fail
        .store(true, std::sync::atomic::Ordering::SeqCst);
    let failed = wait_for_json(&running.http, &status_url, |value| {
        value.get(TEST_JSON_FIELD_OBSERVABILITY_ERROR).is_some()
    })
    .await;
    assert_eq!(
        failed[TEST_JSON_FIELD_SERVICES].as_array().unwrap().len(),
        services.len()
    );
    assert!(failed[TEST_JSON_FIELD_WARNINGS]
        .as_array()
        .unwrap()
        .iter()
        .any(|warning| warning
            .as_str()
            .unwrap()
            .contains(WARNING_OBSERVABILITY_REFRESH_FAILED_PREFIX)));
    let (status, body) = get_text(&running.http, &running.build_url(HEALTHZ_PATH)).await;
    assert_eq!((status, body.as_str()), (StatusCode::OK, RESPONSE_BODY_OK));
    let (status, body) = get_text(&running.http, &running.build_url(READYZ_PATH)).await;
    assert_eq!((status, body.as_str()), (StatusCode::OK, RESPONSE_BODY_OK));
    prometheus
        .fail
        .store(false, std::sync::atomic::Ordering::SeqCst);
    running.abort();
}

#[tokio::test]
async fn check_otti_graph_failure_keeps_last_good_and_fails_readiness() {
    let otti = build_primary_mock();
    let prometheus = Arc::new(MockPrometheus::default());
    let running = RunningServer::start(TEST_BASIC_TOKEN, otti.clone(), prometheus).await;
    assert!(wait_for_ready(&running.http, &running.base_url).await);

    otti.fail_graph
        .store(true, std::sync::atomic::Ordering::SeqCst);
    let graph_url = running.build_url(ROUTE_PATH_API_GRAPH);
    let value = wait_for_json(&running.http, &graph_url, |value| {
        value[TEST_JSON_FIELD_ERROR].is_string()
    })
    .await;
    let error = value[TEST_JSON_FIELD_ERROR].as_str().unwrap();
    assert!(error.contains("500"), "{error}");
    assert!(!error.contains(TEST_BASIC_TOKEN), "token leaked: {error}");
    assert!(error.contains(REDACTION_PLACEHOLDER), "{error}");
    assert_eq!(value[TEST_JSON_FIELD_NODES].as_array().unwrap().len(), 5);
    assert_eq!(value[TEST_JSON_FIELD_REVISION], TEST_GRAPH_REVISION);

    let (status, body) = get_text(&running.http, &running.build_url(HEALTHZ_PATH)).await;
    assert_eq!((status, body.as_str()), (StatusCode::OK, RESPONSE_BODY_OK));
    let (status, body) = get_text(&running.http, &running.build_url(READYZ_PATH)).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert!(!body.contains(TEST_BASIC_TOKEN), "token leaked: {body}");

    otti.fail_graph
        .store(false, std::sync::atomic::Ordering::SeqCst);
    assert!(
        wait_for_ready(&running.http, &running.base_url).await,
        "server did not recover after Otti came back"
    );
    running.abort();
}

#[tokio::test]
async fn reject_ambiguous_duplicate_identity_queries() {
    let running = start_duplicate_server().await;
    assert!(wait_for_ready(&running.http, &running.base_url).await);
    let candidates = serde_json::to_value([
        TEST_DUPLICATE_HOST_INTERNAL_A,
        TEST_DUPLICATE_HOST_INTERNAL_B,
    ])
    .unwrap();
    for ambiguous_id in [TEST_DUPLICATE_HOST_ID, TEST_DUPLICATE_SHARED_ALIAS] {
        let url = running.build_url(&format!(
            "{TEST_API_BLAST_PREFIX}{PATH_SEPARATOR}{ambiguous_id}"
        ));
        let (status, body) = get_json(&running.http, &url).await;
        assert_eq!(status, StatusCode::CONFLICT, "{ambiguous_id}");
        assert_eq!(
            body[TEST_JSON_FIELD_CANDIDATES], candidates,
            "{ambiguous_id}"
        );
    }
    let ambiguous_changes_url = running.build_url(&format!(
        "{ROUTE_PATH_API_CHANGES}{TEST_CHANGES_NODE_QUERY_PREFIX}{TEST_DUPLICATE_HOST_ID}"
    ));
    let (status, body) = get_json(&running.http, &ambiguous_changes_url).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body[TEST_JSON_FIELD_CANDIDATES], candidates);
    running.abort();
}

#[tokio::test]
async fn resolve_duplicate_identity_blast_by_internal_id() {
    let running = start_duplicate_server().await;
    assert!(wait_for_ready(&running.http, &running.base_url).await);

    let first_url = running.build_url(&format!(
        "{TEST_API_BLAST_PREFIX}{PATH_SEPARATOR}{}",
        TEST_DUPLICATE_HOST_INTERNAL_A
    ));
    let (status, first) = get_json(&running.http, &first_url).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        first[TEST_JSON_FIELD_INTERNAL_ID],
        TEST_DUPLICATE_HOST_INTERNAL_A
    );
    let first_affected: Vec<(&str, &str)> = first[TEST_JSON_FIELD_AFFECTED]
        .as_array()
        .unwrap()
        .iter()
        .map(|affected| {
            (
                affected[TEST_JSON_FIELD_ID].as_str().unwrap(),
                affected[TEST_JSON_FIELD_INTERNAL_ID].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        first_affected,
        vec![(TEST_DUPLICATE_CHILD_ID_A, TEST_DUPLICATE_CHILD_INTERNAL_A)]
    );
    assert_eq!(first[TEST_JSON_FIELD_CHANGES].as_array().unwrap().len(), 1);
    assert_eq!(
        first[TEST_JSON_FIELD_CHANGES][0][TEST_JSON_FIELD_ID],
        TEST_DUPLICATE_CHANGE_A
    );

    let second_url = running.build_url(&format!(
        "{TEST_API_BLAST_PREFIX}{PATH_SEPARATOR}{}",
        TEST_DUPLICATE_HOST_INTERNAL_B
    ));
    let (status, second) = get_json(&running.http, &second_url).await;
    assert_eq!(status, StatusCode::OK);
    let second_affected: Vec<(&str, &str)> = second[TEST_JSON_FIELD_AFFECTED]
        .as_array()
        .unwrap()
        .iter()
        .map(|affected| {
            (
                affected[TEST_JSON_FIELD_ID].as_str().unwrap(),
                affected[TEST_JSON_FIELD_INTERNAL_ID].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        second_affected,
        vec![(TEST_DUPLICATE_CHILD_ID_B, TEST_DUPLICATE_CHILD_INTERNAL_B)]
    );
    assert_eq!(second[TEST_JSON_FIELD_CHANGES].as_array().unwrap().len(), 1);
    assert_eq!(
        second[TEST_JSON_FIELD_CHANGES][0][TEST_JSON_FIELD_ID],
        TEST_DUPLICATE_CHANGE_B
    );
    running.abort();
}

#[tokio::test]
async fn resolve_duplicate_identity_changes_by_internal_id() {
    let running = start_duplicate_server().await;
    assert!(wait_for_ready(&running.http, &running.base_url).await);

    let first_url = running.build_url(&format!(
        "{ROUTE_PATH_API_CHANGES}{TEST_CHANGES_NODE_QUERY_PREFIX}{TEST_DUPLICATE_HOST_INTERNAL_A}"
    ));
    let (status, first) = get_json(&running.http, &first_url).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(first[TEST_JSON_FIELD_CHANGES].as_array().unwrap().len(), 1);
    assert_eq!(
        first[TEST_JSON_FIELD_CHANGES][0][TEST_JSON_FIELD_ID],
        TEST_DUPLICATE_CHANGE_A
    );
    assert_eq!(
        first[TEST_JSON_FIELD_CHANGES][0][TEST_JSON_FIELD_TOUCHES][0][TEST_JSON_FIELD_INTERNAL_ID],
        TEST_DUPLICATE_HOST_INTERNAL_A
    );
    let second_url = running.build_url(&format!(
        "{ROUTE_PATH_API_CHANGES}{TEST_CHANGES_NODE_QUERY_PREFIX}{TEST_DUPLICATE_HOST_INTERNAL_B}"
    ));
    let (status, second) = get_json(&running.http, &second_url).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(second[TEST_JSON_FIELD_CHANGES].as_array().unwrap().len(), 1);
    assert_eq!(
        second[TEST_JSON_FIELD_CHANGES][0][TEST_JSON_FIELD_ID],
        TEST_DUPLICATE_CHANGE_B
    );
    running.abort();
}

#[tokio::test]
async fn reject_unsolicited_initial_changes_304_without_loading_changes() {
    let otti = build_primary_mock();
    otti.set_changes_304_behavior(Mock304Behavior::Unsolicited);
    let prometheus = Arc::new(MockPrometheus::default());
    let running = RunningServer::start(TEST_BASIC_TOKEN, otti, prometheus).await;

    let changes_url = running.build_url(ROUTE_PATH_API_CHANGES);
    let changes = wait_for_json(&running.http, &changes_url, |value| {
        value[TEST_JSON_FIELD_ERROR].is_string()
    })
    .await;
    let error = changes[TEST_JSON_FIELD_ERROR].as_str().unwrap();
    assert!(error.contains("304"), "{error}");
    assert!(!error.contains(TEST_BASIC_TOKEN), "token leaked: {error}");
    assert!(changes[TEST_JSON_FIELD_CHANGES]
        .as_array()
        .unwrap()
        .is_empty());
    let (status, graph) = get_json(&running.http, &running.build_url(ROUTE_PATH_API_GRAPH)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(graph[TEST_JSON_FIELD_REVISION], TEST_GRAPH_REVISION);
    assert!(graph[TEST_JSON_FIELD_ERROR].is_null());
    let (status, body) = get_text(&running.http, &running.build_url(HEALTHZ_PATH)).await;
    assert_eq!((status, body.as_str()), (StatusCode::OK, RESPONSE_BODY_OK));
    let (status, _) = get_text(&running.http, &running.build_url(READYZ_PATH)).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    running.abort();
}

#[tokio::test]
async fn reject_unsolicited_initial_graph_304_without_loading_graph() {
    let otti = build_primary_mock();
    otti.set_graph_304_behavior(Mock304Behavior::Unsolicited);
    let prometheus = Arc::new(MockPrometheus::default());
    let running = RunningServer::start(TEST_BASIC_TOKEN, otti, prometheus).await;

    let graph_url = running.build_url(ROUTE_PATH_API_GRAPH);
    let graph = wait_for_json(&running.http, &graph_url, |value| {
        value[TEST_JSON_FIELD_ERROR]
            .as_str()
            .is_some_and(|error| error.contains("304"))
    })
    .await;
    let error = graph[TEST_JSON_FIELD_ERROR].as_str().unwrap();
    assert!(error.contains("304"), "{error}");
    assert!(!error.contains(TEST_BASIC_TOKEN), "token leaked: {error}");
    assert!(graph[TEST_JSON_FIELD_REVISION].is_null());
    assert!(graph[TEST_JSON_FIELD_NODES].as_array().unwrap().is_empty());
    let changes_url = running.build_url(ROUTE_PATH_API_CHANGES);
    let changes = wait_for_json(&running.http, &changes_url, |value| {
        value[TEST_JSON_FIELD_REVISION] == TEST_CHANGES_REVISION
    })
    .await;
    assert!(changes[TEST_JSON_FIELD_ERROR].is_null());
    let (status, _) = get_text(&running.http, &running.build_url(READYZ_PATH)).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    running.abort();
}

#[tokio::test]
async fn reject_mismatched_graph_304_and_preserve_last_good_graph() {
    let otti = build_primary_mock();
    let prometheus = Arc::new(MockPrometheus::default());
    let running = RunningServer::start(TEST_BASIC_TOKEN, otti.clone(), prometheus).await;
    assert!(wait_for_ready(&running.http, &running.base_url).await);
    let graph_url = running.build_url(ROUTE_PATH_API_GRAPH);
    let (_, before) = get_json(&running.http, &graph_url).await;
    assert_eq!(before[TEST_JSON_FIELD_REVISION], TEST_GRAPH_REVISION);

    otti.set_graph_304_behavior(Mock304Behavior::Mismatched);
    let during = wait_for_json(&running.http, &graph_url, |value| {
        value[TEST_JSON_FIELD_ERROR].is_string()
    })
    .await;
    let error = during[TEST_JSON_FIELD_ERROR].as_str().unwrap();
    assert!(error.contains("ETag"), "{error}");
    assert!(!error.contains(TEST_BASIC_TOKEN), "token leaked: {error}");
    assert_eq!(during[TEST_JSON_FIELD_REVISION], TEST_GRAPH_REVISION);
    assert_eq!(during[TEST_JSON_FIELD_NODES], before[TEST_JSON_FIELD_NODES]);
    assert_eq!(during[TEST_JSON_FIELD_EDGES], before[TEST_JSON_FIELD_EDGES]);
    let (status, _) = get_text(&running.http, &running.build_url(READYZ_PATH)).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);

    otti.set_graph_304_behavior(Mock304Behavior::Conditional);
    assert!(wait_for_ready(&running.http, &running.base_url).await);
    let (_, after) = get_json(&running.http, &graph_url).await;
    assert!(after[TEST_JSON_FIELD_ERROR].is_null());
    assert_eq!(after[TEST_JSON_FIELD_REVISION], TEST_GRAPH_REVISION);
    running.abort();
}

#[tokio::test]
async fn reject_mismatched_changes_304_and_preserve_last_good_changes() {
    let otti = build_primary_mock();
    let prometheus = Arc::new(MockPrometheus::default());
    let running = RunningServer::start(TEST_BASIC_TOKEN, otti.clone(), prometheus).await;
    assert!(wait_for_ready(&running.http, &running.base_url).await);

    let mut second_changes = build_wire_changes();
    second_changes.push(build_change(
        TEST_CHANGE_ID_SECOND,
        TEST_CHANGE_INTENT_SECOND,
        TEST_CHANGE_TOUCH_TEXT_SECOND,
        TEST_VM_INTERNAL_ID,
        TEST_CHANGE_SECOND_OPENED_AT,
        TEST_CHANGE_SECOND_EXPIRES_AT,
    ));
    otti.update_changes(TEST_CHANGES_ETAG_SECOND, second_changes);
    let changes_url = running.build_url(ROUTE_PATH_API_CHANGES);
    let before = wait_for_json(&running.http, &changes_url, |value| {
        value[TEST_JSON_FIELD_REVISION] == TEST_CHANGES_REVISION_SECOND
    })
    .await;
    assert_eq!(before[TEST_JSON_FIELD_CHANGES].as_array().unwrap().len(), 2);

    otti.set_changes_304_behavior(Mock304Behavior::Mismatched);
    let during = wait_for_json(&running.http, &changes_url, |value| {
        value[TEST_JSON_FIELD_ERROR].is_string()
    })
    .await;
    let error = during[TEST_JSON_FIELD_ERROR].as_str().unwrap();
    assert!(error.contains("ETag"), "{error}");
    assert!(!error.contains(TEST_BASIC_TOKEN), "token leaked: {error}");
    assert_eq!(
        during[TEST_JSON_FIELD_REVISION],
        TEST_CHANGES_REVISION_SECOND
    );
    assert_eq!(
        during[TEST_JSON_FIELD_CHANGES],
        before[TEST_JSON_FIELD_CHANGES]
    );
    let (status, graph) = get_json(&running.http, &running.build_url(ROUTE_PATH_API_GRAPH)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(graph[TEST_JSON_FIELD_REVISION], TEST_GRAPH_REVISION);
    assert!(graph[TEST_JSON_FIELD_ERROR].is_null());
    let (status, _) = get_text(&running.http, &running.build_url(READYZ_PATH)).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);

    otti.set_changes_304_behavior(Mock304Behavior::Conditional);
    assert!(wait_for_ready(&running.http, &running.base_url).await);
    let (_, after) = get_json(&running.http, &changes_url).await;
    assert!(after[TEST_JSON_FIELD_ERROR].is_null());
    assert_eq!(
        after[TEST_JSON_FIELD_REVISION],
        TEST_CHANGES_REVISION_SECOND
    );
    assert_eq!(after[TEST_JSON_FIELD_CHANGES].as_array().unwrap().len(), 2);
    running.abort();
}
