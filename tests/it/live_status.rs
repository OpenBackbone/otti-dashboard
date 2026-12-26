use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

use chrono::Utc;
use otti_dashboard::constant::{
    ACCESS_LAN, ACCESS_MESH, ACCESS_PRIVATE, ACCESS_PUBLIC, CONTAINER_STATE_EXITED,
    CONTAINER_STATE_RESTARTING, CONTAINER_STATE_RUNNING, DEFAULT_GRAFANA_DASHBOARD,
    HOST_ERROR_ALIVE_MISSING_PROMETHEUS, LOCAL_KIND_MESH, METADATA_KEYS_CONTAINER_NAME,
    METADATA_KEYS_EXTERNAL_URL, METADATA_KEYS_HOST_LABEL, METADATA_KEYS_LAN, METADATA_KEYS_LAN_URL,
    METADATA_KEYS_LOCAL_KIND, METADATA_KEYS_LOCAL_URL, METADATA_KEYS_MESH, METADATA_KEYS_MESH_URL,
    METADATA_KEYS_ON_DEMAND, METADATA_KEYS_PROBE, METADATA_KEYS_PUBLIC, NODE_KIND_CONTAINER,
    NODE_KIND_DEVICE, NODE_KIND_MACHINE, NODE_KIND_SERVICE, PROMETHEUS_QUERY_CONTAINER_RUNNING,
    URL_HTTP_PREFIX,
};
use otti_dashboard::graph::Graph;
use otti_dashboard::live::prom::{fetch_prometheus_data, ContainerSample, PrometheusData};
use otti_dashboard::live::status::{HostLive, Tile};
use otti_dashboard::live::{self, Discovery, ProbeResult, Settings, Status};
use otti_dashboard::otti::wire::{Edge, EdgeKind, Graph as WireGraph, Node as WireNode, NodeState};
use serde_json::Value;

use crate::common::constant::*;
use crate::common::{bind_test_listener, build_text_client, build_wire_graph, MockPrometheus};

struct ContainerSpec<'a> {
    public_id: &'a str,
    internal_id: &'a str,
    state: NodeState,
    on_demand: bool,
    explicit_container_name: Option<&'a str>,
    explicit_probe: Option<&'a str>,
}

fn build_graph_with_containers(containers: &[ContainerSpec<'_>]) -> Graph {
    let mut nodes = vec![WireNode {
        id: TEST_HOST_INTERNAL_ID.to_owned(),
        public_id: TEST_HOST_ID.to_owned(),
        aliases: Vec::new(),
        kind: NODE_KIND_MACHINE.to_owned(),
        state: NodeState::Alive,
        reporter: None,
        metadata: BTreeMap::new(),
    }];
    let mut edges = Vec::new();
    for container in containers {
        let mut metadata = BTreeMap::new();
        if container.on_demand {
            metadata.insert(METADATA_KEYS_ON_DEMAND[0].to_owned(), Value::from(true));
        }
        if let Some(container_name) = container.explicit_container_name {
            metadata.insert(
                METADATA_KEYS_CONTAINER_NAME[0].to_owned(),
                Value::from(container_name),
            );
        }
        if let Some(probe) = container.explicit_probe {
            metadata.insert(METADATA_KEYS_PROBE[0].to_owned(), Value::from(probe));
        }
        nodes.push(WireNode {
            id: container.internal_id.to_owned(),
            public_id: container.public_id.to_owned(),
            aliases: Vec::new(),
            kind: NODE_KIND_CONTAINER.to_owned(),
            state: container.state,
            reporter: None,
            metadata,
        });
        edges.push(Edge {
            from: TEST_HOST_INTERNAL_ID.to_owned(),
            to: container.internal_id.to_owned(),
            kind: EdgeKind::Hosts,
            note: None,
        });
    }
    let wire = WireGraph {
        revision: TEST_GRAPH_REVISION.to_owned(),
        nodes,
        edges,
        violations: Vec::new(),
    };
    Graph::build_from_otti(&wire).0
}

fn build_graph_with_device(state: NodeState) -> Graph {
    let wire = WireGraph {
        revision: TEST_GRAPH_REVISION.to_owned(),
        nodes: vec![WireNode {
            id: TEST_DEVICE_INTERNAL_ID.to_owned(),
            public_id: TEST_DEVICE_ID.to_owned(),
            aliases: Vec::new(),
            kind: NODE_KIND_DEVICE.to_owned(),
            state,
            reporter: None,
            metadata: BTreeMap::new(),
        }],
        edges: Vec::new(),
        violations: Vec::new(),
    };
    Graph::build_from_otti(&wire).0
}

fn build_duplicate_status_graph() -> Graph {
    let wire = WireGraph {
        revision: TEST_GRAPH_REVISION.to_owned(),
        nodes: vec![
            WireNode {
                id: TEST_HOST_INTERNAL_ID.to_owned(),
                public_id: TEST_HOST_ID.to_owned(),
                aliases: Vec::new(),
                kind: NODE_KIND_MACHINE.to_owned(),
                state: NodeState::Alive,
                reporter: None,
                metadata: BTreeMap::new(),
            },
            WireNode {
                id: TEST_DUPLICATE_STATUS_INTERNAL_A.to_owned(),
                public_id: TEST_DUPLICATE_STATUS_ID.to_owned(),
                aliases: Vec::new(),
                kind: NODE_KIND_SERVICE.to_owned(),
                state: NodeState::Alive,
                reporter: None,
                metadata: BTreeMap::new(),
            },
            WireNode {
                id: TEST_DUPLICATE_STATUS_INTERNAL_B.to_owned(),
                public_id: TEST_DUPLICATE_STATUS_ID.to_owned(),
                aliases: Vec::new(),
                kind: NODE_KIND_SERVICE.to_owned(),
                state: NodeState::Stopped,
                reporter: None,
                metadata: BTreeMap::new(),
            },
        ],
        edges: vec![
            Edge {
                from: TEST_HOST_INTERNAL_ID.to_owned(),
                to: TEST_DUPLICATE_STATUS_INTERNAL_A.to_owned(),
                kind: EdgeKind::Hosts,
                note: None,
            },
            Edge {
                from: TEST_HOST_INTERNAL_ID.to_owned(),
                to: TEST_DUPLICATE_STATUS_INTERNAL_B.to_owned(),
                kind: EdgeKind::Hosts,
                note: None,
            },
        ],
        violations: Vec::new(),
    };
    Graph::build_from_otti(&wire).0
}

fn build_duplicate_host_live_graph() -> Graph {
    let wire = WireGraph {
        revision: TEST_GRAPH_REVISION.to_owned(),
        nodes: vec![
            WireNode {
                id: TEST_DUPLICATE_LIVE_HOST_INTERNAL_A.to_owned(),
                public_id: TEST_DUPLICATE_LIVE_HOST_ID.to_owned(),
                aliases: Vec::new(),
                kind: NODE_KIND_MACHINE.to_owned(),
                state: NodeState::Alive,
                reporter: None,
                metadata: BTreeMap::from([(
                    METADATA_KEYS_HOST_LABEL[0].to_owned(),
                    Value::from(TEST_DUPLICATE_LIVE_HOST_LABEL_A),
                )]),
            },
            WireNode {
                id: TEST_DUPLICATE_LIVE_HOST_INTERNAL_B.to_owned(),
                public_id: TEST_DUPLICATE_LIVE_HOST_ID.to_owned(),
                aliases: Vec::new(),
                kind: NODE_KIND_MACHINE.to_owned(),
                state: NodeState::Stopped,
                reporter: None,
                metadata: BTreeMap::from([(
                    METADATA_KEYS_HOST_LABEL[0].to_owned(),
                    Value::from(TEST_DUPLICATE_LIVE_HOST_LABEL_B),
                )]),
            },
            WireNode {
                id: TEST_DUPLICATE_LIVE_CONTAINER_INTERNAL_A.to_owned(),
                public_id: TEST_DUPLICATE_LIVE_CONTAINER_ID_A.to_owned(),
                aliases: Vec::new(),
                kind: NODE_KIND_CONTAINER.to_owned(),
                state: NodeState::Alive,
                reporter: None,
                metadata: BTreeMap::new(),
            },
            WireNode {
                id: TEST_DUPLICATE_LIVE_CONTAINER_INTERNAL_B.to_owned(),
                public_id: TEST_DUPLICATE_LIVE_CONTAINER_ID_B.to_owned(),
                aliases: Vec::new(),
                kind: NODE_KIND_CONTAINER.to_owned(),
                state: NodeState::Alive,
                reporter: None,
                metadata: BTreeMap::new(),
            },
        ],
        edges: vec![
            Edge {
                from: TEST_DUPLICATE_LIVE_HOST_INTERNAL_A.to_owned(),
                to: TEST_DUPLICATE_LIVE_CONTAINER_INTERNAL_A.to_owned(),
                kind: EdgeKind::Hosts,
                note: None,
            },
            Edge {
                from: TEST_DUPLICATE_LIVE_HOST_INTERNAL_B.to_owned(),
                to: TEST_DUPLICATE_LIVE_CONTAINER_INTERNAL_B.to_owned(),
                kind: EdgeKind::Hosts,
                note: None,
            },
        ],
        violations: Vec::new(),
    };
    Graph::build_from_otti(&wire).0
}

struct HostSpec<'a> {
    public_id: &'a str,
    internal_id: &'a str,
    explicit_host_label: Option<&'a str>,
    aliases: &'a [&'a str],
}

struct HostedContainerSpec<'a> {
    host_internal_id: &'a str,
    public_id: &'a str,
    internal_id: &'a str,
}

fn build_host_label_graph(hosts: &[HostSpec<'_>], containers: &[HostedContainerSpec<'_>]) -> Graph {
    let mut nodes: Vec<WireNode> = hosts
        .iter()
        .map(|host| {
            let metadata = host
                .explicit_host_label
                .map_or_else(BTreeMap::new, |label| {
                    BTreeMap::from([(METADATA_KEYS_HOST_LABEL[0].to_owned(), Value::from(label))])
                });
            WireNode {
                id: host.internal_id.to_owned(),
                public_id: host.public_id.to_owned(),
                aliases: host
                    .aliases
                    .iter()
                    .map(|alias| (*alias).to_owned())
                    .collect(),
                kind: NODE_KIND_MACHINE.to_owned(),
                state: NodeState::Alive,
                reporter: None,
                metadata,
            }
        })
        .collect();
    let mut edges = Vec::new();
    for container in containers {
        nodes.push(WireNode {
            id: container.internal_id.to_owned(),
            public_id: container.public_id.to_owned(),
            aliases: Vec::new(),
            kind: NODE_KIND_CONTAINER.to_owned(),
            state: NodeState::Alive,
            reporter: None,
            metadata: BTreeMap::new(),
        });
        edges.push(Edge {
            from: container.host_internal_id.to_owned(),
            to: container.internal_id.to_owned(),
            kind: EdgeKind::Hosts,
            note: None,
        });
    }
    let wire = WireGraph {
        revision: TEST_GRAPH_REVISION.to_owned(),
        nodes,
        edges,
        violations: Vec::new(),
    };
    Graph::build_from_otti(&wire).0
}

fn build_alias_host_graph() -> Graph {
    build_host_label_graph(
        &[HostSpec {
            public_id: TEST_HOST_ID,
            internal_id: TEST_HOST_INTERNAL_ID,
            explicit_host_label: None,
            aliases: &[TEST_HOST_ALIAS],
        }],
        &[HostedContainerSpec {
            host_internal_id: TEST_HOST_INTERNAL_ID,
            public_id: TEST_WEB_ID,
            internal_id: TEST_WEB_INTERNAL_ID,
        }],
    )
}

fn build_live_settings(refresh_seconds: u64, prometheus_url: &str) -> Settings {
    Settings {
        refresh_seconds,
        prometheus_url: prometheus_url.to_owned(),
        grafana_url: Some(TEST_GRAFANA_URL.to_owned()),
        grafana_dashboard: DEFAULT_GRAFANA_DASHBOARD.to_owned(),
    }
}

fn build_running_sample() -> ContainerSample {
    ContainerSample {
        state: CONTAINER_STATE_RUNNING.to_owned(),
        health: None,
    }
}

fn build_exited_sample() -> ContainerSample {
    ContainerSample {
        state: CONTAINER_STATE_EXITED.to_owned(),
        health: None,
    }
}

fn build_restarting_sample() -> ContainerSample {
    ContainerSample {
        state: CONTAINER_STATE_RESTARTING.to_owned(),
        health: None,
    }
}

fn build_probe_result(status: Status, latency_ms: Option<u64>) -> ProbeResult {
    ProbeResult { status, latency_ms }
}

fn build_primary_prometheus() -> PrometheusData {
    PrometheusData {
        containers: [
            (
                (TEST_HOST_ID.to_owned(), TEST_WEB_CONTAINER_NAME.to_owned()),
                build_running_sample(),
            ),
            (
                (
                    TEST_HOST_ID.to_owned(),
                    TEST_GHOST_CONTAINER_NAME.to_owned(),
                ),
                build_running_sample(),
            ),
        ]
        .into_iter()
        .collect(),
        host_missing: Default::default(),
        host_seen: [TEST_HOST_ID.to_owned()].into_iter().collect(),
        probes: [
            (
                TEST_ROUTE_PROBE_KEY.to_owned(),
                build_probe_result(Status::Up, Some(TEST_SAMPLE_LATENCY_MILLIS)),
            ),
            (
                TEST_UNMATCHED_PROBE_KEY.to_owned(),
                build_probe_result(Status::Down, None),
            ),
        ]
        .into_iter()
        .collect(),
    }
}

/// Builds discovery for a graph and container samples, marking every container host seen.
fn build_container_discovery(
    graph: &Graph,
    containers: &[(&str, &str, ContainerSample)],
) -> Discovery {
    let prometheus = PrometheusData {
        containers: containers
            .iter()
            .map(|(host_label, container_name, sample)| {
                (
                    ((*host_label).to_owned(), (*container_name).to_owned()),
                    sample.clone(),
                )
            })
            .collect(),
        host_seen: containers
            .iter()
            .map(|(host_label, _, _)| (*host_label).to_owned())
            .collect(),
        ..PrometheusData::default()
    };
    build_discovery(graph, &prometheus)
}

/// Builds discovery for a graph from a Prometheus snapshot.
fn build_discovery(graph: &Graph, prometheus: &PrometheusData) -> Discovery {
    let settings =
        build_live_settings(TEST_REFRESH_SECONDS_NORMAL, TEST_UNREACHABLE_PROMETHEUS_URL);
    live::status::build_discovery(graph, prometheus, &settings)
}

/// Builds a host label graph spec.
fn build_host_spec<'a>(
    public_id: &'a str,
    internal_id: &'a str,
    explicit_host_label: Option<&'a str>,
    aliases: &'a [&'a str],
) -> HostSpec<'a> {
    HostSpec {
        public_id,
        internal_id,
        explicit_host_label,
        aliases,
    }
}

/// Builds a hosted container graph spec.
fn build_hosted_container_spec<'a>(
    host_internal_id: &'a str,
    public_id: &'a str,
    internal_id: &'a str,
) -> HostedContainerSpec<'a> {
    HostedContainerSpec {
        host_internal_id,
        public_id,
        internal_id,
    }
}

/// Finds a discovered host by its internal Otti ID.
fn find_host<'a>(discovery: &'a Discovery, internal_id: &str) -> &'a HostLive {
    discovery
        .hosts
        .iter()
        .find(|host| host.internal_id == internal_id)
        .unwrap()
}

/// Finds a discovered tile by its internal Otti ID.
fn find_tile<'a>(discovery: &'a Discovery, internal_id: &str) -> &'a Tile {
    discovery
        .tiles
        .iter()
        .find(|tile| tile.internal_id == internal_id)
        .unwrap()
}

/// Finds one service entry in a built snapshot by its internal Otti ID.
fn find_snapshot_service<'a>(snapshot: &'a Value, internal_id: &str) -> &'a Value {
    snapshot[TEST_JSON_FIELD_SERVICES]
        .as_array()
        .unwrap()
        .iter()
        .find(|service| service[TEST_JSON_FIELD_INTERNAL_ID] == internal_id)
        .unwrap()
}

/// Asserts a tile's host, status, container name and container state.
fn assert_container_tile(
    tile: &Tile,
    host_internal_id: &str,
    status: Status,
    container_name: &str,
    state: Option<&str>,
) {
    assert_eq!(tile.host_internal_id.as_deref(), Some(host_internal_id));
    assert_eq!(tile.status, status);
    assert_eq!(tile.containers[0].name, container_name);
    assert_eq!(tile.containers[0].state.as_deref(), state);
}

/// Asserts a host is monitored, has the expected status and carries no error.
fn assert_monitored_host(host: &HostLive, status: Status) {
    assert!(host.monitored);
    assert_eq!(host.status, status);
    assert!(host.error.is_none());
}

/// Asserts discovery produced no warnings.
fn assert_no_warnings(discovery: &Discovery) {
    assert!(discovery.warnings.is_empty(), "{:?}", discovery.warnings);
}

/// Reports whether any discovery warning quotes the given text.
fn has_warning_containing(discovery: &Discovery, text: &str) -> bool {
    discovery
        .warnings
        .iter()
        .any(|warning| warning.contains(text))
}

/// Builds the graph where an explicit label and an inferred label share an alias key.
fn build_shared_alias_host_label_graph() -> Graph {
    build_host_label_graph(
        &[
            build_host_spec(
                TEST_EXPLICIT_LABEL_HOST_ID,
                TEST_EXPLICIT_LABEL_HOST_INTERNAL,
                Some(TEST_EXPLICIT_LABEL_HOST_PROMETHEUS_LABEL),
                &[TEST_EXPLICIT_PRECEDENCE_KEY],
            ),
            build_host_spec(
                TEST_INFERRED_LABEL_HOST_ID,
                TEST_INFERRED_LABEL_HOST_INTERNAL,
                None,
                &[TEST_EXPLICIT_PRECEDENCE_KEY],
            ),
        ],
        &[
            build_hosted_container_spec(
                TEST_EXPLICIT_LABEL_HOST_INTERNAL,
                TEST_EXPLICIT_LABEL_CONTAINER_ID,
                TEST_EXPLICIT_LABEL_CONTAINER_INTERNAL,
            ),
            build_hosted_container_spec(
                TEST_INFERRED_LABEL_HOST_INTERNAL,
                TEST_INFERRED_LABEL_CONTAINER_ID,
                TEST_INFERRED_LABEL_CONTAINER_INTERNAL,
            ),
        ],
    )
}

/// Asserts one snapshot service entry's host and status.
fn assert_snapshot_service(
    snapshot: &Value,
    internal_id: &str,
    host_internal_id: &str,
    status: &str,
) {
    let service = find_snapshot_service(snapshot, internal_id);
    assert_eq!(service[TEST_JSON_FIELD_HOST_INTERNAL_ID], host_internal_id);
    assert_eq!(service[TEST_JSON_FIELD_STATUS], status);
}

#[test]
fn check_live_status_mapping_warnings_and_fallbacks() {
    let (graph, _) = Graph::build_from_otti(&build_wire_graph());
    let prometheus = build_primary_prometheus();
    let settings =
        build_live_settings(TEST_REFRESH_SECONDS_NORMAL, TEST_UNREACHABLE_PROMETHEUS_URL);
    let discovery = live::status::build_discovery(&graph, &prometheus, &settings);
    let web = discovery
        .tiles
        .iter()
        .find(|tile| tile.id == TEST_WEB_ID)
        .unwrap();
    assert_eq!(web.status, Status::Up);
    assert_eq!(web.containers[0].name, TEST_WEB_CONTAINER_NAME);
    let native = discovery
        .tiles
        .iter()
        .find(|tile| tile.id == TEST_NATIVE_ID)
        .unwrap();
    assert_eq!(native.status, Status::Up);
    assert!(discovery
        .warnings
        .iter()
        .any(|warning| warning.contains(TEST_GHOST_CONTAINER_NAME)));
    assert!(discovery
        .warnings
        .iter()
        .any(|warning| warning.contains(TEST_UNMATCHED_PROBE_KEY)));
    let host = discovery
        .hosts
        .iter()
        .find(|host| host.id == TEST_HOST_ID)
        .unwrap();
    assert_eq!(host.status, Status::Up);

    // Missing container sample on a monitored host becomes Missing.
    let mut prometheus_missing = PrometheusData::default();
    prometheus_missing.host_seen.insert(TEST_HOST_ID.to_owned());
    let discovery = live::status::build_discovery(&graph, &prometheus_missing, &settings);
    let web = discovery
        .tiles
        .iter()
        .find(|tile| tile.id == TEST_WEB_ID)
        .unwrap();
    assert_eq!(web.status, Status::Missing);
    assert!(web.issue);

    // Host missing from Prometheus turns host stale and services stale (not down).
    let mut prometheus_stale = PrometheusData::default();
    prometheus_stale
        .host_missing
        .insert(TEST_HOST_ID.to_owned());
    let discovery = live::status::build_discovery(&graph, &prometheus_stale, &settings);
    let host = discovery
        .hosts
        .iter()
        .find(|host| host.id == TEST_HOST_ID)
        .unwrap();
    assert_eq!(host.status, Status::Stale);
    let web = discovery
        .tiles
        .iter()
        .find(|tile| tile.id == TEST_WEB_ID)
        .unwrap();
    assert_eq!(web.status, Status::Stale);
    let native = discovery
        .tiles
        .iter()
        .find(|tile| tile.id == TEST_NATIVE_ID)
        .unwrap();
    assert_eq!(native.status, Status::Stale);
}

#[test]
fn check_device_probe_matching_and_node_state_rollup() {
    let settings =
        build_live_settings(TEST_REFRESH_SECONDS_NORMAL, TEST_UNREACHABLE_PROMETHEUS_URL);
    let cases = [
        (NodeState::Alive, Status::Up, Status::Up),
        (NodeState::Alive, Status::Down, Status::Down),
        (NodeState::Lost, Status::Up, Status::Up),
        (NodeState::Stopped, Status::Up, Status::Stopped),
    ];
    for (node_state, probe_status, expected_status) in cases {
        let graph = build_graph_with_device(node_state);
        let prometheus = PrometheusData {
            probes: [(
                TEST_DEVICE_ID.to_owned(),
                build_probe_result(probe_status, Some(TEST_SAMPLE_LATENCY_MILLIS)),
            )]
            .into_iter()
            .collect(),
            ..PrometheusData::default()
        };
        let discovery = live::status::build_discovery(&graph, &prometheus, &settings);
        let probe = discovery.probes.get(TEST_DEVICE_INTERNAL_ID).unwrap();
        assert_eq!(probe.status, probe_status);
        assert_eq!(probe.latency_ms, Some(TEST_SAMPLE_LATENCY_MILLIS));
        assert_eq!(
            discovery.node_states.get(TEST_DEVICE_INTERNAL_ID),
            Some(&expected_status)
        );
        assert_no_warnings(&discovery);
    }
}

#[tokio::test]
async fn check_snapshot_staleness_uses_refresh_seconds() {
    let (graph, _) = Graph::build_from_otti(&build_wire_graph());
    let prometheus = PrometheusData {
        host_seen: [TEST_HOST_ID.to_owned()].into_iter().collect(),
        ..PrometheusData::default()
    };
    let settings =
        build_live_settings(TEST_REFRESH_SECONDS_NORMAL, TEST_UNREACHABLE_PROMETHEUS_URL);
    let mut discovery = live::status::build_discovery(&graph, &prometheus, &settings);
    discovery.updated_at = Some(Utc::now() - chrono::Duration::seconds(TEST_STALE_AGE_SECONDS));

    let short_snapshot =
        live::status::build_snapshot(&discovery, Some(&graph), None, TEST_REFRESH_SECONDS_SHORT);
    assert_eq!(short_snapshot["stale"], true);

    let long_snapshot =
        live::status::build_snapshot(&discovery, Some(&graph), None, TEST_REFRESH_SECONDS_LONG);
    assert_eq!(long_snapshot["stale"], false);

    let short_settings =
        build_live_settings(TEST_REFRESH_SECONDS_SHORT, TEST_UNREACHABLE_PROMETHEUS_URL);
    let state = live::LiveState::build_live_state(short_settings).unwrap();
    *state.discovery.write().await = Arc::new(discovery);
    let live_snapshot = live::build_snapshot(&state, Some(&graph), None).await;
    assert_eq!(live_snapshot["stale"], true);
}

#[test]
fn roll_up_container_local_probes_without_override_for_stopped_containers() {
    let running_graph = build_graph_with_containers(&[ContainerSpec {
        public_id: TEST_WEB_ID,
        internal_id: TEST_WEB_INTERNAL_ID,
        state: NodeState::Alive,
        on_demand: false,
        explicit_container_name: None,
        explicit_probe: None,
    }]);
    let running_prometheus = PrometheusData {
        containers: [(
            (TEST_HOST_ID.to_owned(), TEST_WEB_CONTAINER_NAME.to_owned()),
            build_running_sample(),
        )]
        .into_iter()
        .collect(),
        host_seen: [TEST_HOST_ID.to_owned()].into_iter().collect(),
        probes: [(
            TEST_WEB_PROBE_IDENTIFIER.to_owned(),
            build_probe_result(Status::Down, Some(TEST_SAMPLE_LATENCY_MILLIS)),
        )]
        .into_iter()
        .collect(),
        ..PrometheusData::default()
    };
    let settings =
        build_live_settings(TEST_REFRESH_SECONDS_NORMAL, TEST_UNREACHABLE_PROMETHEUS_URL);
    let running_discovery =
        live::status::build_discovery(&running_graph, &running_prometheus, &settings);
    let running_tile = running_discovery
        .tiles
        .iter()
        .find(|tile| tile.id == TEST_WEB_ID)
        .unwrap();
    assert_eq!(running_tile.status, Status::Down);
    assert_eq!(running_tile.local_status, Status::Down);
    assert_eq!(running_tile.latency_ms, Some(TEST_SAMPLE_LATENCY_MILLIS));
    assert!(running_tile.issue);

    let idle_graph = build_graph_with_containers(&[ContainerSpec {
        public_id: TEST_IDLE_ID,
        internal_id: TEST_IDLE_INTERNAL_ID,
        state: NodeState::Alive,
        on_demand: true,
        explicit_container_name: None,
        explicit_probe: None,
    }]);
    let idle_prometheus = PrometheusData {
        containers: [(
            (TEST_HOST_ID.to_owned(), TEST_IDLE_CONTAINER_NAME.to_owned()),
            build_exited_sample(),
        )]
        .into_iter()
        .collect(),
        host_seen: [TEST_HOST_ID.to_owned()].into_iter().collect(),
        probes: [(
            TEST_IDLE_PROBE_KEY.to_owned(),
            build_probe_result(Status::Down, Some(TEST_SAMPLE_LATENCY_MILLIS)),
        )]
        .into_iter()
        .collect(),
        ..PrometheusData::default()
    };
    let idle_discovery = live::status::build_discovery(&idle_graph, &idle_prometheus, &settings);
    let idle_tile = idle_discovery
        .tiles
        .iter()
        .find(|tile| tile.id == TEST_IDLE_ID)
        .unwrap();
    assert_eq!(idle_tile.status, Status::Idle);
    assert_eq!(idle_tile.local_status, Status::Idle);
    assert_eq!(idle_tile.latency_ms, None);
    assert!(!idle_tile.issue);

    // An unknown container on an unmonitored host is proven up by a passing probe.
    let unknown_graph = build_graph_with_containers(&[ContainerSpec {
        public_id: TEST_REMOTE_ID,
        internal_id: TEST_REMOTE_INTERNAL_ID,
        state: NodeState::Lost,
        on_demand: false,
        explicit_container_name: None,
        explicit_probe: None,
    }]);
    let unknown_prometheus = PrometheusData {
        probes: [(
            TEST_REMOTE_PROBE_KEY.to_owned(),
            build_probe_result(Status::Up, Some(TEST_SAMPLE_LATENCY_MILLIS)),
        )]
        .into_iter()
        .collect(),
        ..PrometheusData::default()
    };
    let unknown_discovery =
        live::status::build_discovery(&unknown_graph, &unknown_prometheus, &settings);
    let unknown_tile = unknown_discovery
        .tiles
        .iter()
        .find(|tile| tile.id == TEST_REMOTE_ID)
        .unwrap();
    assert_eq!(unknown_tile.status, Status::Up);
    assert_eq!(unknown_tile.local_status, Status::Up);
    assert_eq!(unknown_tile.latency_ms, Some(TEST_SAMPLE_LATENCY_MILLIS));
}

#[test]
fn explicit_metadata_wins_over_inferred_matches_across_all_nodes() {
    let graph = build_graph_with_containers(&[
        ContainerSpec {
            public_id: TEST_EXPLICIT_PRECEDENCE_A_ID,
            internal_id: TEST_EXPLICIT_PRECEDENCE_A_INTERNAL_ID,
            state: NodeState::Alive,
            on_demand: false,
            explicit_container_name: None,
            explicit_probe: None,
        },
        ContainerSpec {
            public_id: TEST_EXPLICIT_PRECEDENCE_B_ID,
            internal_id: TEST_EXPLICIT_PRECEDENCE_B_INTERNAL_ID,
            state: NodeState::Alive,
            on_demand: false,
            explicit_container_name: Some(TEST_EXPLICIT_PRECEDENCE_KEY),
            explicit_probe: Some(TEST_EXPLICIT_PRECEDENCE_KEY),
        },
    ]);
    let prometheus = PrometheusData {
        containers: [(
            (
                TEST_HOST_ID.to_owned(),
                TEST_EXPLICIT_PRECEDENCE_KEY.to_owned(),
            ),
            build_running_sample(),
        )]
        .into_iter()
        .collect(),
        host_seen: [TEST_HOST_ID.to_owned()].into_iter().collect(),
        probes: [(
            TEST_EXPLICIT_PRECEDENCE_KEY.to_owned(),
            build_probe_result(Status::Up, Some(TEST_SAMPLE_LATENCY_MILLIS)),
        )]
        .into_iter()
        .collect(),
        ..PrometheusData::default()
    };
    let settings =
        build_live_settings(TEST_REFRESH_SECONDS_NORMAL, TEST_UNREACHABLE_PROMETHEUS_URL);
    let discovery = live::status::build_discovery(&graph, &prometheus, &settings);

    let inferred_tile = discovery
        .tiles
        .iter()
        .find(|tile| tile.id == TEST_EXPLICIT_PRECEDENCE_A_ID)
        .unwrap();
    assert_eq!(inferred_tile.status, Status::Missing);
    assert_eq!(inferred_tile.containers[0].state, None);
    let explicit_tile = discovery
        .tiles
        .iter()
        .find(|tile| tile.id == TEST_EXPLICIT_PRECEDENCE_B_ID)
        .unwrap();
    assert_eq!(explicit_tile.status, Status::Up);
    assert_eq!(
        explicit_tile.containers[0].name,
        TEST_EXPLICIT_PRECEDENCE_KEY
    );
    assert_eq!(
        explicit_tile.containers[0].state.as_deref(),
        Some(CONTAINER_STATE_RUNNING)
    );
    assert!(discovery
        .probes
        .contains_key(TEST_EXPLICIT_PRECEDENCE_B_INTERNAL_ID));
    assert!(!discovery
        .probes
        .contains_key(TEST_EXPLICIT_PRECEDENCE_A_INTERNAL_ID));
}

#[test]
fn match_single_container_projects_without_multi_container_collapse() {
    let graph = build_graph_with_containers(&[
        ContainerSpec {
            public_id: TEST_GITEA_ID,
            internal_id: TEST_GITEA_INTERNAL_ID,
            state: NodeState::Alive,
            on_demand: false,
            explicit_container_name: None,
            explicit_probe: None,
        },
        ContainerSpec {
            public_id: TEST_MINECRAFT_ID,
            internal_id: TEST_MINECRAFT_INTERNAL_ID,
            state: NodeState::Alive,
            on_demand: false,
            explicit_container_name: None,
            explicit_probe: None,
        },
        ContainerSpec {
            public_id: TEST_XBOX_REDIRECT_ID,
            internal_id: TEST_XBOX_REDIRECT_INTERNAL_ID,
            state: NodeState::Alive,
            on_demand: false,
            explicit_container_name: None,
            explicit_probe: None,
        },
        ContainerSpec {
            public_id: TEST_OBS_LOKI_ID,
            internal_id: TEST_OBS_LOKI_INTERNAL_ID,
            state: NodeState::Alive,
            on_demand: false,
            explicit_container_name: None,
            explicit_probe: None,
        },
        ContainerSpec {
            public_id: TEST_OBS_PROMETHEUS_ID,
            internal_id: TEST_OBS_PROMETHEUS_INTERNAL_ID,
            state: NodeState::Alive,
            on_demand: false,
            explicit_container_name: None,
            explicit_probe: None,
        },
        ContainerSpec {
            public_id: TEST_WRAPPED_ID,
            internal_id: TEST_WRAPPED_INTERNAL_ID,
            state: NodeState::Alive,
            on_demand: false,
            explicit_container_name: None,
            explicit_probe: None,
        },
    ]);
    let prometheus = PrometheusData {
        containers: [
            (
                (TEST_HOST_ID.to_owned(), TEST_GITEA_PROJECT_NAME.to_owned()),
                build_running_sample(),
            ),
            (
                (
                    TEST_HOST_ID.to_owned(),
                    TEST_OBS_LOKI_CONTAINER_NAME.to_owned(),
                ),
                build_running_sample(),
            ),
            (
                (
                    TEST_HOST_ID.to_owned(),
                    TEST_OBS_PROMETHEUS_CONTAINER_NAME.to_owned(),
                ),
                build_running_sample(),
            ),
            (
                (TEST_HOST_ID.to_owned(), TEST_OBS_PROJECT_NAME.to_owned()),
                build_running_sample(),
            ),
            (
                (
                    TEST_HOST_ID.to_owned(),
                    TEST_WRAPPED_CONTAINER_NAME.to_owned(),
                ),
                build_running_sample(),
            ),
        ]
        .into_iter()
        .collect(),
        host_seen: [TEST_HOST_ID.to_owned()].into_iter().collect(),
        host_missing: HashSet::new(),
        probes: [
            (
                TEST_GITEA_PROJECT_NAME.to_owned(),
                build_probe_result(Status::Up, Some(TEST_SAMPLE_LATENCY_MILLIS)),
            ),
            (
                TEST_MINECRAFT_PROJECT_NAME.to_owned(),
                build_probe_result(Status::Up, Some(TEST_SAMPLE_LATENCY_MILLIS)),
            ),
            (
                TEST_XBOX_REDIRECT_PROJECT_NAME.to_owned(),
                build_probe_result(Status::Up, Some(TEST_SAMPLE_LATENCY_MILLIS)),
            ),
            (
                TEST_OBS_PROJECT_NAME.to_owned(),
                build_probe_result(Status::Up, Some(TEST_SAMPLE_LATENCY_MILLIS)),
            ),
        ]
        .into_iter()
        .collect(),
    };
    let settings =
        build_live_settings(TEST_REFRESH_SECONDS_NORMAL, TEST_UNREACHABLE_PROMETHEUS_URL);
    let discovery = live::status::build_discovery(&graph, &prometheus, &settings);

    let gitea = discovery
        .tiles
        .iter()
        .find(|tile| tile.id == TEST_GITEA_ID)
        .unwrap();
    assert_eq!(gitea.status, Status::Up);
    assert_eq!(gitea.containers[0].name, TEST_GITEA_PROJECT_NAME);
    assert!(discovery.probes.contains_key(TEST_GITEA_INTERNAL_ID));
    assert!(discovery.probes.contains_key(TEST_MINECRAFT_INTERNAL_ID));
    assert!(discovery
        .probes
        .contains_key(TEST_XBOX_REDIRECT_INTERNAL_ID));
    assert!(!discovery.probes.contains_key(TEST_OBS_LOKI_INTERNAL_ID));
    assert!(!discovery
        .probes
        .contains_key(TEST_OBS_PROMETHEUS_INTERNAL_ID));
    assert!(discovery
        .warnings
        .iter()
        .any(|warning| warning.contains("blackbox probe key")
            && warning.contains(TEST_OBS_PROJECT_NAME)));
    assert!(discovery.warnings.iter().any(|warning| {
        warning.contains("Prometheus container") && warning.contains(TEST_OBS_PROJECT_NAME)
    }));

    let loki = discovery
        .tiles
        .iter()
        .find(|tile| tile.id == TEST_OBS_LOKI_ID)
        .unwrap();
    assert_eq!(loki.status, Status::Up);
    assert_eq!(loki.containers[0].name, TEST_OBS_LOKI_CONTAINER_NAME);
    let prom = discovery
        .tiles
        .iter()
        .find(|tile| tile.id == TEST_OBS_PROMETHEUS_ID)
        .unwrap();
    assert_eq!(prom.status, Status::Up);
    assert_eq!(prom.containers[0].name, TEST_OBS_PROMETHEUS_CONTAINER_NAME);
    let wrapped = discovery
        .tiles
        .iter()
        .find(|tile| tile.id == TEST_WRAPPED_ID)
        .unwrap();
    assert_eq!(wrapped.status, Status::Up);
    assert_eq!(wrapped.containers[0].name, TEST_WRAPPED_CONTAINER_NAME);
}

#[test]
fn check_explicit_container_metadata_wins_over_conflicting_inferred_samples() {
    let settings =
        build_live_settings(TEST_REFRESH_SECONDS_NORMAL, TEST_UNREACHABLE_PROMETHEUS_URL);
    let conflict_cases = [
        (
            build_running_sample(),
            build_restarting_sample(),
            Status::Up,
            CONTAINER_STATE_RUNNING,
        ),
        (
            build_restarting_sample(),
            build_running_sample(),
            Status::Down,
            CONTAINER_STATE_RESTARTING,
        ),
    ];
    for (explicit_sample, inferred_sample, expected_status, expected_state) in conflict_cases {
        let graph = build_graph_with_containers(&[ContainerSpec {
            public_id: TEST_EXPLICIT_PRECEDENCE_A_ID,
            internal_id: TEST_EXPLICIT_PRECEDENCE_A_INTERNAL_ID,
            state: NodeState::Alive,
            on_demand: false,
            explicit_container_name: Some(TEST_EXPLICIT_CONTAINER_NAME),
            explicit_probe: None,
        }]);
        let prometheus = PrometheusData {
            containers: [
                (
                    (
                        TEST_HOST_ID.to_owned(),
                        TEST_EXPLICIT_CONTAINER_NAME.to_owned(),
                    ),
                    explicit_sample,
                ),
                (
                    (
                        TEST_HOST_ID.to_owned(),
                        TEST_EXPLICIT_PRECEDENCE_KEY.to_owned(),
                    ),
                    inferred_sample,
                ),
            ]
            .into_iter()
            .collect(),
            host_seen: [TEST_HOST_ID.to_owned()].into_iter().collect(),
            ..PrometheusData::default()
        };
        let discovery = live::status::build_discovery(&graph, &prometheus, &settings);
        let tile = discovery
            .tiles
            .iter()
            .find(|tile| tile.id == TEST_EXPLICIT_PRECEDENCE_A_ID)
            .unwrap();
        assert_eq!(tile.internal_id, TEST_EXPLICIT_PRECEDENCE_A_INTERNAL_ID);
        assert_eq!(tile.status, expected_status);
        assert_eq!(tile.containers[0].name, TEST_EXPLICIT_CONTAINER_NAME);
        assert_eq!(tile.containers[0].state.as_deref(), Some(expected_state));
    }
}

#[test]
fn check_explicit_container_metadata_without_sample_does_not_fall_back_to_inferred() {
    let graph = build_graph_with_containers(&[ContainerSpec {
        public_id: TEST_EXPLICIT_PRECEDENCE_A_ID,
        internal_id: TEST_EXPLICIT_PRECEDENCE_A_INTERNAL_ID,
        state: NodeState::Alive,
        on_demand: false,
        explicit_container_name: Some(TEST_EXPLICIT_CONTAINER_NAME),
        explicit_probe: None,
    }]);
    let prometheus = PrometheusData {
        containers: [(
            (
                TEST_HOST_ID.to_owned(),
                TEST_EXPLICIT_PRECEDENCE_KEY.to_owned(),
            ),
            build_running_sample(),
        )]
        .into_iter()
        .collect(),
        ..PrometheusData::default()
    };
    let settings =
        build_live_settings(TEST_REFRESH_SECONDS_NORMAL, TEST_UNREACHABLE_PROMETHEUS_URL);
    let discovery = live::status::build_discovery(&graph, &prometheus, &settings);
    let tile = discovery
        .tiles
        .iter()
        .find(|tile| tile.id == TEST_EXPLICIT_PRECEDENCE_A_ID)
        .unwrap();
    assert_eq!(tile.status, Status::Unknown);
    assert_eq!(tile.containers[0].state, None);
    assert!(discovery.warnings.iter().any(|warning| {
        warning.contains("Prometheus container") && warning.contains(TEST_EXPLICIT_PRECEDENCE_KEY)
    }));
}

#[test]
fn check_explicit_probe_metadata_wins_over_conflicting_inferred_probes() {
    let settings =
        build_live_settings(TEST_REFRESH_SECONDS_NORMAL, TEST_UNREACHABLE_PROMETHEUS_URL);
    let conflict_cases = [
        (Status::Up, Status::Down, Status::Up),
        (Status::Down, Status::Up, Status::Down),
    ];
    for (explicit_status, inferred_status, expected_status) in conflict_cases {
        let graph = build_graph_with_containers(&[ContainerSpec {
            public_id: TEST_EXPLICIT_PRECEDENCE_A_ID,
            internal_id: TEST_EXPLICIT_PRECEDENCE_A_INTERNAL_ID,
            state: NodeState::Alive,
            on_demand: false,
            explicit_container_name: None,
            explicit_probe: Some(TEST_EXPLICIT_PROBE_KEY),
        }]);
        let prometheus = PrometheusData {
            probes: [
                (
                    TEST_EXPLICIT_PROBE_KEY.to_owned(),
                    build_probe_result(explicit_status, Some(TEST_SAMPLE_LATENCY_MILLIS)),
                ),
                (
                    TEST_EXPLICIT_PRECEDENCE_KEY.to_owned(),
                    build_probe_result(inferred_status, None),
                ),
            ]
            .into_iter()
            .collect(),
            ..PrometheusData::default()
        };
        let discovery = live::status::build_discovery(&graph, &prometheus, &settings);
        let probe = discovery
            .probes
            .get(TEST_EXPLICIT_PRECEDENCE_A_INTERNAL_ID)
            .unwrap();
        assert_eq!(probe.status, explicit_status);
        assert_eq!(probe.latency_ms, Some(TEST_SAMPLE_LATENCY_MILLIS));
        let tile = discovery
            .tiles
            .iter()
            .find(|tile| tile.id == TEST_EXPLICIT_PRECEDENCE_A_ID)
            .unwrap();
        assert_eq!(tile.status, expected_status);
        assert_eq!(tile.latency_ms, Some(TEST_SAMPLE_LATENCY_MILLIS));
    }
}

#[test]
fn check_explicit_probe_metadata_without_sample_does_not_fall_back_to_inferred() {
    let graph = build_graph_with_containers(&[ContainerSpec {
        public_id: TEST_EXPLICIT_PRECEDENCE_A_ID,
        internal_id: TEST_EXPLICIT_PRECEDENCE_A_INTERNAL_ID,
        state: NodeState::Alive,
        on_demand: false,
        explicit_container_name: None,
        explicit_probe: Some(TEST_EXPLICIT_MISSING_PROBE_KEY),
    }]);
    let prometheus = PrometheusData {
        probes: [(
            TEST_EXPLICIT_PRECEDENCE_KEY.to_owned(),
            build_probe_result(Status::Up, Some(TEST_SAMPLE_LATENCY_MILLIS)),
        )]
        .into_iter()
        .collect(),
        ..PrometheusData::default()
    };
    let settings =
        build_live_settings(TEST_REFRESH_SECONDS_NORMAL, TEST_UNREACHABLE_PROMETHEUS_URL);
    let discovery = live::status::build_discovery(&graph, &prometheus, &settings);
    assert!(!discovery
        .probes
        .contains_key(TEST_EXPLICIT_PRECEDENCE_A_INTERNAL_ID));
    let tile = discovery
        .tiles
        .iter()
        .find(|tile| tile.id == TEST_EXPLICIT_PRECEDENCE_A_ID)
        .unwrap();
    assert_eq!(tile.status, Status::Unknown);
    assert!(discovery.warnings.iter().any(|warning| {
        warning.contains("blackbox probe key") && warning.contains(TEST_EXPLICIT_PRECEDENCE_KEY)
    }));
}

#[test]
fn check_duplicate_public_id_live_status_is_keyed_by_internal_id() {
    let graph = build_duplicate_status_graph();
    let prometheus = PrometheusData {
        host_seen: [TEST_HOST_ID.to_owned()].into_iter().collect(),
        ..PrometheusData::default()
    };
    let settings =
        build_live_settings(TEST_REFRESH_SECONDS_NORMAL, TEST_UNREACHABLE_PROMETHEUS_URL);
    let discovery = live::status::build_discovery(&graph, &prometheus, &settings);
    assert_eq!(
        discovery.node_states.get(TEST_DUPLICATE_STATUS_INTERNAL_A),
        Some(&Status::Up)
    );
    assert_eq!(
        discovery.node_states.get(TEST_DUPLICATE_STATUS_INTERNAL_B),
        Some(&Status::Stopped)
    );
    let snapshot =
        live::status::build_snapshot(&discovery, Some(&graph), None, TEST_REFRESH_SECONDS_NORMAL);
    assert_eq!(snapshot["nodes"][TEST_DUPLICATE_STATUS_INTERNAL_A], "up");
    assert_eq!(
        snapshot["nodes"][TEST_DUPLICATE_STATUS_INTERNAL_B],
        "stopped"
    );
    let services = snapshot["services"].as_array().unwrap();
    assert_eq!(services.len(), 2);
    assert!(services.iter().all(|s| s["id"] == TEST_DUPLICATE_STATUS_ID));
    assert!(services
        .iter()
        .any(|s| s["internal_id"] == TEST_DUPLICATE_STATUS_INTERNAL_A));
    assert!(services
        .iter()
        .any(|s| s["internal_id"] == TEST_DUPLICATE_STATUS_INTERNAL_B));
}

#[test]
fn check_duplicate_public_id_hosts_keep_labels_and_containers_separate() {
    let graph = build_duplicate_host_live_graph();
    let discovery = build_container_discovery(
        &graph,
        &[
            (
                TEST_DUPLICATE_LIVE_HOST_LABEL_A,
                TEST_ALPHA_CONTAINER_NAME,
                build_running_sample(),
            ),
            (
                TEST_DUPLICATE_LIVE_HOST_LABEL_B,
                TEST_BETA_CONTAINER_NAME,
                build_restarting_sample(),
            ),
        ],
    );

    let host_a = find_host(&discovery, TEST_DUPLICATE_LIVE_HOST_INTERNAL_A);
    let host_b = find_host(&discovery, TEST_DUPLICATE_LIVE_HOST_INTERNAL_B);
    for (host, status) in [(host_a, Status::Up), (host_b, Status::Down)] {
        assert_eq!(host.id, TEST_DUPLICATE_LIVE_HOST_ID);
        assert_eq!(host.status, status);
        assert!(host.monitored);
    }

    assert_container_tile(
        find_tile(&discovery, TEST_DUPLICATE_LIVE_CONTAINER_INTERNAL_A),
        TEST_DUPLICATE_LIVE_HOST_INTERNAL_A,
        Status::Up,
        TEST_ALPHA_CONTAINER_NAME,
        Some(CONTAINER_STATE_RUNNING),
    );
    assert_container_tile(
        find_tile(&discovery, TEST_DUPLICATE_LIVE_CONTAINER_INTERNAL_B),
        TEST_DUPLICATE_LIVE_HOST_INTERNAL_B,
        Status::Down,
        TEST_BETA_CONTAINER_NAME,
        Some(CONTAINER_STATE_RESTARTING),
    );
    for (host_internal_id, expected_status) in [
        (TEST_DUPLICATE_LIVE_HOST_INTERNAL_A, Status::Up),
        (TEST_DUPLICATE_LIVE_HOST_INTERNAL_B, Status::Down),
    ] {
        assert_eq!(
            discovery.node_states.get(host_internal_id),
            Some(&expected_status)
        );
    }
    assert_no_warnings(&discovery);

    let snapshot =
        live::status::build_snapshot(&discovery, Some(&graph), None, TEST_REFRESH_SECONDS_NORMAL);
    for (container_internal_id, host_internal_id, status) in [
        (
            TEST_DUPLICATE_LIVE_CONTAINER_INTERNAL_A,
            TEST_DUPLICATE_LIVE_HOST_INTERNAL_A,
            "up",
        ),
        (
            TEST_DUPLICATE_LIVE_CONTAINER_INTERNAL_B,
            TEST_DUPLICATE_LIVE_HOST_INTERNAL_B,
            "down",
        ),
    ] {
        assert_snapshot_service(&snapshot, container_internal_id, host_internal_id, status);
    }
}

#[test]
fn explicit_host_label_wins_over_earlier_inferred_host_label() {
    let graph = build_host_label_graph(
        &[
            build_host_spec(
                TEST_EXPLICIT_HOST_ID,
                TEST_EXPLICIT_HOST_INTERNAL_A,
                None,
                &[],
            ),
            build_host_spec(
                TEST_EXPLICIT_HOST_ID,
                TEST_EXPLICIT_HOST_INTERNAL_B,
                Some(TEST_EXPLICIT_HOST_ID),
                &[],
            ),
        ],
        &[
            build_hosted_container_spec(
                TEST_EXPLICIT_HOST_INTERNAL_A,
                TEST_EXPLICIT_HOST_CONTAINER_ID_A,
                TEST_EXPLICIT_HOST_CONTAINER_INTERNAL_A,
            ),
            build_hosted_container_spec(
                TEST_EXPLICIT_HOST_INTERNAL_B,
                TEST_EXPLICIT_HOST_CONTAINER_ID_B,
                TEST_EXPLICIT_HOST_CONTAINER_INTERNAL_B,
            ),
        ],
    );
    let discovery = build_container_discovery(
        &graph,
        &[(
            TEST_EXPLICIT_HOST_ID,
            TEST_ALPHA_CONTAINER_NAME,
            build_running_sample(),
        )],
    );

    assert!(!find_host(&discovery, TEST_EXPLICIT_HOST_INTERNAL_A).monitored);
    assert!(find_host(&discovery, TEST_EXPLICIT_HOST_INTERNAL_B).monitored);
    let tile_a = find_tile(&discovery, TEST_EXPLICIT_HOST_CONTAINER_INTERNAL_A);
    assert_eq!(tile_a.status, Status::Unknown);
    assert_eq!(tile_a.containers[0].state, None);
    assert_container_tile(
        find_tile(&discovery, TEST_EXPLICIT_HOST_CONTAINER_INTERNAL_B),
        TEST_EXPLICIT_HOST_INTERNAL_B,
        Status::Up,
        TEST_ALPHA_CONTAINER_NAME,
        Some(CONTAINER_STATE_RUNNING),
    );
    assert_no_warnings(&discovery);
}

#[test]
fn colliding_inferred_host_labels_are_rejected_as_ambiguous() {
    let graph = build_host_label_graph(
        &[
            build_host_spec(
                TEST_FALLBACK_HOST_ID,
                TEST_FALLBACK_HOST_INTERNAL_A,
                None,
                &[],
            ),
            build_host_spec(
                TEST_FALLBACK_HOST_ID,
                TEST_FALLBACK_HOST_INTERNAL_B,
                None,
                &[],
            ),
        ],
        &[
            build_hosted_container_spec(
                TEST_FALLBACK_HOST_INTERNAL_A,
                TEST_FALLBACK_CONTAINER_ID_A,
                TEST_FALLBACK_CONTAINER_INTERNAL_A,
            ),
            build_hosted_container_spec(
                TEST_FALLBACK_HOST_INTERNAL_B,
                TEST_FALLBACK_CONTAINER_ID_B,
                TEST_FALLBACK_CONTAINER_INTERNAL_B,
            ),
        ],
    );
    let discovery = build_container_discovery(
        &graph,
        &[
            (
                TEST_FALLBACK_HOST_ID,
                TEST_ALPHA_CONTAINER_NAME,
                build_restarting_sample(),
            ),
            (
                TEST_FALLBACK_HOST_ID,
                TEST_BETA_CONTAINER_NAME,
                build_running_sample(),
            ),
        ],
    );

    for host_internal_id in [TEST_FALLBACK_HOST_INTERNAL_A, TEST_FALLBACK_HOST_INTERNAL_B] {
        assert!(!find_host(&discovery, host_internal_id).monitored);
    }
    for container_internal_id in [
        TEST_FALLBACK_CONTAINER_INTERNAL_A,
        TEST_FALLBACK_CONTAINER_INTERNAL_B,
    ] {
        let tile = find_tile(&discovery, container_internal_id);
        assert_eq!(tile.status, Status::Unknown);
        assert_eq!(tile.containers[0].state, None);
    }
    assert!(has_warning_containing(&discovery, TEST_FALLBACK_HOST_ID));
}

#[test]
fn colliding_explicit_host_labels_are_rejected_as_ambiguous() {
    let graph = build_host_label_graph(
        &[
            build_host_spec(
                TEST_EXPLICIT_HOST_ID,
                TEST_EXPLICIT_HOST_INTERNAL_A,
                Some(TEST_EXPLICIT_HOST_ID),
                &[],
            ),
            build_host_spec(
                TEST_EXPLICIT_HOST_ID,
                TEST_EXPLICIT_HOST_INTERNAL_B,
                Some(TEST_EXPLICIT_HOST_ID),
                &[],
            ),
        ],
        &[],
    );
    let discovery = build_discovery(
        &graph,
        &PrometheusData {
            host_seen: [TEST_EXPLICIT_HOST_ID.to_owned()].into_iter().collect(),
            ..PrometheusData::default()
        },
    );

    for host_internal_id in [TEST_EXPLICIT_HOST_INTERNAL_A, TEST_EXPLICIT_HOST_INTERNAL_B] {
        assert!(!find_host(&discovery, host_internal_id).monitored);
    }
    assert!(has_warning_containing(&discovery, TEST_EXPLICIT_HOST_ID));
}

#[test]
fn explicit_host_label_does_not_block_other_host_inferred_label() {
    let graph = build_shared_alias_host_label_graph();
    let discovery = build_container_discovery(
        &graph,
        &[
            (
                TEST_EXPLICIT_LABEL_HOST_PROMETHEUS_LABEL,
                TEST_ALPHA_CONTAINER_NAME,
                build_running_sample(),
            ),
            (
                TEST_EXPLICIT_PRECEDENCE_KEY,
                TEST_BETA_CONTAINER_NAME,
                build_restarting_sample(),
            ),
        ],
    );

    assert_monitored_host(
        find_host(&discovery, TEST_EXPLICIT_LABEL_HOST_INTERNAL),
        Status::Up,
    );
    assert_monitored_host(
        find_host(&discovery, TEST_INFERRED_LABEL_HOST_INTERNAL),
        Status::Up,
    );
    assert_container_tile(
        find_tile(&discovery, TEST_EXPLICIT_LABEL_CONTAINER_INTERNAL),
        TEST_EXPLICIT_LABEL_HOST_INTERNAL,
        Status::Up,
        TEST_ALPHA_CONTAINER_NAME,
        Some(CONTAINER_STATE_RUNNING),
    );
    assert_container_tile(
        find_tile(&discovery, TEST_INFERRED_LABEL_CONTAINER_INTERNAL),
        TEST_INFERRED_LABEL_HOST_INTERNAL,
        Status::Down,
        TEST_BETA_CONTAINER_NAME,
        Some(CONTAINER_STATE_RESTARTING),
    );
    assert_no_warnings(&discovery);
}

#[test]
fn alias_only_host_presence_marks_host_and_container_up() {
    let graph = build_alias_host_graph();
    let prometheus = PrometheusData {
        containers: [(
            (
                TEST_HOST_ALIAS.to_owned(),
                TEST_WEB_CONTAINER_NAME.to_owned(),
            ),
            build_running_sample(),
        )]
        .into_iter()
        .collect(),
        host_seen: [TEST_HOST_ALIAS.to_owned()].into_iter().collect(),
        ..PrometheusData::default()
    };
    let settings =
        build_live_settings(TEST_REFRESH_SECONDS_NORMAL, TEST_UNREACHABLE_PROMETHEUS_URL);
    let discovery = live::status::build_discovery(&graph, &prometheus, &settings);

    let host = discovery
        .hosts
        .iter()
        .find(|host| host.internal_id == TEST_HOST_INTERNAL_ID)
        .unwrap();
    assert!(host.monitored);
    assert_eq!(host.status, Status::Up);
    assert!(host.error.is_none());

    let tile = discovery
        .tiles
        .iter()
        .find(|tile| tile.internal_id == TEST_WEB_INTERNAL_ID)
        .unwrap();
    assert_eq!(tile.status, Status::Up);
    assert_eq!(tile.containers[0].name, TEST_WEB_CONTAINER_NAME);
    assert_eq!(
        tile.containers[0].state.as_deref(),
        Some(CONTAINER_STATE_RUNNING)
    );
    assert!(discovery.warnings.is_empty(), "{:?}", discovery.warnings);
}

#[tokio::test]
async fn parse_raw_prometheus_query_fixture_through_client() {
    let prometheus = Arc::new(MockPrometheus::default());
    prometheus.serve_raw_query_fixture(
        PROMETHEUS_QUERY_CONTAINER_RUNNING,
        PROMETHEUS_QUERY_FIXTURE_PATH,
    );
    let (listener, address) = bind_test_listener().await;
    let app = prometheus.build_router();
    let task = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    let data = fetch_prometheus_data(&build_text_client(), &format!("{URL_HTTP_PREFIX}{address}"))
        .await
        .unwrap();

    assert_eq!(data.containers.len(), 1);
    let sample = data
        .containers
        .get(&(TEST_HOST_ID.to_owned(), TEST_WEB_CONTAINER_NAME.to_owned()))
        .expect("raw fixture container sample");
    assert_eq!(sample.state, CONTAINER_STATE_RUNNING);
    assert_eq!(sample.health, None);
    task.abort();
}

#[test]
fn alias_only_host_absence_marks_host_and_container_unhealthy() {
    let graph = build_alias_host_graph();
    let prometheus = PrometheusData {
        host_missing: [TEST_HOST_ALIAS.to_owned()].into_iter().collect(),
        ..PrometheusData::default()
    };
    let settings =
        build_live_settings(TEST_REFRESH_SECONDS_NORMAL, TEST_UNREACHABLE_PROMETHEUS_URL);
    let discovery = live::status::build_discovery(&graph, &prometheus, &settings);

    let host = discovery
        .hosts
        .iter()
        .find(|host| host.internal_id == TEST_HOST_INTERNAL_ID)
        .unwrap();
    assert!(host.monitored);
    assert_eq!(host.status, Status::Stale);
    assert_eq!(
        host.error.as_deref(),
        Some(HOST_ERROR_ALIVE_MISSING_PROMETHEUS)
    );

    let tile = discovery
        .tiles
        .iter()
        .find(|tile| tile.internal_id == TEST_WEB_INTERNAL_ID)
        .unwrap();
    assert_eq!(tile.status, Status::Stale);
    assert_eq!(tile.local_status, Status::Stale);
    assert_eq!(tile.containers[0].state, None);
    assert!(discovery.warnings.is_empty(), "{:?}", discovery.warnings);
}

struct AddressNodeSpec<'a> {
    internal_id: &'a str,
    public_id: &'a str,
    kind: &'a str,
    public_url: Option<&'a str>,
    mesh_url: Option<&'a str>,
    lan_url: Option<&'a str>,
    legacy_local_url: Option<&'a str>,
    explicit_local_kind: Option<&'a str>,
}

fn build_address_separation_graph(nodes_spec: &[AddressNodeSpec<'_>]) -> Graph {
    let mut nodes = vec![WireNode {
        id: TEST_HOST_INTERNAL_ID.to_owned(),
        public_id: TEST_HOST_ID.to_owned(),
        aliases: Vec::new(),
        kind: NODE_KIND_MACHINE.to_owned(),
        state: NodeState::Alive,
        reporter: None,
        metadata: BTreeMap::from([
            (
                METADATA_KEYS_PUBLIC[0].to_owned(),
                Value::from(TEST_HOST_PUBLIC_IP),
            ),
            (
                METADATA_KEYS_MESH[0].to_owned(),
                Value::from(TEST_HOST_MESH_IP),
            ),
            (
                METADATA_KEYS_LAN[0].to_owned(),
                Value::from(TEST_HOST_LAN_IP),
            ),
        ]),
    }];
    let mut edges = Vec::new();
    for spec in nodes_spec {
        let mut metadata = BTreeMap::new();
        if let Some(public_url) = spec.public_url {
            metadata.insert(
                METADATA_KEYS_EXTERNAL_URL[0].to_owned(),
                Value::from(public_url),
            );
        }
        if let Some(mesh_url) = spec.mesh_url {
            metadata.insert(METADATA_KEYS_MESH_URL[0].to_owned(), Value::from(mesh_url));
        }
        if let Some(lan_url) = spec.lan_url {
            metadata.insert(METADATA_KEYS_LAN_URL[0].to_owned(), Value::from(lan_url));
        }
        if let Some(legacy_local_url) = spec.legacy_local_url {
            metadata.insert(
                METADATA_KEYS_LOCAL_URL[0].to_owned(),
                Value::from(legacy_local_url),
            );
        }
        if let Some(local_kind) = spec.explicit_local_kind {
            metadata.insert(
                METADATA_KEYS_LOCAL_KIND[0].to_owned(),
                Value::from(local_kind),
            );
        }
        nodes.push(WireNode {
            id: spec.internal_id.to_owned(),
            public_id: spec.public_id.to_owned(),
            aliases: Vec::new(),
            kind: spec.kind.to_owned(),
            state: NodeState::Alive,
            reporter: None,
            metadata,
        });
        edges.push(Edge {
            from: TEST_HOST_INTERNAL_ID.to_owned(),
            to: spec.internal_id.to_owned(),
            kind: EdgeKind::Hosts,
            note: None,
        });
    }
    let wire = WireGraph {
        revision: TEST_GRAPH_REVISION.to_owned(),
        nodes,
        edges,
        violations: Vec::new(),
    };
    Graph::build_from_otti(&wire).0
}

#[test]
fn host_and_service_addresses_separate_public_mesh_and_lan() {
    let graph = build_address_separation_graph(&[
        AddressNodeSpec {
            internal_id: TEST_WEB_INTERNAL_ID,
            public_id: TEST_WEB_ID,
            kind: NODE_KIND_CONTAINER,
            public_url: None,
            mesh_url: None,
            lan_url: Some(TEST_LOCAL_LAN_URL),
            legacy_local_url: None,
            explicit_local_kind: None,
        },
        AddressNodeSpec {
            internal_id: TEST_LOCAL_MESH_HTTP_INTERNAL_ID,
            public_id: TEST_LOCAL_MESH_HTTP_ID,
            kind: NODE_KIND_CONTAINER,
            public_url: None,
            mesh_url: Some(TEST_LOCAL_MESH_URL),
            lan_url: None,
            legacy_local_url: None,
            explicit_local_kind: None,
        },
        AddressNodeSpec {
            internal_id: TEST_LOCAL_MESH_SOCKET_INTERNAL_ID,
            public_id: TEST_LOCAL_MESH_SOCKET_ID,
            kind: NODE_KIND_CONTAINER,
            public_url: None,
            mesh_url: None,
            lan_url: None,
            legacy_local_url: Some(TEST_LOCAL_MESH_SOCKET),
            explicit_local_kind: None,
        },
        AddressNodeSpec {
            internal_id: TEST_LOCAL_LAN_SOCKET_INTERNAL_ID,
            public_id: TEST_LOCAL_LAN_SOCKET_ID,
            kind: NODE_KIND_CONTAINER,
            public_url: None,
            mesh_url: None,
            lan_url: None,
            legacy_local_url: Some(TEST_LOCAL_LAN_SOCKET),
            explicit_local_kind: None,
        },
        AddressNodeSpec {
            internal_id: TEST_LOCAL_SMB_INTERNAL_ID,
            public_id: TEST_LOCAL_SMB_ID,
            kind: NODE_KIND_SERVICE,
            public_url: None,
            mesh_url: None,
            lan_url: None,
            legacy_local_url: Some(TEST_LOCAL_SMB_URL),
            explicit_local_kind: None,
        },
        AddressNodeSpec {
            internal_id: TEST_LOCAL_EXPLICIT_MESH_INTERNAL_ID,
            public_id: TEST_LOCAL_EXPLICIT_MESH_ID,
            kind: NODE_KIND_CONTAINER,
            public_url: None,
            mesh_url: None,
            lan_url: None,
            legacy_local_url: Some(TEST_LOCAL_EXPLICIT_MESH_URL),
            explicit_local_kind: Some(LOCAL_KIND_MESH),
        },
        AddressNodeSpec {
            internal_id: TEST_DUAL_REACHABILITY_INTERNAL_ID,
            public_id: TEST_DUAL_REACHABILITY_ID,
            kind: NODE_KIND_CONTAINER,
            public_url: Some(TEST_PUBLIC_SERVICE_URL),
            mesh_url: Some(TEST_LOCAL_MESH_URL),
            lan_url: Some(TEST_LOCAL_LAN_URL),
            legacy_local_url: None,
            explicit_local_kind: None,
        },
        AddressNodeSpec {
            internal_id: TEST_INTERNAL_ONLY_INTERNAL_ID,
            public_id: TEST_INTERNAL_ONLY_ID,
            kind: NODE_KIND_CONTAINER,
            public_url: None,
            mesh_url: None,
            lan_url: None,
            legacy_local_url: None,
            explicit_local_kind: None,
        },
    ]);
    let discovery = build_discovery(&graph, &PrometheusData::default());

    let host = find_host(&discovery, TEST_HOST_INTERNAL_ID);
    assert_eq!(host.public.as_deref(), Some(TEST_HOST_PUBLIC_IP));
    assert_eq!(host.mesh.as_deref(), Some(TEST_HOST_MESH_IP));
    assert_eq!(host.lan.as_deref(), Some(TEST_HOST_LAN_IP));

    let expectations = [
        (
            TEST_WEB_INTERNAL_ID,
            None,
            None,
            Some(TEST_LOCAL_LAN_URL),
            ACCESS_LAN,
        ),
        (
            TEST_LOCAL_MESH_HTTP_INTERNAL_ID,
            None,
            Some(TEST_LOCAL_MESH_URL),
            None,
            ACCESS_MESH,
        ),
        (
            TEST_LOCAL_MESH_SOCKET_INTERNAL_ID,
            None,
            Some(TEST_LOCAL_MESH_SOCKET),
            None,
            ACCESS_MESH,
        ),
        (
            TEST_LOCAL_LAN_SOCKET_INTERNAL_ID,
            None,
            None,
            Some(TEST_LOCAL_LAN_SOCKET),
            ACCESS_LAN,
        ),
        (
            TEST_LOCAL_SMB_INTERNAL_ID,
            None,
            None,
            Some(TEST_LOCAL_SMB_URL),
            ACCESS_LAN,
        ),
        (
            TEST_LOCAL_EXPLICIT_MESH_INTERNAL_ID,
            None,
            Some(TEST_LOCAL_EXPLICIT_MESH_URL),
            None,
            ACCESS_MESH,
        ),
        (
            TEST_DUAL_REACHABILITY_INTERNAL_ID,
            Some(TEST_PUBLIC_SERVICE_URL),
            Some(TEST_LOCAL_MESH_URL),
            Some(TEST_LOCAL_LAN_URL),
            ACCESS_PUBLIC,
        ),
        (
            TEST_INTERNAL_ONLY_INTERNAL_ID,
            None,
            None,
            None,
            ACCESS_PRIVATE,
        ),
    ];
    let snapshot =
        live::status::build_snapshot(&discovery, Some(&graph), None, TEST_REFRESH_SECONDS_NORMAL);
    let snapshot_host = snapshot[TEST_JSON_FIELD_HOSTS]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry[TEST_JSON_FIELD_INTERNAL_ID] == TEST_HOST_INTERNAL_ID)
        .unwrap();
    assert_eq!(snapshot_host[TEST_JSON_FIELD_PUBLIC], TEST_HOST_PUBLIC_IP);
    assert_eq!(snapshot_host[TEST_JSON_FIELD_MESH], TEST_HOST_MESH_IP);
    assert_eq!(snapshot_host[TEST_JSON_FIELD_LAN], TEST_HOST_LAN_IP);

    for (internal_id, expected_public, expected_mesh, expected_lan, expected_access) in expectations
    {
        let tile = find_tile(&discovery, internal_id);
        assert_eq!(
            tile.external.first().map(|external| external.url.as_str()),
            expected_public
        );
        assert_eq!(tile.mesh_url.as_deref(), expected_mesh);
        assert_eq!(tile.lan_url.as_deref(), expected_lan);
        assert_eq!(tile.access, expected_access);

        let snapshot_tile = snapshot[TEST_JSON_FIELD_SERVICES]
            .as_array()
            .unwrap()
            .iter()
            .find(|entry| entry[TEST_JSON_FIELD_INTERNAL_ID] == internal_id)
            .unwrap();
        assert_eq!(
            snapshot_tile[TEST_JSON_FIELD_EXTERNAL_URL].as_str(),
            expected_public
        );
        assert_eq!(
            snapshot_tile[TEST_JSON_FIELD_MESH_URL].as_str(),
            expected_mesh
        );
        assert_eq!(
            snapshot_tile[TEST_JSON_FIELD_LAN_URL].as_str(),
            expected_lan
        );
        assert_eq!(snapshot_tile[TEST_JSON_FIELD_ACCESS], expected_access);
    }
}
