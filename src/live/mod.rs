//! Live state from the observability stack, attached to Otti graph nodes.
//!
//! Otti supplies nodes, edges, metadata and liveness. Prometheus and its
//! blackbox exporter supply container state, host series and HTTP/TCP probes.
//! The board never talks to Docker and never probes a service itself.

pub mod prom;
pub mod status;

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{anyhow, Context, Result};
use chrono::{DateTime, Utc};
use reqwest::Client;
use serde::Serialize;
use serde_json::{json, Value};
use tokio::sync::RwLock;

use crate::constant::{
    DEFAULT_GRAFANA_DASHBOARD, DEFAULT_REFRESH_SECONDS, ERROR_ENVIRONMENT_NOT_SET_SUFFIX,
    GRAFANA_DASHBOARD_ENV, GRAFANA_URL_ENV, HTTP_TIMEOUT_SECONDS, HTTP_USER_AGENT,
    MAX_REFRESH_SECONDS, MIN_REFRESH_SECONDS, PROMETHEUS_URL_ENV, REFRESH_SECONDS_ENV,
    STATUS_SEVERITY_DOWN, STATUS_SEVERITY_IDLE, STATUS_SEVERITY_MISSING, STATUS_SEVERITY_STALE,
    STATUS_SEVERITY_STOPPED, STATUS_SEVERITY_UNCHECKED, STATUS_SEVERITY_UNHEALTHY,
    STATUS_SEVERITY_UNKNOWN, STATUS_SEVERITY_UP, WARNING_OBSERVABILITY_REFRESH_FAILED_PREFIX,
};
use crate::graph::Graph;
use status::Tile;

/// Rolled-up or per-node live status shown on the board.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    /// Probe answered, container runs, or Otti reports alive.
    Up,
    /// Probe failed, container restarting, or Otti conflict.
    Down,
    /// Container runs but Docker reports its healthcheck as failing.
    Unhealthy,
    /// Container is stopped and is expected to run.
    Stopped,
    /// Container is in the graph, but Prometheus has no sample for it.
    Missing,
    /// Container is stopped and is started only on demand.
    Idle,
    /// Host data is stale; showing the last known state.
    Stale,
    /// A probe is configured but has not completed yet, or liveness is unknown.
    Unknown,
    /// Nothing to probe.
    Unchecked,
}

impl Status {
    /// Reports whether this status counts as an issue.
    pub fn is_issue(self) -> bool {
        matches!(
            self,
            Self::Down | Self::Unhealthy | Self::Stopped | Self::Missing
        )
    }

    /// Returns the severity rank for picking the worst of several statuses.
    pub fn get_severity(self) -> u8 {
        match self {
            Self::Down => STATUS_SEVERITY_DOWN,
            Self::Missing => STATUS_SEVERITY_MISSING,
            Self::Stopped => STATUS_SEVERITY_STOPPED,
            Self::Unhealthy => STATUS_SEVERITY_UNHEALTHY,
            Self::Stale => STATUS_SEVERITY_STALE,
            Self::Unknown => STATUS_SEVERITY_UNKNOWN,
            Self::Idle => STATUS_SEVERITY_IDLE,
            Self::Up => STATUS_SEVERITY_UP,
            Self::Unchecked => STATUS_SEVERITY_UNCHECKED,
        }
    }
}

/// Result of one HTTP or TCP probe.
#[derive(Debug, Clone)]
pub struct ProbeResult {
    /// Probe outcome.
    pub status: Status,
    /// Probe duration in milliseconds, when reported.
    pub latency_ms: Option<u64>,
}

/// Runtime settings (environment variables, not the graph).
#[derive(Debug, Clone)]
pub struct Settings {
    /// Refresh interval in seconds.
    pub refresh_seconds: u64,
    /// Prometheus base URL.
    pub prometheus_url: String,
    /// Optional Grafana base URL for dashboard links.
    pub grafana_url: Option<String>,
    /// Grafana container dashboard UID.
    pub grafana_dashboard: String,
}

impl Settings {
    /// Reads live settings from the process environment.
    pub fn get_settings_from_env() -> Result<Settings> {
        Self::get_settings_from_lookup(|name| std::env::var(name).ok())
    }

    /// Reads live settings from an environment variable lookup.
    pub fn get_settings_from_lookup<F>(lookup: F) -> Result<Settings>
    where
        F: Fn(&str) -> Option<String>,
    {
        Ok(Settings {
            refresh_seconds: get_refresh_seconds_from_lookup(&lookup),
            prometheus_url: get_required_value(&lookup, PROMETHEUS_URL_ENV)?,
            grafana_url: Some(get_required_value(&lookup, GRAFANA_URL_ENV)?),
            grafana_dashboard: get_trimmed_value(&lookup, GRAFANA_DASHBOARD_ENV)
                .unwrap_or_else(|| DEFAULT_GRAFANA_DASHBOARD.to_owned()),
        })
    }
}

fn get_trimmed_value<F>(lookup: &F, name: &str) -> Option<String>
where
    F: Fn(&str) -> Option<String>,
{
    lookup(name)
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

fn get_required_value<F>(lookup: &F, name: &str) -> Result<String>
where
    F: Fn(&str) -> Option<String>,
{
    get_trimmed_value(lookup, name)
        .ok_or_else(|| anyhow!("{name}{ERROR_ENVIRONMENT_NOT_SET_SUFFIX}"))
}

fn get_refresh_seconds_from_lookup<F>(lookup: &F) -> u64
where
    F: Fn(&str) -> Option<String>,
{
    let parsed = get_trimmed_value(lookup, REFRESH_SECONDS_ENV)
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(DEFAULT_REFRESH_SECONDS);
    parsed.clamp(MIN_REFRESH_SECONDS, MAX_REFRESH_SECONDS)
}

/// Builds the shared HTTP client used for observability queries.
pub fn build_http_client() -> Result<Client> {
    Client::builder()
        .timeout(Duration::from_secs(HTTP_TIMEOUT_SECONDS))
        .no_proxy()
        .user_agent(HTTP_USER_AGENT)
        .build()
        .context("build HTTP client")
}

/// One complete read-only live collection pass over an Otti graph.
#[derive(Debug, Default)]
pub struct Discovery {
    /// Service and container tiles.
    pub tiles: Vec<Tile>,
    /// Machine and VM reachability.
    pub hosts: Vec<status::HostLive>,
    /// Final status per node internal Otti ID.
    pub node_states: HashMap<String, Status>,
    /// Resolved probe results keyed by node internal Otti ID.
    pub probes: HashMap<String, ProbeResult>,
    /// Non-fatal mapping warnings.
    pub warnings: Vec<String>,
    /// Time the discovery completed.
    pub updated_at: Option<DateTime<Utc>>,
    /// Otti graph revision used for this discovery.
    pub graph_revision: Option<String>,
}

/// Shared live state kept by the server.
pub struct LiveState {
    /// Runtime settings.
    pub settings: Settings,
    /// Shared HTTP client.
    pub client: Client,
    /// Last good discovery.
    pub discovery: RwLock<Arc<Discovery>>,
    /// Last observability refresh error.
    pub last_error: RwLock<Option<String>>,
}

impl LiveState {
    /// Builds live state with the given settings.
    pub fn build_live_state(settings: Settings) -> Result<LiveState> {
        Ok(LiveState {
            settings,
            client: build_http_client()?,
            discovery: RwLock::new(Arc::new(Discovery::default())),
            last_error: RwLock::new(None),
        })
    }
}

/// Queries Prometheus once and maps the samples onto the Otti graph.
pub async fn discover_live_state(
    graph: &Graph,
    client: &Client,
    settings: &Settings,
) -> Result<Discovery> {
    let prometheus = prom::fetch_prometheus_data(client, &settings.prometheus_url).await?;
    let mut discovery = status::build_discovery(graph, &prometheus, settings);
    discovery.updated_at = Some(Utc::now());
    discovery.graph_revision = Some(graph.revision.clone()).filter(|revision| !revision.is_empty());
    Ok(discovery)
}

/// Builds the `/api/status` payload, keeping the last good discovery on failure.
pub async fn build_snapshot(
    state: &LiveState,
    graph: Option<&Graph>,
    revision: Option<&str>,
) -> Value {
    let discovery = state.discovery.read().await.clone();
    let error = state.last_error.read().await.clone();
    let mut snapshot =
        status::build_snapshot(&discovery, graph, revision, state.settings.refresh_seconds);
    let Some(error) = error else {
        return snapshot;
    };
    if let Some(warnings) = snapshot.get_mut("warnings").and_then(Value::as_array_mut) {
        warnings.push(json!(format!(
            "{WARNING_OBSERVABILITY_REFRESH_FAILED_PREFIX}{error}"
        )));
    }
    snapshot["observability_error"] = json!(error);
    snapshot
}
