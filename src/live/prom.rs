//! Prometheus queries for live container state, host reporting and blackbox probes.

use std::collections::{BTreeMap, HashMap, HashSet};

use anyhow::{bail, Context, Result};
use reqwest::Client;
use serde_json::Value;

use super::status::build_route_probe_key;
use super::{ProbeResult, Status};
use crate::constant::{
    CONTAINER_HEALTH_UNHEALTHY, CONTAINER_STATE_EXITED, CONTAINER_STATE_RUNNING,
    MILLISECONDS_PER_SECOND, PROBE_SUCCESS_THRESHOLD, PROMETHEUS_LABEL_HOST, PROMETHEUS_LABEL_KIND,
    PROMETHEUS_LABEL_KIND_EXTERNAL, PROMETHEUS_LABEL_NAME, PROMETHEUS_LABEL_ROUTE,
    PROMETHEUS_LABEL_SERVICE, PROMETHEUS_QUERY_CONTAINER_MISSING,
    PROMETHEUS_QUERY_CONTAINER_RUNNING, PROMETHEUS_QUERY_CONTAINER_UNHEALTHY,
    PROMETHEUS_QUERY_HOST_LAST_SEEN, PROMETHEUS_QUERY_HOST_MISSING, PROMETHEUS_QUERY_PARAM,
    PROMETHEUS_QUERY_PATH, PROMETHEUS_QUERY_PROBE_LATENCY, PROMETHEUS_QUERY_PROBE_SUCCESS,
    PROMETHEUS_RESPONSE_DATA, PROMETHEUS_RESPONSE_ERROR, PROMETHEUS_RESPONSE_METRIC,
    PROMETHEUS_RESPONSE_RESULT, PROMETHEUS_RESPONSE_STATUS, PROMETHEUS_RESPONSE_SUCCESS,
    PROMETHEUS_RESPONSE_VALUE, PROMETHEUS_SAMPLE_VALUE_INDEX, PROMETHEUS_UNKNOWN_ERROR,
};

/// Container state as recorded by the observability stack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContainerSample {
    /// Docker container state string.
    pub state: String,
    /// Docker health status, when known.
    pub health: Option<String>,
}

/// Raw Prometheus snapshot, keyed by its labels before mapping to Otti nodes.
#[derive(Debug, Default)]
pub struct PrometheusData {
    /// `(host label, docker container name)` -> state/health.
    pub containers: BTreeMap<(String, String), ContainerSample>,
    /// Host labels Prometheus reports as missing.
    pub host_missing: HashSet<String>,
    /// Host labels for which Prometheus has a last-seen series.
    pub host_seen: HashSet<String>,
    /// Probe key (`service` label or `route:<hostname>`) -> result.
    pub probes: HashMap<String, ProbeResult>,
}

type Sample = (BTreeMap<String, String>, f64);

async fn query_prometheus(
    client: &Client,
    base: &str,
    query_expression: &str,
) -> Result<Vec<Sample>> {
    let url = format!("{}{PROMETHEUS_QUERY_PATH}", base.trim_end_matches('/'));
    let response = client
        .get(&url)
        .query(&[(PROMETHEUS_QUERY_PARAM, query_expression)])
        .send()
        .await
        .with_context(|| format!("query Prometheus {url}"))?
        .error_for_status()
        .with_context(|| format!("query Prometheus {url}"))?;
    let value: Value = response
        .json()
        .await
        .with_context(|| format!("decode Prometheus {url}"))?;
    if value[PROMETHEUS_RESPONSE_STATUS] != PROMETHEUS_RESPONSE_SUCCESS {
        bail!(
            "Prometheus error: {}",
            value[PROMETHEUS_RESPONSE_ERROR]
                .as_str()
                .unwrap_or(PROMETHEUS_UNKNOWN_ERROR)
        );
    }
    let mut samples = Vec::new();
    let results = value[PROMETHEUS_RESPONSE_DATA][PROMETHEUS_RESPONSE_RESULT]
        .as_array()
        .into_iter()
        .flatten();
    for item in results {
        let mut labels = BTreeMap::new();
        let metric = item[PROMETHEUS_RESPONSE_METRIC]
            .as_object()
            .into_iter()
            .flatten();
        for (key, value) in metric {
            if let Some(text) = value.as_str() {
                labels.insert(key.clone(), text.to_string());
            }
        }
        let sample_value = item[PROMETHEUS_RESPONSE_VALUE][PROMETHEUS_SAMPLE_VALUE_INDEX]
            .as_str()
            .and_then(|text| text.parse::<f64>().ok());
        let Some(sample_value) = sample_value else {
            continue;
        };
        samples.push((labels, sample_value));
    }
    Ok(samples)
}

/// Fetches all Prometheus queries needed for live status in one pass.
pub async fn fetch_prometheus_data(client: &Client, base: &str) -> Result<PrometheusData> {
    let running = query_prometheus(client, base, PROMETHEUS_QUERY_CONTAINER_RUNNING).await?;
    let missing = query_prometheus(client, base, PROMETHEUS_QUERY_CONTAINER_MISSING).await?;
    let unhealthy = query_prometheus(client, base, PROMETHEUS_QUERY_CONTAINER_UNHEALTHY).await?;
    let host_missing = query_prometheus(client, base, PROMETHEUS_QUERY_HOST_MISSING).await?;
    let host_seen = query_prometheus(client, base, PROMETHEUS_QUERY_HOST_LAST_SEEN).await?;
    let probe_success = query_prometheus(client, base, PROMETHEUS_QUERY_PROBE_SUCCESS).await?;
    let probe_latency = query_prometheus(client, base, PROMETHEUS_QUERY_PROBE_LATENCY).await?;

    let mut containers: BTreeMap<(String, String), ContainerSample> = BTreeMap::new();
    for (labels, _) in &running {
        let (Some(host), Some(name)) = (
            labels.get(PROMETHEUS_LABEL_HOST),
            labels.get(PROMETHEUS_LABEL_NAME),
        ) else {
            continue;
        };
        containers.insert(
            (host.clone(), name.clone()),
            ContainerSample {
                state: CONTAINER_STATE_RUNNING.to_owned(),
                health: None,
            },
        );
    }
    for (labels, _) in &unhealthy {
        let (Some(host), Some(name)) = (
            labels.get(PROMETHEUS_LABEL_HOST),
            labels.get(PROMETHEUS_LABEL_NAME),
        ) else {
            continue;
        };
        if let Some(sample) = containers.get_mut(&(host.clone(), name.clone())) {
            sample.health = Some(CONTAINER_HEALTH_UNHEALTHY.to_owned());
        }
    }
    for (labels, _) in &missing {
        let (Some(host), Some(name)) = (
            labels.get(PROMETHEUS_LABEL_HOST),
            labels.get(PROMETHEUS_LABEL_NAME),
        ) else {
            continue;
        };
        containers
            .entry((host.clone(), name.clone()))
            .or_insert_with(|| ContainerSample {
                state: CONTAINER_STATE_EXITED.to_owned(),
                health: None,
            });
    }

    let host_missing: HashSet<String> = host_missing
        .iter()
        .filter_map(|(labels, _)| labels.get(PROMETHEUS_LABEL_HOST).cloned())
        .collect();
    let host_seen: HashSet<String> = host_seen
        .iter()
        .filter_map(|(labels, _)| labels.get(PROMETHEUS_LABEL_HOST).cloned())
        .collect();

    let mut latency_by_key: HashMap<String, f64> = HashMap::new();
    for (labels, seconds) in &probe_latency {
        latency_by_key.insert(build_probe_key(labels), *seconds);
    }
    let mut probes = HashMap::new();
    for (labels, succeeded) in &probe_success {
        let key = build_probe_key(labels);
        if key.is_empty() {
            continue;
        }
        let status = if *succeeded >= PROBE_SUCCESS_THRESHOLD {
            Status::Up
        } else {
            Status::Down
        };
        let latency_ms = latency_by_key
            .get(&key)
            .map(|seconds| (*seconds * MILLISECONDS_PER_SECOND).round() as u64);
        probes.insert(key, ProbeResult { status, latency_ms });
    }

    Ok(PrometheusData {
        containers,
        host_missing,
        host_seen,
        probes,
    })
}

fn build_probe_key(labels: &BTreeMap<String, String>) -> String {
    let kind = labels.get(PROMETHEUS_LABEL_KIND).map(String::as_str);
    let route = labels.get(PROMETHEUS_LABEL_ROUTE);
    let is_external_route = kind == Some(PROMETHEUS_LABEL_KIND_EXTERNAL) && route.is_some();
    if is_external_route {
        let Some(route) = route else {
            return String::new();
        };
        return build_route_probe_key(route);
    }
    let service = labels.get(PROMETHEUS_LABEL_SERVICE);
    if let Some(service) = service {
        return service.clone();
    }
    let Some(route) = route else {
        return String::new();
    };
    build_route_probe_key(route)
}
