//! Dashboard graph translated from Otti's wire graph, plus blast radius.

use std::collections::{BTreeMap, VecDeque};

use serde::Serialize;
use serde_json::Value;

use crate::constant::{
    DEFAULT_TIER_SORT_VALUE, EDGE_KIND_DEPENDS_ON, EDGE_KIND_ROUTES_TO, EDGE_KIND_RUNS_ON,
    EDGE_KIND_STARTS_AFTER, EDGE_KIND_VIA, METADATA_KEYS_ACCESS, METADATA_KEYS_DISPLAY_LABEL,
    METADATA_KEYS_TIER, NODE_KIND_CONTAINER, NODE_KIND_MACHINE, NODE_KIND_ROUTE, NODE_KIND_SERVICE,
    NODE_KIND_VM, TOP_TIER,
};
use crate::otti::wire::{EdgeKind as WireEdgeKind, Graph as WireGraph, NodeState, Severity};

/// A dashboard node translated from an Otti node.
#[derive(Debug, Clone, Serialize)]
pub struct Node {
    /// Public ID, also the dashboard node ID.
    pub id: String,
    /// Open node kind from Otti (`machine`, `vm`, `container`, `service`, `route`, …).
    pub kind: String,
    /// Human-facing node label.
    pub label: String,
    /// Optional node tier.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tier: Option<u8>,
    /// Host public ID for a hosted node, from translated `runs_on` edges.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    /// Host internal Otti ID, for traversal without public-ID collisions.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub host_internal_id: Option<String>,
    /// Otti liveness: `alive`, `stopped`, `lost`, `unknown` or `conflict`.
    pub state: NodeState,
    /// Stable internal Otti node ID.
    pub internal_id: String,
    /// Other public names that resolve to this node.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub aliases: Vec<String>,
    /// Reporter owning the node's lease, when there is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reporter: Option<String>,
    /// Reporter-supplied free-form metadata.
    pub metadata: BTreeMap<String, Value>,
}

/// A dashboard edge pointing from a dependent node to what it needs.
#[derive(Debug, Clone, Serialize)]
pub struct Edge {
    /// Public ID of the source node, for display.
    pub from: String,
    /// Public ID of the target node, for display.
    pub to: String,
    /// Translated edge kind.
    pub kind: &'static str,
    /// Optional label carried from Otti.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Internal Otti ID of the source node, used for all traversal.
    pub from_internal_id: String,
    /// Internal Otti ID of the target node, used for all traversal.
    pub to_internal_id: String,
}

impl Edge {
    /// Reports whether impact propagates over this edge.
    pub fn is_propagating(&self) -> bool {
        true
    }
}

/// A graph violation mapped to public node IDs where possible.
#[derive(Debug, Clone, Serialize)]
pub struct ViolationView {
    /// Stable rule ID.
    pub rule: String,
    /// Configured severity of the rule.
    pub severity: Severity,
    /// Public node ID the violation is about.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub node: Option<String>,
    /// The label key, when a label caused it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    /// The offending value.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    /// Every candidate public ID, for ambiguous references and identities.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub candidates: Vec<String>,
}

/// Dashboard graph returned by `/api/graph`.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Graph {
    /// Otti graph revision the nodes and edges came from.
    pub revision: String,
    /// Translated nodes.
    pub nodes: Vec<Node>,
    /// Translated edges.
    pub edges: Vec<Edge>,
}

/// One node affected by a blast.
#[derive(Debug, Clone, Serialize)]
pub struct Affected {
    /// Public ID of the affected node.
    pub id: String,
    /// Internal Otti ID of this node, unique even when public IDs collide.
    pub internal_id: String,
    /// Node kind.
    pub kind: String,
    /// Node label.
    pub label: String,
    /// Optional node tier.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tier: Option<u8>,
    /// Distance from the blast target.
    pub depth: usize,
    /// The node it reaches the target through (one step closer to the target).
    pub through: String,
    /// Edge kind on the path toward the target.
    pub edge: &'static str,
}

/// Blast radius of one node.
#[derive(Debug, Clone, Serialize)]
pub struct Blast {
    /// Public ID of the target node.
    pub id: String,
    /// Internal Otti ID of the target node.
    pub internal_id: String,
    /// Target node kind.
    pub kind: String,
    /// Target node label.
    pub label: String,
    /// What this node needs (outgoing edges).
    pub needs: Vec<String>,
    /// Everything that breaks or is disturbed if this node breaks or changes.
    pub affected: Vec<Affected>,
    /// Counts and top-tier nodes among the affected nodes.
    pub summary: BlastSummary,
}

/// Aggregate summary of a blast radius.
#[derive(Debug, Clone, Default, Serialize)]
pub struct BlastSummary {
    /// Number of affected services.
    pub services: usize,
    /// Number of affected containers.
    pub containers: usize,
    /// Number of affected hosts.
    pub hosts: usize,
    /// Number of affected routes.
    pub routes: usize,
    /// Public IDs of affected services and containers in tier 1.
    pub tier1: Vec<String>,
}

/// Why a dashboard lookup did not resolve to exactly one node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResolveError {
    /// No node matches the public ID, internal ID or alias.
    NotFound,
    /// Several nodes match; the sorted internal Otti IDs are the candidates.
    Ambiguous { candidates: Vec<String> },
}

impl Graph {
    /// Translates an Otti wire graph and maps its internal violation IDs to
    /// dashboard public IDs where they resolve.
    pub fn build_from_otti(wire: &WireGraph) -> (Graph, Vec<ViolationView>) {
        let internal_to_public = build_internal_to_public(wire);
        let wire_nodes: BTreeMap<&str, &crate::otti::wire::Node> = wire
            .nodes
            .iter()
            .map(|node| (node.id.as_str(), node))
            .collect();
        let mut nodes: Vec<Node> = wire.nodes.iter().map(convert_to_dashboard_node).collect();
        let edges: Vec<Edge> = wire
            .edges
            .iter()
            .filter_map(|edge| convert_edge(edge, &internal_to_public, &wire_nodes))
            .collect();
        assign_hosts(&mut nodes, &edges);
        let violations = convert_violations(&wire.violations, &internal_to_public);
        (
            Graph {
                revision: wire.revision.clone(),
                nodes,
                edges,
            },
            violations,
        )
    }

    /// Resolves a public ID, internal Otti ID or alias to exactly one node.
    /// Duplicate public IDs and aliases are rejected, never first-match merged.
    pub fn resolve_node(&self, id: &str) -> Result<&Node, ResolveError> {
        let mut matched: Vec<&Node> = self
            .nodes
            .iter()
            .filter(|node| {
                node.internal_id == id
                    || node.id == id
                    || node.aliases.iter().any(|alias| alias == id)
            })
            .collect();
        matched.sort_by(|left, right| left.internal_id.cmp(&right.internal_id));
        match matched.as_slice() {
            [] => Err(ResolveError::NotFound),
            [node] => Ok(*node),
            _ => Err(ResolveError::Ambiguous {
                candidates: matched
                    .iter()
                    .map(|node| node.internal_id.clone())
                    .collect(),
            }),
        }
    }

    /// Looks up one node by its unique internal Otti ID.
    pub fn get_node_by_internal(&self, internal: &str) -> Option<&Node> {
        self.nodes.iter().find(|node| node.internal_id == internal)
    }

    /// Maps an internal Otti node ID (used by changes) to the dashboard ID.
    pub fn get_public_id_for_internal(&self, internal: &str) -> Option<&str> {
        self.get_node_by_internal(internal)
            .map(|node| node.id.as_str())
    }

    /// Computes the blast radius of a public ID, internal ID or alias.
    pub fn build_blast(&self, id: &str) -> Result<Blast, ResolveError> {
        let target = self.resolve_node(id)?;
        let target_internal = target.internal_id.as_str();
        let reverse = build_reverse_edges(self);
        let seen = collect_affected_nodes(self, &reverse, target_internal);
        let mut affected: Vec<Affected> = seen.into_values().collect();
        affected.sort_by(|left, right| {
            (
                left.depth,
                left.tier.unwrap_or(DEFAULT_TIER_SORT_VALUE),
                &left.kind,
                &left.id,
                &left.internal_id,
            )
                .cmp(&(
                    right.depth,
                    right.tier.unwrap_or(DEFAULT_TIER_SORT_VALUE),
                    &right.kind,
                    &right.id,
                    &right.internal_id,
                ))
        });
        let summary = summarize_affected(&affected);
        let needs = self
            .edges
            .iter()
            .filter(|edge| edge.from_internal_id == target_internal && edge.is_propagating())
            .map(|edge| edge.to.clone())
            .collect();
        Ok(Blast {
            id: target.id.clone(),
            internal_id: target.internal_id.clone(),
            kind: target.kind.clone(),
            label: target.label.clone(),
            needs,
            affected,
            summary,
        })
    }
}

fn build_internal_to_public(wire: &WireGraph) -> BTreeMap<String, String> {
    wire.nodes
        .iter()
        .map(|node| (node.id.clone(), node.public_id.clone()))
        .collect()
}

fn convert_to_dashboard_node(node: &crate::otti::wire::Node) -> Node {
    Node {
        id: node.public_id.clone(),
        kind: node.kind.clone(),
        label: build_display_label(node),
        tier: parse_tier(&node.metadata),
        host: None,
        host_internal_id: None,
        state: node.state,
        internal_id: node.id.clone(),
        aliases: node.aliases.clone(),
        reporter: node.reporter.clone(),
        metadata: node.metadata.clone(),
    }
}

fn convert_edge(
    edge: &crate::otti::wire::Edge,
    internal_to_public: &BTreeMap<String, String>,
    wire_nodes: &BTreeMap<&str, &crate::otti::wire::Node>,
) -> Option<Edge> {
    let from_public = internal_to_public.get(&edge.from)?;
    let to_public = internal_to_public.get(&edge.to)?;
    let (from_internal_id, to_internal_id, from, to, kind, label) = match edge.kind {
        // Otti: host -> hosted child. Dashboard: child runs_on host.
        WireEdgeKind::Hosts => (
            edge.to.clone(),
            edge.from.clone(),
            to_public.clone(),
            from_public.clone(),
            EDGE_KIND_RUNS_ON,
            edge.note.clone(),
        ),
        WireEdgeKind::DependsOn => (
            edge.from.clone(),
            edge.to.clone(),
            from_public.clone(),
            to_public.clone(),
            EDGE_KIND_DEPENDS_ON,
            edge.note.clone(),
        ),
        WireEdgeKind::Startup => (
            edge.from.clone(),
            edge.to.clone(),
            from_public.clone(),
            to_public.clone(),
            EDGE_KIND_STARTS_AFTER,
            edge.note.clone(),
        ),
        WireEdgeKind::RouteDestination => {
            let label = edge.note.clone().or_else(|| {
                wire_nodes
                    .get(edge.from.as_str())
                    .and_then(|node| extract_route_access_label(&node.metadata))
            });
            (
                edge.from.clone(),
                edge.to.clone(),
                from_public.clone(),
                to_public.clone(),
                EDGE_KIND_ROUTES_TO,
                label,
            )
        }
        WireEdgeKind::RouteVia => (
            edge.from.clone(),
            edge.to.clone(),
            from_public.clone(),
            to_public.clone(),
            EDGE_KIND_VIA,
            edge.note.clone(),
        ),
    };
    Some(Edge {
        from,
        to,
        kind,
        label,
        from_internal_id,
        to_internal_id,
    })
}

fn assign_hosts(nodes: &mut [Node], edges: &[Edge]) {
    // Pick the lexicographically smallest internal host target deterministically
    // even if edges arrived out of order.
    for node in nodes {
        let best = edges
            .iter()
            .filter(|edge| {
                edge.kind == EDGE_KIND_RUNS_ON && edge.from_internal_id == node.internal_id
            })
            .min_by(|left, right| left.to_internal_id.cmp(&right.to_internal_id));
        let Some(edge) = best else {
            continue;
        };
        node.host = Some(edge.to.clone());
        node.host_internal_id = Some(edge.to_internal_id.clone());
    }
}

fn convert_violations(
    violations: &[crate::otti::wire::Violation],
    internal_to_public: &BTreeMap<String, String>,
) -> Vec<ViolationView> {
    violations
        .iter()
        .map(|violation| ViolationView {
            rule: violation.rule.clone(),
            severity: violation.severity,
            node: violation
                .node
                .as_ref()
                .map(|id| resolve_public_id(id, internal_to_public)),
            key: violation.key.clone(),
            value: violation.value.clone(),
            candidates: violation
                .candidates
                .iter()
                .map(|id| resolve_public_id(id, internal_to_public))
                .collect(),
        })
        .collect()
}

fn resolve_public_id(id: &str, internal_to_public: &BTreeMap<String, String>) -> String {
    internal_to_public
        .get(id)
        .cloned()
        .unwrap_or_else(|| id.to_owned())
}

fn build_reverse_edges(graph: &Graph) -> BTreeMap<&str, Vec<&Edge>> {
    let mut reverse: BTreeMap<&str, Vec<&Edge>> = BTreeMap::new();
    for edge in graph.edges.iter().filter(|edge| edge.is_propagating()) {
        reverse
            .entry(edge.to_internal_id.as_str())
            .or_default()
            .push(edge);
    }
    for list in reverse.values_mut() {
        list.sort_by(|left, right| {
            (&left.from_internal_id, left.kind).cmp(&(&right.from_internal_id, right.kind))
        });
    }
    reverse
}

fn collect_affected_nodes(
    graph: &Graph,
    reverse: &BTreeMap<&str, Vec<&Edge>>,
    target_internal: &str,
) -> BTreeMap<String, Affected> {
    let mut seen: BTreeMap<String, Affected> = BTreeMap::new();
    let mut queue = VecDeque::from([(target_internal.to_owned(), 0usize)]);
    while let Some((current_internal, depth)) = queue.pop_front() {
        let Some(edges) = reverse.get(current_internal.as_str()) else {
            continue;
        };
        for edge in edges {
            if edge.from_internal_id == target_internal || seen.contains_key(&edge.from_internal_id)
            {
                continue;
            }
            let Some(node) = graph.get_node_by_internal(&edge.from_internal_id) else {
                continue;
            };
            let through = graph
                .get_node_by_internal(&current_internal)
                .map(|node| node.id.clone())
                .unwrap_or_else(|| current_internal.clone());
            seen.insert(
                edge.from_internal_id.clone(),
                Affected {
                    id: node.id.clone(),
                    internal_id: edge.from_internal_id.clone(),
                    kind: node.kind.clone(),
                    label: node.label.clone(),
                    tier: node.tier,
                    depth: depth + 1,
                    through,
                    edge: edge.kind,
                },
            );
            queue.push_back((edge.from_internal_id.clone(), depth + 1));
        }
    }
    seen
}

fn summarize_affected(affected: &[Affected]) -> BlastSummary {
    let mut summary = BlastSummary::default();
    for item in affected {
        match item.kind.as_str() {
            NODE_KIND_SERVICE => summary.services += 1,
            NODE_KIND_CONTAINER => summary.containers += 1,
            NODE_KIND_VM | NODE_KIND_MACHINE => summary.hosts += 1,
            NODE_KIND_ROUTE => summary.routes += 1,
            _ => {}
        }
        let is_top_tier = item.tier == Some(TOP_TIER)
            && matches!(item.kind.as_str(), NODE_KIND_SERVICE | NODE_KIND_CONTAINER);
        if is_top_tier {
            summary.tier1.push(item.id.clone());
        }
    }
    summary
}

fn build_display_label(node: &crate::otti::wire::Node) -> String {
    for key in METADATA_KEYS_DISPLAY_LABEL {
        let Some(candidate) = node.metadata.get(key).and_then(Value::as_str) else {
            continue;
        };
        let candidate = candidate.trim();
        if !candidate.is_empty() {
            return candidate.to_owned();
        }
    }
    node.public_id.clone()
}

fn parse_tier(metadata: &BTreeMap<String, Value>) -> Option<u8> {
    for key in METADATA_KEYS_TIER {
        let Some(value) = metadata.get(key) else {
            continue;
        };
        let parsed = match value {
            Value::Number(number) => number.as_u64().and_then(|value| u8::try_from(value).ok()),
            Value::String(text) => text.trim().parse::<u8>().ok(),
            _ => None,
        };
        if parsed.is_some() {
            return parsed;
        }
    }
    None
}

fn extract_route_access_label(metadata: &BTreeMap<String, Value>) -> Option<String> {
    for key in METADATA_KEYS_ACCESS {
        let Some(candidate) = metadata.get(key).and_then(Value::as_str) else {
            continue;
        };
        let candidate = candidate.trim();
        if !candidate.is_empty() {
            return Some(candidate.to_owned());
        }
    }
    None
}
