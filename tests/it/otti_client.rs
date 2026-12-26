use std::sync::atomic::Ordering;

use axum::routing::get;
use axum::Router;
use otti_dashboard::constant::{
    OTTI_CHANGES_PATH, OTTI_GRAPH_PATH, REDACTION_PLACEHOLDER, URL_HTTP_PREFIX,
};
use otti_dashboard::otti::{
    validate_strong_etag, OttiClient, OttiReader, Settings as OttiSettings,
};

use crate::common::constant::*;
use crate::common::{
    bind_test_listener, build_raw_otti_fixture_router, build_wire_changes, build_wire_graph,
    handle_boundary_token_error, handle_duplicate_etag, handle_reflected_problem,
    handle_reflected_text, handle_utf8_etag, Mock304Behavior, MockOtti,
};

#[test]
fn reject_malformed_strong_etags_and_accept_valid_ones() {
    for invalid in [TEST_INVALID_ETAG_LIST, TEST_INVALID_ETAG_NEWLINE] {
        assert!(
            validate_strong_etag(invalid, OTTI_GRAPH_PATH).is_err(),
            "accepted invalid ETag {invalid:?}"
        );
    }
    for valid in [
        TEST_VALID_ETAG_SIMPLE,
        TEST_VALID_ETAG_PATH,
        TEST_GRAPH_ETAG,
        TEST_UTF8_ETAG,
    ] {
        assert_eq!(validate_strong_etag(valid, OTTI_GRAPH_PATH).unwrap(), valid);
    }
}

#[tokio::test]
async fn reject_duplicate_etag_headers() {
    let app = Router::new().route(OTTI_GRAPH_PATH, get(handle_duplicate_etag));
    let (listener, address) = bind_test_listener().await;
    let task = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    let client = OttiClient::build_client(&OttiSettings {
        base_url: Some(format!("{URL_HTTP_PREFIX}{address}")),
        read_token: Some(TEST_OTTI_TOKEN.to_owned()),
    })
    .unwrap();
    let error_text = format!("{:#}", client.get_graph(None).await.unwrap_err());
    assert!(error_text.contains("ETag"), "{error_text}");
    assert!(error_text.contains("multiple"), "{error_text}");
    task.abort();
}

#[tokio::test]
async fn accept_strong_etag_with_utf8_obs_text() {
    let app = Router::new().route(OTTI_GRAPH_PATH, get(handle_utf8_etag));
    let (listener, address) = bind_test_listener().await;
    let task = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    let client = OttiClient::build_client(&OttiSettings {
        base_url: Some(format!("{URL_HTTP_PREFIX}{address}")),
        read_token: Some(TEST_OTTI_TOKEN.to_owned()),
    })
    .unwrap();
    let graph = client.get_graph(None).await.unwrap();
    assert!(graph.body.is_some());
    assert_eq!(graph.etag.as_deref(), Some(TEST_UTF8_ETAG));
    task.abort();
}

#[tokio::test]
async fn parse_raw_otti_wire_fixtures_through_client() {
    let app = build_raw_otti_fixture_router(
        OTTI_GRAPH_FIXTURE_PATH,
        TEST_GRAPH_ETAG,
        OTTI_CHANGES_FIXTURE_PATH,
        TEST_CHANGES_ETAG,
    );
    let (listener, address) = bind_test_listener().await;
    let task = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    let client = OttiClient::build_client(&OttiSettings {
        base_url: Some(format!("{URL_HTTP_PREFIX}{address}")),
        read_token: Some(TEST_OTTI_TOKEN.to_owned()),
    })
    .unwrap();

    let graph = client.get_graph(None).await.unwrap();
    assert_eq!(graph.etag.as_deref(), Some(TEST_GRAPH_ETAG));
    assert_eq!(graph.body, Some(build_wire_graph()));

    let changes = client.get_changes(None).await.unwrap();
    assert_eq!(changes.etag.as_deref(), Some(TEST_CHANGES_ETAG));
    assert_eq!(changes.body, Some(build_wire_changes()));
    task.abort();
}

#[tokio::test]
async fn check_otti_client_conditional_get_auth_and_redaction() {
    let token = TEST_OTTI_TOKEN;
    let mock = MockOtti::build(token);
    mock.open_gate();
    let (listener, address) = bind_test_listener().await;
    let app = mock.build_router();
    let handle = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    let base_url = format!("{URL_HTTP_PREFIX}{address}");
    let client = OttiClient::build_client(&OttiSettings {
        base_url: Some(base_url.clone()),
        read_token: Some(token.to_owned()),
    })
    .unwrap();

    let first = client.get_graph(None).await.unwrap();
    assert!(first.body.is_some());
    assert_eq!(first.etag.as_deref(), Some(TEST_GRAPH_ETAG));

    let second = client.get_graph(first.etag.as_deref()).await.unwrap();
    assert!(second.body.is_none(), "304 keeps the previous body");
    assert_eq!(second.etag.as_deref(), Some(TEST_GRAPH_ETAG));
    assert!(mock.graph_304.load(Ordering::SeqCst) >= 1);

    let changes = client.get_changes(None).await.unwrap();
    assert_eq!(changes.body.as_ref().unwrap().len(), 1);
    assert_eq!(changes.etag.as_deref(), Some(TEST_CHANGES_ETAG));
    let changes_not_modified = client.get_changes(changes.etag.as_deref()).await.unwrap();
    assert!(changes_not_modified.body.is_none());
    assert!(mock.changes_304.load(Ordering::SeqCst) >= 1);

    // Bad token error must not leak the token.
    let wrong_token = TEST_WRONG_TOKEN;
    let wrong_client = OttiClient::build_client(&OttiSettings {
        base_url: Some(base_url),
        read_token: Some(wrong_token.to_owned()),
    })
    .unwrap();
    let error_text = format!("{:#}", wrong_client.get_graph(None).await.unwrap_err());
    assert!(error_text.contains("401"), "{error_text}");
    assert!(
        !error_text.contains(wrong_token),
        "token leaked in error: {error_text}"
    );
    assert!(
        !error_text.contains(token),
        "configured token leaked: {error_text}"
    );
    let client_debug = format!("{wrong_client:?}");
    assert!(!client_debug.contains(wrong_token));
    let settings_debug = format!(
        "{:?}",
        OttiSettings {
            base_url: Some(TEST_PLACEHOLDER_URL.to_owned()),
            read_token: Some(wrong_token.to_owned()),
        }
    );
    assert!(!settings_debug.contains(wrong_token));

    // Missing config is rejected without leaking a default.
    assert!(OttiClient::build_client(&OttiSettings::default()).is_err());

    // Reflected credentials in problem details and arbitrary error bodies are redacted.
    let reflected_app = Router::new()
        .route(OTTI_GRAPH_PATH, get(handle_reflected_problem))
        .route(OTTI_CHANGES_PATH, get(handle_reflected_text));
    let (reflected_listener, reflected_address) = bind_test_listener().await;
    let reflected_task = tokio::spawn(async move {
        axum::serve(reflected_listener, reflected_app)
            .await
            .unwrap();
    });
    let reflected_client = OttiClient::build_client(&OttiSettings {
        base_url: Some(format!("{URL_HTTP_PREFIX}{reflected_address}")),
        read_token: Some(token.to_owned()),
    })
    .unwrap();
    let graph_error = format!("{:#}", reflected_client.get_graph(None).await.unwrap_err());
    assert!(graph_error.contains("401"), "{graph_error}");
    assert!(graph_error.contains(REDACTION_PLACEHOLDER), "{graph_error}");
    assert!(!graph_error.contains(token), "token leaked: {graph_error}");
    let changes_error = format!(
        "{:#}",
        reflected_client.get_changes(None).await.unwrap_err()
    );
    assert!(changes_error.contains("500"), "{changes_error}");
    assert!(
        changes_error.contains(REDACTION_PLACEHOLDER),
        "{changes_error}"
    );
    assert!(
        !changes_error.contains(token),
        "token leaked: {changes_error}"
    );
    reflected_task.abort();
    handle.abort();
}

#[tokio::test]
async fn check_boundary_truncated_error_redacts_full_token() {
    let token = TEST_BOUNDARY_TOKEN;
    let app = Router::new().route(OTTI_GRAPH_PATH, get(handle_boundary_token_error));
    let (listener, address) = bind_test_listener().await;
    let task = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    let client = OttiClient::build_client(&OttiSettings {
        base_url: Some(format!("{URL_HTTP_PREFIX}{address}")),
        read_token: Some(token.to_owned()),
    })
    .unwrap();
    let error_text = format!("{:#}", client.get_graph(None).await.unwrap_err());
    assert!(error_text.contains("500"), "{error_text}");
    assert!(error_text.contains(REDACTION_PLACEHOLDER), "{error_text}");
    assert!(!error_text.contains(token), "token leaked: {error_text}");
    let prefix = &token[..4];
    let suffix = &token[token.len() - 4..];
    assert!(
        !error_text.contains(prefix),
        "token prefix leaked: {error_text}"
    );
    assert!(
        !error_text.contains(suffix),
        "token suffix leaked: {error_text}"
    );
    task.abort();
}

#[tokio::test]
async fn reject_unsolicited_initial_not_modified() {
    let token = TEST_OTTI_TOKEN;
    let mock = MockOtti::build(token);
    mock.set_graph_304_behavior(Mock304Behavior::Unsolicited);
    mock.set_changes_304_behavior(Mock304Behavior::Unsolicited);
    mock.open_gate();
    let (listener, address) = bind_test_listener().await;
    let app = mock.build_router();
    let task = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    let client = OttiClient::build_client(&OttiSettings {
        base_url: Some(format!("{URL_HTTP_PREFIX}{address}")),
        read_token: Some(token.to_owned()),
    })
    .unwrap();
    let graph_error = format!("{:#}", client.get_graph(None).await.unwrap_err());
    assert!(graph_error.contains("304"), "{graph_error}");
    let changes_error = format!("{:#}", client.get_changes(None).await.unwrap_err());
    assert!(changes_error.contains("304"), "{changes_error}");
    task.abort();
}

#[tokio::test]
async fn reject_mismatched_not_modified_etag_and_keep_requested_etag() {
    let token = TEST_OTTI_TOKEN;
    let mock = MockOtti::build(token);
    mock.open_gate();
    let (listener, address) = bind_test_listener().await;
    let app = mock.build_router();
    let task = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    let client = OttiClient::build_client(&OttiSettings {
        base_url: Some(format!("{URL_HTTP_PREFIX}{address}")),
        read_token: Some(token.to_owned()),
    })
    .unwrap();
    let graph = client.get_graph(None).await.unwrap();
    let graph_etag = graph.etag.unwrap();
    let changes = client.get_changes(None).await.unwrap();
    let changes_etag = changes.etag.unwrap();

    mock.set_graph_304_behavior(Mock304Behavior::Mismatched);
    mock.set_changes_304_behavior(Mock304Behavior::Mismatched);
    let graph_error = format!(
        "{:#}",
        client.get_graph(Some(&graph_etag)).await.unwrap_err()
    );
    assert!(graph_error.contains("ETag"), "{graph_error}");
    let changes_error = format!(
        "{:#}",
        client.get_changes(Some(&changes_etag)).await.unwrap_err()
    );
    assert!(changes_error.contains("ETag"), "{changes_error}");

    mock.set_graph_304_behavior(Mock304Behavior::ConditionalWithoutEtag);
    mock.set_changes_304_behavior(Mock304Behavior::ConditionalWithoutEtag);
    let graph_not_modified = client.get_graph(Some(&graph_etag)).await.unwrap();
    assert!(graph_not_modified.body.is_none());
    assert_eq!(
        graph_not_modified.etag.as_deref(),
        Some(graph_etag.as_str())
    );
    let changes_not_modified = client.get_changes(Some(&changes_etag)).await.unwrap();
    assert!(changes_not_modified.body.is_none());
    assert_eq!(
        changes_not_modified.etag.as_deref(),
        Some(changes_etag.as_str())
    );
    task.abort();
}
