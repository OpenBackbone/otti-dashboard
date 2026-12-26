//! Build live tiles and node statuses from the Otti graph and observability data.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::net::{IpAddr, SocketAddr};

use chrono::{DateTime, Utc};
use reqwest::Url;
use serde::Serialize;
use serde_json::Value;

use super::prom::{ContainerSample, PrometheusData};
use super::{Discovery, ProbeResult, Settings, Status};
use crate::constant::{
    ACCESS_LAN, ACCESS_MESH, ACCESS_MFA, ACCESS_MFA_VALUES, ACCESS_NATIVE, ACCESS_PRIVATE,
    ACCESS_PUBLIC, BOOLEAN_ONE_TEXT, BOOLEAN_TRUE_TEXT, COMPOSE_PROJECT_DEFAULT,
    COMPOSE_SEPARATORS, CONTAINER_HEALTH_UNHEALTHY, CONTAINER_STATE_CREATED, CONTAINER_STATE_DEAD,
    CONTAINER_STATE_EXITED, CONTAINER_STATE_PAUSED, CONTAINER_STATE_RESTARTING,
    CONTAINER_STATE_RUNNING, CONTAINER_WRAPPER_SUFFIXES, DEFAULT_LINK_LABEL, DEFAULT_ROUTE_PATH,
    EDGE_KIND_ROUTES_TO, GRAFANA_CONTAINER_QUERY_PARAM, GRAFANA_DASHBOARD_PATH_PREFIX,
    GRAFANA_HOST_QUERY_PARAM, HOST_ERROR_ALIVE_MISSING_PROMETHEUS, HOST_ERROR_LIVENESS_PREFIX,
    HOST_ERROR_STATE_PREFIX, HOST_PORT_SEPARATOR, IPV6_CLOSE_BRACKET, IPV6_OPEN_BRACKET,
    LOCAL_KIND_MESH, METADATA_KEYS_ACCESS_SCOPE, METADATA_KEYS_CONTAINER_NAME,
    METADATA_KEYS_DISPLAY_NAME, METADATA_KEYS_EXTERNAL_URL, METADATA_KEYS_HOST_LABEL,
    METADATA_KEYS_HOST_NAME, METADATA_KEYS_LAN, METADATA_KEYS_LAN_URL, METADATA_KEYS_LOCAL_KIND,
    METADATA_KEYS_LOCAL_URL, METADATA_KEYS_MESH, METADATA_KEYS_MESH_BOOL, METADATA_KEYS_MESH_URL,
    METADATA_KEYS_NOTE, METADATA_KEYS_ON_DEMAND, METADATA_KEYS_PROBE, METADATA_KEYS_PUBLIC,
    METADATA_KEYS_ROUTE_ACCESS_MODE, METADATA_KEYS_ROUTE_PATH, METADATA_KEYS_ROUTE_URL,
    METADATA_KEYS_TIER, METADATA_KEY_LINKS, METADATA_KEY_LINK_LABEL, METADATA_KEY_LINK_URL,
    METADATA_KEY_NAME, NODE_KIND_CONTAINER, NODE_KIND_DEVICE, NODE_KIND_HOST, NODE_KIND_MACHINE,
    NODE_KIND_ROUTE, NODE_KIND_SERVICE, NODE_KIND_VM, NODE_STATE_ALIVE, NODE_STATE_CONFLICT,
    NODE_STATE_LOST, NODE_STATE_STOPPED, NODE_STATE_UNKNOWN, PATH_SEPARATOR, ROUTE_PROBE_PREFIX,
    STALENESS_GRACE_SECONDS, STALENESS_REFRESH_MULTIPLIER, URL_HTTPS_PREFIX, URL_SCHEME_SEPARATOR,
    WARNING_UNMATCHED_CONTAINER_HOST_SEPARATOR, WARNING_UNMATCHED_CONTAINER_PREFIX,
    WARNING_UNMATCHED_CONTAINER_SUFFIX,
};
use crate::graph::{Graph, Node};
use crate::otti::wire::NodeState;

/// External route attached to a tile.
#[derive(Debug, Clone, Serialize)]
pub struct External {
    /// External URL.
    pub url: String,
    /// `mfa`, `native`, or absent.
    pub access: Option<&'static str>,
    /// Route hostname (graph node id).
    pub route: Option<String>,
    /// Internal Otti ID of the route node, used for probe lookup.
    pub route_internal_id: Option<String>,
}

/// Live state of one Docker container sample.
#[derive(Debug, Clone, Serialize)]
pub struct ContainerLive {
    /// Public ID of the owning Otti container node.
    pub id: Option<String>,
    /// Prometheus container name or fallback display name.
    pub name: String,
    /// Host public ID.
    pub host: String,
    /// Raw container state.
    pub state: Option<String>,
    /// Docker health status, when known.
    pub health: Option<String>,
    /// Whether Prometheus reported no sample on a monitored host.
    pub missing: bool,
}

impl ContainerLive {
    /// Derives the container's status from its sample and on-demand flag.
    fn get_status(&self, on_demand: bool) -> Status {
        if self.missing {
            return Status::Missing;
        }
        derive_status_from_sample(self.state.as_deref(), self.health.as_deref(), on_demand)
    }
}

fn derive_status_from_sample(state: Option<&str>, health: Option<&str>, on_demand: bool) -> Status {
    match state {
        None => Status::Unknown,
        Some(CONTAINER_STATE_RUNNING) if health == Some(CONTAINER_HEALTH_UNHEALTHY) => {
            Status::Unhealthy
        }
        Some(CONTAINER_STATE_RUNNING) => Status::Up,
        Some(CONTAINER_STATE_RESTARTING) => Status::Down,
        Some(
            CONTAINER_STATE_EXITED
            | CONTAINER_STATE_DEAD
            | CONTAINER_STATE_CREATED
            | CONTAINER_STATE_PAUSED,
        ) if on_demand => Status::Idle,
        Some(
            CONTAINER_STATE_EXITED
            | CONTAINER_STATE_DEAD
            | CONTAINER_STATE_CREATED
            | CONTAINER_STATE_PAUSED,
        ) => Status::Stopped,
        Some(_) => Status::Unknown,
    }
}

/// Internal tile assembled during discovery.
#[derive(Debug, Clone)]
pub struct Tile {
    /// Public ID of the tile's node.
    pub id: String,
    /// Internal Otti ID of the tile's node.
    pub internal_id: String,
    /// Display name.
    pub name: String,
    /// Node kind.
    pub kind: String,
    /// Optional node tier.
    pub tier: Option<u8>,
    /// Host public IDs.
    pub hosts: Vec<String>,
    /// Host internal Otti ID, used for grouping without public-ID collisions.
    pub host_internal_id: Option<String>,
    /// Container samples backing the tile.
    pub containers: Vec<ContainerLive>,
    /// External routes attached to the tile.
    pub external: Vec<External>,
    /// Overlay mesh URL or address, when declared.
    pub mesh_url: Option<String>,
    /// LAN URL or address, when declared.
    pub lan_url: Option<String>,
    /// Whether the container is started on demand.
    pub on_demand: bool,
    /// Free-form note.
    pub note: Option<String>,
    /// Extra display links.
    pub links: Vec<(String, String)>,
    /// Grafana dashboard link, when configured.
    pub metrics_url: Option<String>,
    /// Rolled-up tile status.
    pub status: Status,
    /// Whether the tile has any issue.
    pub issue: bool,
    /// Local status before external route rollup.
    pub local_status: Status,
    /// Local probe latency in milliseconds.
    pub latency_ms: Option<u64>,
    /// Rolled-up external route status.
    pub external_status: Option<Status>,
    /// External probe latency in milliseconds.
    pub external_latency_ms: Option<u64>,
    /// Access mode shown for the tile.
    pub access: &'static str,
}

impl Tile {
    /// Reports whether the tile is stopped or idle.
    pub fn is_stopped(&self) -> bool {
        matches!(self.status, Status::Stopped | Status::Idle)
    }

    fn get_stale_since(&self) -> Option<DateTime<Utc>> {
        None
    }
}

/// Reachability of one machine or VM, from Otti liveness and Prometheus.
#[derive(Debug, Clone, Serialize)]
pub struct HostLive {
    /// Public ID of the host node.
    pub id: String,
    /// Internal Otti ID of the host node.
    pub internal_id: String,
    /// Host node kind.
    pub kind: String,
    /// Host display name.
    pub name: String,
    /// Parent host public ID, when nested.
    pub parent: Option<String>,
    /// Parent host internal Otti ID, used for grouping without public-ID collisions.
    pub parent_internal_id: Option<String>,
    /// Public address.
    pub public: Option<String>,
    /// Mesh address.
    pub mesh: Option<String>,
    /// LAN address.
    pub lan: Option<String>,
    /// Whether Prometheus monitors the host.
    pub monitored: bool,
    /// Host status.
    pub status: Status,
    /// Reason for a non-up status.
    pub error: Option<String>,
    /// Liveness state name from Otti.
    pub state: String,
}

/// Wire view of an external route probe on a tile.
#[derive(Debug, Clone, Serialize)]
pub struct ExternalView {
    /// External URL.
    pub url: String,
    /// Access mode.
    pub access: Option<&'static str>,
    /// Route hostname.
    pub route: Option<String>,
    /// Probe status.
    pub status: Status,
    /// Probe latency in milliseconds.
    pub latency_ms: Option<u64>,
}

/// Wire view of one container sample on a tile.
#[derive(Debug, Clone, Serialize)]
pub struct ContainerView {
    /// Container live fields.
    #[serde(flatten)]
    pub live: ContainerLive,
    /// Container status.
    pub status: Status,
}

/// Wire view of one tile served by `/api/status`.
#[derive(Debug, Clone, Serialize)]
pub struct TileView {
    /// Public ID of the tile's node.
    pub id: String,
    /// Internal Otti ID of the tile's node.
    pub internal_id: String,
    /// Display name.
    pub name: String,
    /// Node kind.
    pub kind: String,
    /// Whether the tile is modeled in Otti.
    pub modeled: bool,
    /// Optional node tier.
    pub tier: Option<u8>,
    /// Single host public ID, when there is exactly one.
    pub host: Option<String>,
    /// Host internal Otti ID, used for grouping without public-ID collisions.
    pub host_internal_id: Option<String>,
    /// Host public IDs.
    pub hosts: Vec<String>,
    /// Container samples with statuses.
    pub containers: Vec<ContainerView>,
    /// First public URL, when present.
    pub external_url: Option<String>,
    /// Public route probe views.
    pub externals: Vec<ExternalView>,
    /// Overlay mesh URL or address, when declared.
    pub mesh_url: Option<String>,
    /// LAN URL or address, when declared.
    pub lan_url: Option<String>,
    /// Access mode shown for the tile.
    pub access: &'static str,
    /// Rolled-up tile status.
    pub status: Status,
    /// Local status before external rollup.
    pub local_status: Status,
    /// Local probe latency in milliseconds.
    pub latency_ms: Option<u64>,
    /// External status.
    pub external_status: Option<Status>,
    /// External latency in milliseconds.
    pub external_latency_ms: Option<u64>,
    /// Whether a container is started on demand.
    pub on_demand: bool,
    /// Whether the tile has any issue.
    pub issue: bool,
    /// Time the tile became stale.
    pub stale_since: Option<DateTime<Utc>>,
    /// Grafana dashboard link, when configured.
    pub metrics_url: Option<String>,
    /// Free-form note.
    pub note: Option<String>,
    /// Extra display links.
    pub extra_links: Vec<LinkView>,
}

/// Wire view of one extra display link.
#[derive(Debug, Clone, Serialize)]
pub struct LinkView {
    /// Link label.
    pub label: String,
    /// Link URL.
    pub url: String,
}

/// Builds the Prometheus probe key for a route hostname.
pub fn build_route_probe_key(route: &str) -> String {
    format!("{ROUTE_PROBE_PREFIX}{route}")
}

/// Converts Otti node liveness into the liveness state name.
pub fn get_state_name(state: NodeState) -> &'static str {
    match state {
        NodeState::Alive => NODE_STATE_ALIVE,
        NodeState::Stopped => NODE_STATE_STOPPED,
        NodeState::Lost => NODE_STATE_LOST,
        NodeState::Unknown => NODE_STATE_UNKNOWN,
        NodeState::Conflict => NODE_STATE_CONFLICT,
    }
}

struct HostMapping {
    label_to_host: HashMap<String, String>,
    host_to_labels: HashMap<String, Vec<String>>,
}

impl HostMapping {
    fn build(graph: &Graph) -> Self {
        let mut hosts: Vec<&Node> = graph.nodes.iter().filter(|node| is_host(node)).collect();
        hosts.sort_by(|left, right| left.internal_id.cmp(&right.internal_id));
        let label_to_host = build_host_label_map(&hosts);
        let host_to_labels = hosts
            .iter()
            .map(|node| {
                (
                    node.internal_id.clone(),
                    resolve_owned_host_labels(node, &label_to_host),
                )
            })
            .collect();
        Self {
            label_to_host,
            host_to_labels,
        }
    }

    fn get_host_internal_id(&self, label: &str) -> Option<String> {
        self.label_to_host.get(label).cloned()
    }

    fn get_owned_host_labels(&self, host_internal_id: &str) -> &[String] {
        self.host_to_labels
            .get(host_internal_id)
            .map_or(&[], Vec::as_slice)
    }

    fn is_host_monitored(&self, host_internal_id: &str, prometheus: &PrometheusData) -> bool {
        self.get_owned_host_labels(host_internal_id)
            .iter()
            .any(|label| {
                prometheus.host_seen.contains(label) || prometheus.host_missing.contains(label)
            })
    }

    fn is_host_missing(&self, host_internal_id: &str, prometheus: &PrometheusData) -> bool {
        self.get_owned_host_labels(host_internal_id)
            .iter()
            .any(|label| prometheus.host_missing.contains(label))
    }

    fn build_unmatched_hosts_warning(&self, prometheus: &PrometheusData) -> Option<String> {
        let mut unmatched: Vec<&String> = prometheus
            .host_seen
            .iter()
            .chain(prometheus.host_missing.iter())
            .filter(|label| !self.label_to_host.contains_key(*label))
            .collect();
        unmatched.sort();
        unmatched.dedup();
        if unmatched.is_empty() {
            return None;
        }
        let labels = unmatched
            .iter()
            .map(|label| format!("`{label}`"))
            .collect::<Vec<_>>()
            .join(", ");
        Some(format!(
            "Prometheus host label(s) have no matching Otti node (add `grafana` metadata): {labels}"
        ))
    }
}

struct ContainerIdParts<'a> {
    host: &'a str,
    project: &'a str,
    service: &'a str,
}

struct ContainerIndex {
    project_counts: BTreeMap<(String, String), usize>,
    samples: BTreeMap<(String, String), (String, ContainerSample)>,
}

impl ContainerIndex {
    fn build(
        graph: &Graph,
        host_mapping: &HostMapping,
        prometheus: &PrometheusData,
    ) -> (Self, Vec<String>) {
        let container_nodes: Vec<&Node> = graph
            .nodes
            .iter()
            .filter(|node| is_compose_container(node))
            .collect();
        let project_counts = count_project_containers(&container_nodes);
        let explicit_container_nodes: HashSet<String> = container_nodes
            .iter()
            .filter(|node| has_explicit_container_metadata(node))
            .map(|node| node.internal_id.clone())
            .collect();
        let mut explicit_matched_nodes = HashSet::new();
        let mut samples = BTreeMap::new();
        let mut claimed_containers = HashSet::new();
        let mut warned_containers = HashSet::new();
        let mut warnings = Vec::new();
        // Explicit metadata claims its container sample before any node may infer one.
        for ((host_label, prometheus_name), sample) in &prometheus.containers {
            let Some(host_internal_id) = host_mapping.get_host_internal_id(host_label) else {
                continue;
            };
            let matched = container_nodes
                .iter()
                .filter(|node| node.host_internal_id.as_deref() == Some(host_internal_id.as_str()))
                .find(|node| has_explicit_container_name(node, prometheus_name));
            let Some(node) = matched else {
                continue;
            };
            claimed_containers.insert((host_internal_id.clone(), prometheus_name.clone()));
            samples.insert(
                (host_internal_id, node.internal_id.clone()),
                (prometheus_name.clone(), sample.clone()),
            );
            explicit_matched_nodes.insert(node.internal_id.clone());
        }
        for ((host_label, prometheus_name), sample) in &prometheus.containers {
            let Some(host_internal_id) = host_mapping.get_host_internal_id(host_label) else {
                continue;
            };
            if claimed_containers.contains(&(host_internal_id.clone(), prometheus_name.clone())) {
                continue;
            }
            let matched = container_nodes
                .iter()
                .filter(|node| node.host_internal_id.as_deref() == Some(host_internal_id.as_str()))
                .filter(|node| !explicit_container_nodes.contains(&node.internal_id))
                .filter(|node| !explicit_matched_nodes.contains(&node.internal_id))
                .find(|node| {
                    let is_solo_project = is_solo_project_container(node, &project_counts);
                    check_inferred_container_name_match(node, prometheus_name, is_solo_project)
                });
            if let Some(node) = matched {
                samples.insert(
                    (host_internal_id, node.internal_id.clone()),
                    (prometheus_name.clone(), sample.clone()),
                );
                continue;
            }
            if warned_containers.insert((host_internal_id.clone(), prometheus_name.clone())) {
                warnings.push(format!(
                    "{WARNING_UNMATCHED_CONTAINER_PREFIX}{prometheus_name}{WARNING_UNMATCHED_CONTAINER_HOST_SEPARATOR}{host_label}{WARNING_UNMATCHED_CONTAINER_SUFFIX}"
                ));
            }
        }
        (
            Self {
                project_counts,
                samples,
            },
            warnings,
        )
    }

    fn is_solo_project(&self, node: &Node) -> bool {
        is_solo_project_container(node, &self.project_counts)
    }

    fn get_sample(&self, node: &Node) -> Option<&(String, ContainerSample)> {
        let host_internal_id = node.host_internal_id.as_deref()?;
        self.samples
            .get(&(host_internal_id.to_owned(), node.internal_id.clone()))
    }
}

struct RouteIndex<'a> {
    routes_by_target: BTreeMap<String, Vec<&'a Node>>,
    access_by_route: HashMap<String, Option<&'static str>>,
}

impl<'a> RouteIndex<'a> {
    fn build(graph: &'a Graph, node_by_id: &BTreeMap<&'a str, &'a Node>) -> Self {
        let mut routes_by_target: BTreeMap<String, Vec<&'a Node>> = BTreeMap::new();
        let mut access_by_route = HashMap::new();
        for edge in graph
            .edges
            .iter()
            .filter(|edge| edge.kind == EDGE_KIND_ROUTES_TO)
        {
            let Some(route) = node_by_id.get(edge.from_internal_id.as_str()) else {
                continue;
            };
            routes_by_target
                .entry(edge.to_internal_id.clone())
                .or_default()
                .push(*route);
            let access = extract_route_access_label(route, edge.label.as_deref());
            access_by_route.insert(route.id.clone(), access);
        }
        Self {
            routes_by_target,
            access_by_route,
        }
    }

    fn get_routes_for_target(&self, target_id: &str) -> &[&'a Node] {
        self.routes_by_target
            .get(target_id)
            .map_or(&[], Vec::as_slice)
    }

    fn get_access(&self, route_id: &str) -> Option<&'static str> {
        self.access_by_route.get(route_id).copied().flatten()
    }
}

struct TileContext<'context, 'graph> {
    prometheus: &'context PrometheusData,
    settings: &'context Settings,
    node_by_id: &'context BTreeMap<&'graph str, &'graph Node>,
    host_mapping: &'context HostMapping,
    host_statuses: &'context HashMap<String, Status>,
    mesh_hosts: &'context HashSet<String>,
    container_index: &'context ContainerIndex,
    node_probes: &'context HashMap<String, ProbeResult>,
    route_index: &'context RouteIndex<'graph>,
}

impl TileContext<'_, '_> {
    fn build_tile(&self, node: &Node) -> Tile {
        let host_id = node.host.clone();
        let host_internal_id = node.host_internal_id.clone();
        let host_stale = host_internal_id
            .as_deref()
            .and_then(|host_id| self.host_statuses.get(host_id))
            .is_some_and(|status| *status == Status::Stale);
        let host_monitored = host_internal_id.as_deref().is_some_and(|host_id| {
            self.host_mapping
                .is_host_monitored(host_id, self.prometheus)
        });
        let on_demand = get_metadata_bool(node, &METADATA_KEYS_ON_DEMAND);
        let name = get_display_name(node);
        let tier = get_metadata_string(node, &METADATA_KEYS_TIER)
            .and_then(|value| value.trim().parse::<u8>().ok());
        let (lan_url, mesh_url) = resolve_service_addresses(node, self.mesh_hosts);

        let (local_status, latency_ms, containers) = if is_compose_container(node) {
            self.build_container_local_state(
                node,
                host_id.as_deref(),
                host_stale,
                host_monitored,
                on_demand,
                &name,
            )
        } else {
            self.build_service_local_state(node, host_stale)
        };
        let (externals, external_status, external_latency_ms) =
            self.build_externals(node, local_status);
        let rolled = rollup_external_status(local_status, external_status);
        let issue = rolled.is_issue()
            || local_status.is_issue()
            || external_status.is_some_and(Status::is_issue);
        let access = get_tile_access(&externals, lan_url.as_deref(), mesh_url.as_deref());
        let host_node = node
            .host_internal_id
            .as_deref()
            .and_then(|host_id| self.node_by_id.get(host_id).copied());
        let container_name = self
            .container_index
            .get_sample(node)
            .map(|(prometheus_name, _)| prometheus_name.as_str())
            .unwrap_or(name.as_str());
        let metrics_url = build_metrics_url(self.settings, host_node, container_name);
        let links = extract_metadata_links(node);
        let note = get_metadata_string(node, &METADATA_KEYS_NOTE).map(str::to_owned);

        Tile {
            id: node.id.clone(),
            internal_id: node.internal_id.clone(),
            name,
            kind: node.kind.clone(),
            tier,
            hosts: host_id.iter().cloned().collect(),
            host_internal_id,
            containers,
            external: externals,
            mesh_url,
            lan_url,
            on_demand,
            note,
            links,
            metrics_url,
            status: rolled,
            issue,
            local_status,
            latency_ms,
            external_status,
            external_latency_ms,
            access,
        }
    }

    fn build_container_local_state(
        &self,
        node: &Node,
        host_id: Option<&str>,
        host_stale: bool,
        host_monitored: bool,
        on_demand: bool,
        name: &str,
    ) -> (Status, Option<u64>, Vec<ContainerLive>) {
        let prometheus_sample = self.container_index.get_sample(node);
        let sample = prometheus_sample.map(|(_, sample)| sample);
        let host_sample_missing = host_monitored && sample.is_none() && !host_stale;
        let (mut status, container_state, missing) = match node.state {
            NodeState::Alive => match sample {
                Some(sample) => (
                    derive_status_from_sample(
                        Some(&sample.state),
                        sample.health.as_deref(),
                        on_demand,
                    ),
                    Some(sample.state.clone()),
                    false,
                ),
                None if host_sample_missing => (Status::Missing, None, true),
                None => (Status::Unknown, None, false),
            },
            NodeState::Stopped => (
                if on_demand {
                    Status::Idle
                } else {
                    Status::Stopped
                },
                Some(NODE_STATE_STOPPED.to_owned()),
                false,
            ),
            NodeState::Lost | NodeState::Unknown => (Status::Unknown, None, false),
            NodeState::Conflict => (Status::Down, Some(NODE_STATE_CONFLICT.to_owned()), false),
        };
        if host_stale && matches!(status, Status::Down | Status::Unknown) {
            status = Status::Stale;
        }
        let (status, latency_ms) =
            apply_local_probe_rollup(status, self.node_probes.get(&node.internal_id));
        let health = sample.and_then(|sample| sample.health.clone());
        let container_live = ContainerLive {
            id: Some(node.id.clone()),
            name: prometheus_sample
                .map(|(prometheus_name, _)| prometheus_name.clone())
                .unwrap_or_else(|| name.to_owned()),
            host: host_id.unwrap_or_default().to_owned(),
            state: container_state,
            health,
            missing,
        };
        (status, latency_ms, vec![container_live])
    }

    fn build_service_local_state(
        &self,
        node: &Node,
        host_stale: bool,
    ) -> (Status, Option<u64>, Vec<ContainerLive>) {
        let probe = self.node_probes.get(&node.internal_id);
        let mut status = match probe {
            Some(probe) => probe.status,
            None => convert_node_state_to_status(node.state),
        };
        if host_stale
            && (probe.is_none()
                || matches!(status, Status::Down | Status::Unknown | Status::Unchecked))
        {
            status = Status::Stale;
        }
        let latency_ms = probe.and_then(|probe| probe.latency_ms);
        (status, latency_ms, Vec::new())
    }

    fn build_externals(
        &self,
        node: &Node,
        local_status: Status,
    ) -> (Vec<External>, Option<Status>, Option<u64>) {
        let mut externals: Vec<External> = self
            .route_index
            .get_routes_for_target(&node.internal_id)
            .iter()
            .map(|route| build_route_external(route, self.route_index))
            .collect();
        if let Some(url) = get_metadata_string(node, &METADATA_KEYS_EXTERNAL_URL) {
            externals.push(External {
                url: url.to_owned(),
                access: None,
                route: None,
                route_internal_id: None,
            });
        }
        self.rollup_externals(externals, local_status)
    }

    fn rollup_externals(
        &self,
        externals: Vec<External>,
        local_status: Status,
    ) -> (Vec<External>, Option<Status>, Option<u64>) {
        let stopped = is_stopped_status(local_status);
        let external_views: Vec<ExternalView> = externals
            .iter()
            .map(|external| build_external_view(external, self.node_probes, stopped))
            .collect();
        let external_status = (!stopped && !external_views.is_empty()).then(|| {
            external_views
                .iter()
                .map(|external| external.status)
                .max_by_key(|status| status.get_severity())
                .unwrap_or(Status::Unknown)
        });
        let external_latency_ms = external_views
            .first()
            .and_then(|external| external.latency_ms);
        (externals, external_status, external_latency_ms)
    }
}

/// Builds one live discovery from an Otti graph and Prometheus data.
pub fn build_discovery(
    graph: &Graph,
    prometheus: &PrometheusData,
    settings: &Settings,
) -> Discovery {
    let mut warnings = Vec::new();
    let node_by_id: BTreeMap<&str, &Node> = graph
        .nodes
        .iter()
        .map(|node| (node.internal_id.as_str(), node))
        .collect();
    let host_mapping = HostMapping::build(graph);
    if let Some(warning) = host_mapping.build_unmatched_hosts_warning(prometheus) {
        warnings.push(warning);
    }
    let hosts = build_hosts(graph, prometheus, &host_mapping);
    let host_statuses: HashMap<String, Status> = hosts
        .iter()
        .map(|host| (host.internal_id.clone(), host.status))
        .collect();
    let mesh_hosts = build_host_mesh_set(&hosts);
    let (container_index, container_warnings) =
        ContainerIndex::build(graph, &host_mapping, prometheus);
    warnings.extend(container_warnings);
    let (node_probes, probe_warnings) = build_node_probes(graph, prometheus, &container_index);
    warnings.extend(probe_warnings);
    let route_index = RouteIndex::build(graph, &node_by_id);
    let context = TileContext {
        prometheus,
        settings,
        node_by_id: &node_by_id,
        host_mapping: &host_mapping,
        host_statuses: &host_statuses,
        mesh_hosts: &mesh_hosts,
        container_index: &container_index,
        node_probes: &node_probes,
        route_index: &route_index,
    };
    let mut tiles = Vec::new();
    let mut node_states: HashMap<String, Status> = host_statuses.clone();
    for node in &graph.nodes {
        if is_host(node) {
            continue;
        }
        if node.kind == NODE_KIND_ROUTE {
            let route_status = node_probes
                .get(&node.internal_id)
                .map_or(Status::Unknown, |probe| probe.status);
            node_states.insert(node.internal_id.clone(), route_status);
            continue;
        }
        if is_device(node) {
            let base_status = convert_node_state_to_status(node.state);
            let (status, _) =
                apply_local_probe_rollup(base_status, node_probes.get(&node.internal_id));
            node_states.insert(node.internal_id.clone(), status);
            continue;
        }
        if !(is_compose_container(node) || is_service(node)) {
            node_states.insert(
                node.internal_id.clone(),
                convert_node_state_to_status(node.state),
            );
            continue;
        }
        let tile = context.build_tile(node);
        node_states.insert(node.internal_id.clone(), tile.status);
        tiles.push(tile);
    }
    Discovery {
        tiles,
        hosts,
        node_states,
        probes: node_probes,
        warnings,
        updated_at: Some(Utc::now()),
        graph_revision: Some(graph.revision.clone()).filter(|revision| !revision.is_empty()),
    }
}

fn build_hosts(
    graph: &Graph,
    prometheus: &PrometheusData,
    host_mapping: &HostMapping,
) -> Vec<HostLive> {
    graph
        .nodes
        .iter()
        .filter(|node| is_host(node))
        .map(|node| build_host_live(node, prometheus, host_mapping))
        .collect()
}

fn build_host_live(
    node: &Node,
    prometheus: &PrometheusData,
    host_mapping: &HostMapping,
) -> HostLive {
    let monitored = host_mapping.is_host_monitored(&node.internal_id, prometheus);
    let missing = host_mapping.is_host_missing(&node.internal_id, prometheus);
    let (status, error) = match node.state {
        NodeState::Alive if missing => (
            Status::Stale,
            Some(HOST_ERROR_ALIVE_MISSING_PROMETHEUS.to_owned()),
        ),
        NodeState::Alive => (Status::Up, None),
        NodeState::Stopped | NodeState::Conflict => (
            Status::Down,
            Some(format!(
                "{HOST_ERROR_LIVENESS_PREFIX}{}",
                get_state_name(node.state)
            )),
        ),
        NodeState::Lost | NodeState::Unknown => (
            Status::Unknown,
            Some(format!(
                "{HOST_ERROR_STATE_PREFIX}{}",
                get_state_name(node.state)
            )),
        ),
    };
    HostLive {
        id: node.id.clone(),
        internal_id: node.internal_id.clone(),
        kind: node.kind.clone(),
        name: get_display_name(node),
        parent: node.host.clone(),
        parent_internal_id: node.host_internal_id.clone(),
        public: get_metadata_string(node, &METADATA_KEYS_PUBLIC).map(str::to_owned),
        mesh: get_metadata_string(node, &METADATA_KEYS_MESH).map(str::to_owned),
        lan: get_metadata_string(node, &METADATA_KEYS_LAN).map(str::to_owned),
        monitored,
        status,
        error,
        state: get_state_name(node.state).to_owned(),
    }
}

fn build_node_probes(
    graph: &Graph,
    prometheus: &PrometheusData,
    container_index: &ContainerIndex,
) -> (HashMap<String, ProbeResult>, Vec<String>) {
    let probe_nodes: Vec<&Node> = graph
        .nodes
        .iter()
        .filter(|node| is_probe_target(node))
        .collect();
    let explicit_metadata_nodes: HashSet<String> = probe_nodes
        .iter()
        .filter(|node| !get_explicit_probe_identifiers(node).is_empty())
        .map(|node| node.internal_id.clone())
        .collect();
    let explicit_targets = build_explicit_probe_targets(&probe_nodes);
    let sorted_probes: BTreeMap<&String, &ProbeResult> = prometheus.probes.iter().collect();
    let mut probes = HashMap::new();
    let mut resolved_keys = HashSet::new();
    let mut explicit_matched_nodes = HashSet::new();
    let mut unmatched = Vec::new();
    for (key, result) in &sorted_probes {
        let probe_key = key.as_str();
        let Some(target) = resolve_explicit_probe_target(graph, &explicit_targets, probe_key)
        else {
            continue;
        };
        probes
            .entry(target.clone())
            .or_insert_with(|| (*result).clone());
        explicit_matched_nodes.insert(target);
        resolved_keys.insert(probe_key.to_owned());
    }
    let inferred_targets = build_inferred_probe_targets(
        &probe_nodes,
        &explicit_metadata_nodes,
        &explicit_matched_nodes,
        container_index,
    );
    for (key, result) in &sorted_probes {
        let probe_key = key.as_str();
        if resolved_keys.contains(probe_key) {
            continue;
        }
        let target = if probe_key.starts_with(ROUTE_PROBE_PREFIX) {
            None
        } else {
            inferred_targets.get(probe_key).cloned()
        };
        let Some(target) = target else {
            unmatched.push(probe_key.to_owned());
            continue;
        };
        probes.entry(target).or_insert_with(|| (*result).clone());
    }
    unmatched.sort();
    unmatched.dedup();
    let warnings = if unmatched.is_empty() {
        Vec::new()
    } else {
        let keys = unmatched
            .iter()
            .map(|key| format!("`{key}`"))
            .collect::<Vec<_>>()
            .join(", ");
        vec![format!(
            "blackbox probe key(s) have no matching Otti node: {keys}"
        )]
    };
    (probes, warnings)
}

fn build_explicit_probe_targets(probe_nodes: &[&Node]) -> HashMap<String, String> {
    let mut targets = HashMap::new();
    // Explicit metadata claims its probe key before any node may infer one.
    for node in probe_nodes {
        for key in get_explicit_probe_identifiers(node) {
            targets
                .entry(key)
                .or_insert_with(|| node.internal_id.clone());
        }
    }
    targets
}

fn build_inferred_probe_targets(
    probe_nodes: &[&Node],
    explicit_metadata_nodes: &HashSet<String>,
    explicit_matched_nodes: &HashSet<String>,
    container_index: &ContainerIndex,
) -> HashMap<String, String> {
    let mut targets = HashMap::new();
    for node in probe_nodes {
        if is_explicit_probe_node(node, explicit_metadata_nodes, explicit_matched_nodes) {
            continue;
        }
        for key in get_inferred_probe_identifiers(node) {
            targets
                .entry(key)
                .or_insert_with(|| node.internal_id.clone());
        }
    }
    for node in probe_nodes {
        if is_explicit_probe_node(node, explicit_metadata_nodes, explicit_matched_nodes) {
            continue;
        }
        if !is_compose_container(node) || !container_index.is_solo_project(node) {
            continue;
        }
        let Some(parts) = parse_container_id_parts(node) else {
            continue;
        };
        targets
            .entry(parts.project.to_owned())
            .or_insert_with(|| node.internal_id.clone());
    }
    targets
}

fn is_explicit_probe_node(
    node: &Node,
    explicit_metadata_nodes: &HashSet<String>,
    explicit_matched_nodes: &HashSet<String>,
) -> bool {
    explicit_metadata_nodes.contains(&node.internal_id)
        || explicit_matched_nodes.contains(&node.internal_id)
}

fn resolve_explicit_probe_target(
    graph: &Graph,
    explicit_targets: &HashMap<String, String>,
    key: &str,
) -> Option<String> {
    if let Some(route) = key.strip_prefix(ROUTE_PROBE_PREFIX) {
        return graph
            .nodes
            .iter()
            .find(|node| node.kind == NODE_KIND_ROUTE && node.id == route)
            .map(|node| node.internal_id.clone());
    }
    explicit_targets.get(key).cloned()
}

fn get_explicit_probe_identifiers(node: &Node) -> Vec<String> {
    let mut identifiers = Vec::new();
    for key in METADATA_KEYS_PROBE {
        let Some(value) = node.metadata.get(key).and_then(Value::as_str) else {
            continue;
        };
        push_unique_identifier(&mut identifiers, value);
    }
    identifiers
}

fn get_inferred_probe_identifiers(node: &Node) -> Vec<String> {
    let mut identifiers = Vec::new();
    push_unique_identifier(&mut identifiers, &node.id);
    if let Some(name) = get_metadata_string(node, &[METADATA_KEY_NAME]) {
        push_unique_identifier(&mut identifiers, name);
    }
    if let Some((_, last)) = node.id.rsplit_once(PATH_SEPARATOR) {
        push_unique_identifier(&mut identifiers, last);
    }
    for alias in &node.aliases {
        push_unique_identifier(&mut identifiers, alias);
    }
    identifiers
}

fn push_unique_identifier(identifiers: &mut Vec<String>, value: &str) {
    let value = value.trim();
    if value.is_empty() || identifiers.iter().any(|existing| existing == value) {
        return;
    }
    identifiers.push(value.to_owned());
}

fn count_project_containers(container_nodes: &[&Node]) -> BTreeMap<(String, String), usize> {
    let mut counts = BTreeMap::new();
    for node in container_nodes {
        let Some(parts) = parse_container_id_parts(node) else {
            continue;
        };
        let host = get_container_host(node, &parts).to_owned();
        *counts.entry((host, parts.project.to_owned())).or_insert(0) += 1;
    }
    counts
}

fn parse_container_id_parts(node: &Node) -> Option<ContainerIdParts<'_>> {
    let (host_and_project, service) = node.id.rsplit_once(PATH_SEPARATOR)?;
    let (host, project) = host_and_project.rsplit_once(PATH_SEPARATOR)?;
    if host.is_empty() || project.is_empty() || service.is_empty() {
        return None;
    }
    Some(ContainerIdParts {
        host,
        project,
        service,
    })
}

fn get_container_host<'a>(node: &'a Node, parts: &ContainerIdParts<'a>) -> &'a str {
    node.host_internal_id.as_deref().unwrap_or(parts.host)
}

fn is_solo_project_container(
    node: &Node,
    project_counts: &BTreeMap<(String, String), usize>,
) -> bool {
    let Some(parts) = parse_container_id_parts(node) else {
        return false;
    };
    if parts.project == COMPOSE_PROJECT_DEFAULT {
        return false;
    }
    let host = get_container_host(node, &parts).to_owned();
    project_counts.get(&(host, parts.project.to_owned())) == Some(&1)
}

fn check_inferred_container_name_match(
    node: &Node,
    prometheus_name: &str,
    is_solo_project: bool,
) -> bool {
    if prometheus_name == node.id {
        return true;
    }
    let service = get_last_node_id_segment(node);
    if prometheus_name == service {
        return true;
    }
    if get_metadata_string(node, &[METADATA_KEY_NAME]).is_some_and(|name| name == prometheus_name) {
        return true;
    }
    if matches_wrapper_suffix(service, prometheus_name) {
        return true;
    }
    let Some(parts) = parse_container_id_parts(node) else {
        return false;
    };
    if matches_compose_name(parts.project, parts.service, prometheus_name) {
        return true;
    }
    if is_solo_project
        && parts.project != COMPOSE_PROJECT_DEFAULT
        && prometheus_name == parts.project
    {
        return true;
    }
    false
}

fn has_explicit_container_name(node: &Node, prometheus_name: &str) -> bool {
    METADATA_KEYS_CONTAINER_NAME
        .iter()
        .any(|key| node.metadata.get(*key).and_then(Value::as_str) == Some(prometheus_name))
}

fn has_explicit_container_metadata(node: &Node) -> bool {
    METADATA_KEYS_CONTAINER_NAME.iter().any(|key| {
        node.metadata
            .get(*key)
            .and_then(Value::as_str)
            .is_some_and(|value| !value.trim().is_empty())
    })
}

fn matches_wrapper_suffix(service: &str, prometheus_name: &str) -> bool {
    CONTAINER_WRAPPER_SUFFIXES
        .iter()
        .any(|suffix| prometheus_name == format!("{service}{suffix}"))
}

fn matches_compose_name(project: &str, service: &str, prometheus_name: &str) -> bool {
    for separator in COMPOSE_SEPARATORS {
        let base = format!("{project}{separator}{service}");
        if prometheus_name == base {
            return true;
        }
        let prefixed = format!("{base}{separator}");
        if prometheus_name.starts_with(&prefixed) {
            return true;
        }
    }
    false
}

fn get_last_node_id_segment(node: &Node) -> &str {
    node.id
        .rsplit_once(PATH_SEPARATOR)
        .map_or(node.id.as_str(), |(_, segment)| segment)
}

fn get_metadata_string<'a>(node: &'a Node, keys: &[&str]) -> Option<&'a str> {
    for key in keys {
        let Some(value) = node.metadata.get(*key).and_then(Value::as_str) else {
            continue;
        };
        let value = value.trim();
        if !value.is_empty() {
            return Some(value);
        }
    }
    None
}

fn get_metadata_bool(node: &Node, keys: &[&str]) -> bool {
    for key in keys {
        match node.metadata.get(*key) {
            Some(Value::Bool(value)) => return *value,
            Some(Value::String(text))
                if text.eq_ignore_ascii_case(BOOLEAN_TRUE_TEXT) || text == BOOLEAN_ONE_TEXT =>
            {
                return true;
            }
            _ => {}
        }
    }
    false
}

fn get_primary_host_label(node: &Node) -> Option<String> {
    get_metadata_string(node, &METADATA_KEYS_HOST_LABEL).map(str::to_owned)
}

/// Returns the Prometheus host labels a host uniquely owns, preferring explicit labels over inferred ones.
fn resolve_owned_host_labels(node: &Node, label_to_host: &HashMap<String, String>) -> Vec<String> {
    if let Some(label) = get_primary_host_label(node) {
        return (label_to_host.get(&label).map(String::as_str) == Some(node.internal_id.as_str()))
            .then_some(label)
            .into_iter()
            .collect();
    }
    get_inferred_host_labels(node)
        .into_iter()
        .filter(|label| {
            label_to_host.get(label).map(String::as_str) == Some(node.internal_id.as_str())
        })
        .collect()
}

/// Resolves Prometheus host labels with explicit labels first and colliding labels rejected.
fn build_host_label_map(hosts: &[&Node]) -> HashMap<String, String> {
    let mut explicit_labels = HashMap::new();
    let mut ambiguous_labels = HashSet::new();
    for node in hosts {
        let Some(label) = get_primary_host_label(node) else {
            continue;
        };
        claim_host_label(
            &mut explicit_labels,
            &mut ambiguous_labels,
            label,
            &node.internal_id,
        );
    }
    let mut inferred_labels = HashMap::new();
    let mut inferred_ambiguous = HashSet::new();
    for node in hosts {
        if get_primary_host_label(node).is_some() {
            continue;
        }
        for label in get_inferred_host_labels(node) {
            if explicit_labels.contains_key(&label) || ambiguous_labels.contains(&label) {
                continue;
            }
            claim_host_label(
                &mut inferred_labels,
                &mut inferred_ambiguous,
                label,
                &node.internal_id,
            );
        }
    }
    inferred_labels.extend(explicit_labels);
    inferred_labels
}

fn claim_host_label(
    label_to_host: &mut HashMap<String, String>,
    ambiguous_labels: &mut HashSet<String>,
    label: String,
    host_internal_id: &str,
) {
    if ambiguous_labels.contains(&label) {
        return;
    }
    let existing = label_to_host.get(&label).cloned();
    match existing {
        Some(existing) if existing != host_internal_id => {
            label_to_host.remove(&label);
            ambiguous_labels.insert(label);
        }
        Some(_) => {}
        None => {
            label_to_host.insert(label, host_internal_id.to_owned());
        }
    }
}

fn get_inferred_host_labels(node: &Node) -> Vec<String> {
    let mut labels = Vec::new();
    push_unique_identifier(&mut labels, &node.id);
    if let Some(name) = get_metadata_string(node, &METADATA_KEYS_HOST_NAME) {
        push_unique_identifier(&mut labels, name);
    }
    for alias in &node.aliases {
        push_unique_identifier(&mut labels, alias);
    }
    labels
}

fn is_host(node: &Node) -> bool {
    matches!(
        node.kind.as_str(),
        NODE_KIND_MACHINE | NODE_KIND_VM | NODE_KIND_HOST
    )
}

fn is_compose_container(node: &Node) -> bool {
    node.kind == NODE_KIND_CONTAINER
}

fn is_service(node: &Node) -> bool {
    node.kind == NODE_KIND_SERVICE
}

fn is_device(node: &Node) -> bool {
    node.kind == NODE_KIND_DEVICE
}

fn is_probe_target(node: &Node) -> bool {
    is_service(node) || is_compose_container(node) || is_device(node)
}

fn get_display_name(node: &Node) -> String {
    if let Some(name) = get_metadata_string(node, &METADATA_KEYS_DISPLAY_NAME) {
        return name.to_owned();
    }
    if matches!(node.kind.as_str(), NODE_KIND_CONTAINER | NODE_KIND_SERVICE) {
        return get_last_node_id_segment(node).to_owned();
    }
    node.id.clone()
}

fn convert_node_state_to_status(state: NodeState) -> Status {
    match state {
        NodeState::Alive => Status::Up,
        NodeState::Stopped => Status::Stopped,
        NodeState::Lost | NodeState::Unknown => Status::Unknown,
        NodeState::Conflict => Status::Down,
    }
}

fn apply_local_probe_rollup(status: Status, probe: Option<&ProbeResult>) -> (Status, Option<u64>) {
    let Some(probe) = probe else {
        return (status, None);
    };
    if matches!(
        status,
        Status::Stopped | Status::Idle | Status::Stale | Status::Missing
    ) {
        return (status, None);
    }
    (
        combine_container_and_probe_status(status, probe.status),
        probe.latency_ms,
    )
}

fn combine_container_and_probe_status(container_status: Status, probe_status: Status) -> Status {
    if container_status == Status::Unknown && probe_status == Status::Up {
        return Status::Up;
    }
    if probe_status.get_severity() > container_status.get_severity() {
        return probe_status;
    }
    container_status
}

fn is_stopped_status(status: Status) -> bool {
    matches!(status, Status::Stopped | Status::Idle)
}

fn rollup_external_status(local_status: Status, external_status: Option<Status>) -> Status {
    match (local_status, external_status) {
        (Status::Unchecked, Some(external)) => external,
        (local, _) => local,
    }
}

fn build_route_external(route: &Node, route_index: &RouteIndex<'_>) -> External {
    let path = get_metadata_string(route, &METADATA_KEYS_ROUTE_PATH).unwrap_or(DEFAULT_ROUTE_PATH);
    let url = get_metadata_string(route, &METADATA_KEYS_ROUTE_URL)
        .map(str::to_owned)
        .unwrap_or_else(|| {
            format!(
                "{}{}{}",
                URL_HTTPS_PREFIX,
                route.id,
                prepend_leading_slash(path)
            )
        });
    External {
        url,
        access: route_index.get_access(&route.id),
        route: Some(route.id.clone()),
        route_internal_id: Some(route.internal_id.clone()),
    }
}

fn build_external_view(
    external: &External,
    probes: &HashMap<String, ProbeResult>,
    is_stopped: bool,
) -> ExternalView {
    let probe = external
        .route_internal_id
        .as_deref()
        .and_then(|route| probes.get(route));
    ExternalView {
        url: external.url.clone(),
        access: external.access,
        route: external.route.clone(),
        status: if is_stopped {
            Status::Unchecked
        } else {
            probe.map_or(Status::Unknown, |probe| probe.status)
        },
        latency_ms: probe.and_then(|probe| probe.latency_ms),
    }
}

fn extract_route_access_label(route: &Node, edge_label: Option<&str>) -> Option<&'static str> {
    let metadata_access = get_metadata_string(route, &METADATA_KEYS_ROUTE_ACCESS_MODE);
    let access_scope = get_metadata_string(route, &METADATA_KEYS_ACCESS_SCOPE);
    for value in [edge_label, metadata_access, access_scope]
        .into_iter()
        .flatten()
    {
        if let Some(access) = convert_to_access_mode(value) {
            return Some(access);
        }
    }
    None
}

fn convert_to_access_mode(value: &str) -> Option<&'static str> {
    let normalized = value.trim().to_ascii_lowercase();
    if ACCESS_MFA_VALUES.contains(&normalized.as_str()) {
        return Some(ACCESS_MFA);
    }
    if normalized == ACCESS_NATIVE {
        return Some(ACCESS_NATIVE);
    }
    None
}

fn prepend_leading_slash(path: &str) -> String {
    if path.starts_with(PATH_SEPARATOR) {
        return path.to_owned();
    }
    format!("{PATH_SEPARATOR}{path}")
}

fn build_host_mesh_set(hosts: &[HostLive]) -> HashSet<String> {
    hosts
        .iter()
        .filter_map(|host| host.mesh.as_deref())
        .map(normalize_host_text)
        .filter(|host| !host.is_empty())
        .collect()
}

fn normalize_host_text(value: &str) -> String {
    value
        .trim()
        .trim_start_matches(IPV6_OPEN_BRACKET)
        .trim_end_matches(IPV6_CLOSE_BRACKET)
        .to_ascii_lowercase()
}

fn extract_address_host(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.contains(URL_SCHEME_SEPARATOR) {
        return Url::parse(trimmed)
            .ok()
            .and_then(|parsed| parsed.host_str().map(normalize_host_text));
    }
    let authority = trimmed.split(PATH_SEPARATOR).next().unwrap_or(trimmed);
    if let Ok(socket_address) = authority.parse::<SocketAddr>() {
        return Some(normalize_host_text(&socket_address.ip().to_string()));
    }
    if let Ok(ip_address) = authority.parse::<IpAddr>() {
        return Some(normalize_host_text(&ip_address.to_string()));
    }
    let host = authority
        .rsplit_once(HOST_PORT_SEPARATOR)
        .map_or(authority, |(host, _)| host);
    let normalized = normalize_host_text(host);
    (!normalized.is_empty()).then_some(normalized)
}

fn is_mesh_address(url: &str, node: &Node, mesh_hosts: &HashSet<String>) -> bool {
    get_metadata_bool(node, &METADATA_KEYS_MESH_BOOL)
        || get_metadata_string(node, &METADATA_KEYS_LOCAL_KIND) == Some(LOCAL_KIND_MESH)
        || extract_address_host(url).is_some_and(|host| mesh_hosts.contains(&host))
}

fn resolve_service_addresses(
    node: &Node,
    mesh_hosts: &HashSet<String>,
) -> (Option<String>, Option<String>) {
    let mut lan_url = get_metadata_string(node, &METADATA_KEYS_LAN_URL).map(str::to_owned);
    let mut mesh_url = get_metadata_string(node, &METADATA_KEYS_MESH_URL).map(str::to_owned);
    if let Some(legacy_local_url) = get_metadata_string(node, &METADATA_KEYS_LOCAL_URL) {
        if is_mesh_address(legacy_local_url, node, mesh_hosts) {
            if mesh_url.is_none() {
                mesh_url = Some(legacy_local_url.to_owned());
            }
        } else if lan_url.is_none() {
            lan_url = Some(legacy_local_url.to_owned());
        }
    }
    (lan_url, mesh_url)
}

fn get_tile_access(
    externals: &[External],
    lan_url: Option<&str>,
    mesh_url: Option<&str>,
) -> &'static str {
    if let Some(access) = externals.iter().find_map(|external| external.access) {
        return access;
    }
    if !externals.is_empty() {
        return ACCESS_PUBLIC;
    }
    if lan_url.is_some() {
        return ACCESS_LAN;
    }
    if mesh_url.is_some() {
        return ACCESS_MESH;
    }
    ACCESS_PRIVATE
}

fn extract_metadata_links(node: &Node) -> Vec<(String, String)> {
    let Some(Value::Array(items)) = node.metadata.get(METADATA_KEY_LINKS) else {
        return Vec::new();
    };
    let mut links = Vec::new();
    for item in items {
        let Value::Object(map) = item else {
            continue;
        };
        let label = map
            .get(METADATA_KEY_LINK_LABEL)
            .and_then(Value::as_str)
            .unwrap_or(DEFAULT_LINK_LABEL);
        let Some(url) = map.get(METADATA_KEY_LINK_URL).and_then(Value::as_str) else {
            continue;
        };
        links.push((label.to_owned(), url.to_owned()));
    }
    links
}

fn build_metrics_url(
    settings: &Settings,
    host_node: Option<&Node>,
    container_name: &str,
) -> Option<String> {
    let base = settings.grafana_url.as_deref()?;
    let host_label = get_primary_host_label(host_node?)?;
    let url = format!(
        "{}{}{}",
        base.trim_end_matches(PATH_SEPARATOR),
        GRAFANA_DASHBOARD_PATH_PREFIX,
        settings.grafana_dashboard
    );
    Url::parse_with_params(
        &url,
        [
            (GRAFANA_HOST_QUERY_PARAM, host_label.as_str()),
            (GRAFANA_CONTAINER_QUERY_PARAM, container_name),
        ],
    )
    .ok()
    .map(Into::into)
}

fn get_staleness_limit_seconds(refresh_seconds: u64) -> i64 {
    (STALENESS_REFRESH_MULTIPLIER * refresh_seconds) as i64 + STALENESS_GRACE_SECONDS
}

fn is_discovery_stale(updated_at: Option<DateTime<Utc>>, refresh_seconds: u64) -> bool {
    let Some(updated_at) = updated_at else {
        return true;
    };
    let age_seconds = (Utc::now() - updated_at).num_seconds();
    age_seconds > get_staleness_limit_seconds(refresh_seconds)
}

/// Builds the `/api/status` payload from one discovery.
pub fn build_snapshot(
    discovery: &Discovery,
    graph: Option<&Graph>,
    overwrite_graph_revision: Option<&str>,
    refresh_seconds: u64,
) -> serde_json::Value {
    let tiles: Vec<TileView> = discovery
        .tiles
        .iter()
        .map(|tile| build_tile_view(tile, discovery))
        .collect();
    let mut nodes = discovery.node_states.clone();
    for host in &discovery.hosts {
        nodes.insert(host.internal_id.clone(), host.status);
    }
    if let Some(graph) = graph {
        for node in &graph.nodes {
            nodes
                .entry(node.internal_id.clone())
                .or_insert_with(|| convert_node_state_to_status(node.state));
        }
    }
    let stale = is_discovery_stale(discovery.updated_at, refresh_seconds);
    serde_json::json!({
        "services": tiles,
        "hosts": discovery.hosts,
        "nodes": nodes,
        "warnings": discovery.warnings,
        "updated_at": discovery.updated_at,
        "probed_at": discovery.updated_at,
        "stale": stale,
        "graph_revision": overwrite_graph_revision.map(str::to_owned).or_else(|| discovery.graph_revision.clone()),
    })
}

fn build_tile_view(tile: &Tile, discovery: &Discovery) -> TileView {
    let stopped = tile.is_stopped();
    let containers = tile
        .containers
        .iter()
        .map(|container| ContainerView {
            live: container.clone(),
            status: container.get_status(tile.on_demand),
        })
        .collect();
    let externals = tile
        .external
        .iter()
        .map(|external| build_external_view(external, &discovery.probes, stopped))
        .collect();
    let extra_links = tile
        .links
        .iter()
        .map(|(label, url)| LinkView {
            label: label.clone(),
            url: url.clone(),
        })
        .collect();
    TileView {
        id: tile.id.clone(),
        internal_id: tile.internal_id.clone(),
        name: tile.name.clone(),
        kind: tile.kind.clone(),
        modeled: true,
        tier: tile.tier,
        host: (tile.hosts.len() == 1).then(|| tile.hosts[0].clone()),
        host_internal_id: tile.host_internal_id.clone(),
        hosts: tile.hosts.clone(),
        containers,
        external_url: tile.external.first().map(|external| external.url.clone()),
        externals,
        mesh_url: tile.mesh_url.clone(),
        lan_url: tile.lan_url.clone(),
        access: tile.access,
        status: tile.status,
        local_status: tile.local_status,
        latency_ms: tile.latency_ms,
        external_status: tile.external_status,
        external_latency_ms: tile.external_latency_ms,
        on_demand: tile.on_demand,
        issue: tile.issue,
        stale_since: tile.get_stale_since(),
        metrics_url: tile.metrics_url.clone(),
        note: tile.note.clone(),
        extra_links,
    }
}
