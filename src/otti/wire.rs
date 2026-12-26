//! Wire types of Otti's read API (`GET /v1/graph` and `GET /v1/changes`).

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The computed infrastructure graph returned by `GET /v1/graph`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Graph {
    /// Content hash of the inputs and states; also the HTTP `ETag`.
    pub revision: String,
    /// Nodes sorted by public ID, then by internal ID.
    pub nodes: Vec<Node>,
    /// Typed relations sorted by `(from, to, kind)`.
    pub edges: Vec<Edge>,
    /// Every rule violation that is not switched off.
    pub violations: Vec<Violation>,
}

/// A resource on the Otti map.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Node {
    /// Stable internal node ID.
    pub id: String,
    /// Human-facing ID, for example `host-a`, `host-a/app/web` or
    /// `app.example.test`.
    pub public_id: String,
    /// Other names that resolve to this node.
    #[serde(default)]
    pub aliases: Vec<String>,
    /// Open kind string as its reporter sent it, for example `machine`, `vm`,
    /// `container`, `service`, `device` or `route`.
    pub kind: String,
    /// Liveness derived by Otti from leases and host state.
    pub state: NodeState,
    /// Reporter owning the node's lease, when there is one.
    #[serde(default)]
    pub reporter: Option<String>,
    /// Reporter-supplied free-form metadata.
    #[serde(default)]
    pub metadata: BTreeMap<String, Value>,
}

/// Liveness of an Otti node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeState {
    /// Lease valid, or hosted by an alive node.
    Alive,
    /// Said goodbye, or reported not running.
    Stopped,
    /// Lease expired; means no evidence, not a confirmed outage.
    Lost,
    /// No evidence, for example a host that is not alive.
    Unknown,
    /// Two agent instances claim the node.
    Conflict,
}

/// A typed relation between two Otti nodes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Edge {
    /// Source node.
    pub from: String,
    /// Target node.
    pub to: String,
    /// Relation type.
    pub kind: EdgeKind,
    /// Free text from an Otti note label.
    #[serde(default)]
    pub note: Option<String>,
}

/// Relation type; impact follows each from `to` back to `from`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EdgeKind {
    /// `from` hosts `to`.
    Hosts,
    /// `from` needs `to`.
    DependsOn,
    /// `from` starts after `to`.
    Startup,
    /// Route `from` ends at `to`.
    RouteDestination,
    /// Route `from` passes through `to`.
    RouteVia,
}

/// A broken rule Otti reports rather than fixing by guessing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Violation {
    /// Stable rule ID, for example `ref.dangling`.
    pub rule: String,
    /// Configured severity of the rule.
    pub severity: Severity,
    /// The node the violation is about.
    #[serde(default)]
    pub node: Option<String>,
    /// The label key, when a label caused it.
    #[serde(default)]
    pub key: Option<String>,
    /// The offending value.
    #[serde(default)]
    pub value: Option<String>,
    /// Every candidate, for ambiguous references and identities.
    #[serde(default)]
    pub candidates: Vec<String>,
}

/// How much a violation matters; rules configured off emit nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    /// Fails a check.
    Error,
    /// Reported, does not fail.
    Warning,
}

/// Lifecycle state of a coordination change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeState {
    /// The change is active and its lease has not expired.
    Open,
    /// The owner closed the change.
    Closed,
    /// The change was abandoned explicitly or its lease expired.
    Abandoned,
}

/// One node a change touches, as requested and after resolution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChangeTouch {
    /// Touch text as the caller wrote it.
    pub text: String,
    /// Internal ID of the node the text resolved to.
    pub node: String,
}

/// A coordination change reserving the blast radius of the nodes it touches.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Change {
    /// Unique change ID.
    pub id: String,
    /// What the change intends to do.
    pub intent: String,
    /// Who is making the change.
    pub actor: String,
    /// Effective state; an expired open lease reads as `abandoned`.
    pub state: ChangeState,
    /// Touched nodes with their resolved internal IDs.
    pub touches: Vec<ChangeTouch>,
    /// ID of the token that opened the change.
    pub owner_token_id: String,
    /// Server time when the change was opened.
    pub opened_at: DateTime<Utc>,
    /// Server time after which the change reads as abandoned.
    pub expires_at: DateTime<Utc>,
    /// Lease length of the change in seconds.
    pub lease_seconds: u32,
    /// Server time when the change was closed or abandoned explicitly.
    #[serde(default)]
    pub closed_at: Option<DateTime<Utc>>,
    /// Reason the owner gave to override conflicting open changes.
    #[serde(default)]
    pub override_reason: Option<String>,
    /// IDs of open changes this change overrode.
    #[serde(default)]
    pub overrides: Vec<String>,
}

/// RFC 9457 problem returned by Otti for an error response.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Problem {
    /// URI reference identifying the problem type.
    #[serde(rename = "type")]
    pub problem_type: String,
    /// Short human-readable summary of the problem type.
    pub title: String,
    /// HTTP status code of the response.
    pub status: u16,
    /// Explanation specific to this occurrence.
    pub detail: String,
    /// Stable machine-readable Otti error code.
    pub code: String,
    /// Candidate identifiers relevant to an ambiguous request.
    #[serde(default)]
    pub candidates: Vec<String>,
    /// IDs of open changes a conflicting change overlaps.
    #[serde(default)]
    pub conflicts: Vec<String>,
}
