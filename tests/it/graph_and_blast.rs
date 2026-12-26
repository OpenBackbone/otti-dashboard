use otti_dashboard::constant::{EDGE_KIND_RUNS_ON, NODE_KIND_SERVICE};
use otti_dashboard::graph::{Graph, ResolveError, ResolveError::Ambiguous};
use otti_dashboard::otti::wire::{Edge, EdgeKind, Node, NodeState};

use crate::common::constant::*;
use crate::common::{build_duplicate_wire_graph, build_wire_graph};

#[test]
fn reject_ambiguous_duplicate_identities() {
    let (graph, _) = Graph::build_from_otti(&build_duplicate_wire_graph());
    let expected_candidates = vec![
        TEST_DUPLICATE_HOST_INTERNAL_A.to_owned(),
        TEST_DUPLICATE_HOST_INTERNAL_B.to_owned(),
    ];
    assert_eq!(
        graph.resolve_node(TEST_DUPLICATE_HOST_ID).unwrap_err(),
        Ambiguous {
            candidates: expected_candidates.clone()
        }
    );
    assert_eq!(
        graph.resolve_node(TEST_DUPLICATE_SHARED_ALIAS).unwrap_err(),
        Ambiguous {
            candidates: expected_candidates.clone()
        }
    );
    assert_eq!(
        graph.build_blast(TEST_DUPLICATE_HOST_ID).unwrap_err(),
        Ambiguous {
            candidates: expected_candidates.clone()
        }
    );
    assert_eq!(
        graph.build_blast(TEST_DUPLICATE_SHARED_ALIAS).unwrap_err(),
        Ambiguous {
            candidates: expected_candidates
        }
    );

    // Internal IDs preserve identity and never merge unrelated dependencies.
    let first_host = graph.resolve_node(TEST_DUPLICATE_HOST_INTERNAL_A).unwrap();
    assert_eq!(
        (first_host.id.as_str(), first_host.internal_id.as_str()),
        (TEST_DUPLICATE_HOST_ID, TEST_DUPLICATE_HOST_INTERNAL_A)
    );
    let first_blast = graph.build_blast(TEST_DUPLICATE_HOST_INTERNAL_A).unwrap();
    assert_eq!(first_blast.internal_id, TEST_DUPLICATE_HOST_INTERNAL_A);
    assert_eq!(first_blast.affected.len(), 1);
    assert_eq!(first_blast.affected[0].id, TEST_DUPLICATE_CHILD_ID_A);
    assert_eq!(
        first_blast.affected[0].internal_id,
        TEST_DUPLICATE_CHILD_INTERNAL_A
    );
    let second_blast = graph.build_blast(TEST_DUPLICATE_HOST_INTERNAL_B).unwrap();
    assert_eq!(second_blast.internal_id, TEST_DUPLICATE_HOST_INTERNAL_B);
    assert_eq!(second_blast.affected.len(), 1);
    assert_eq!(second_blast.affected[0].id, TEST_DUPLICATE_CHILD_ID_B);
    assert_eq!(
        second_blast.affected[0].internal_id,
        TEST_DUPLICATE_CHILD_INTERNAL_B
    );
    assert_eq!(
        graph.get_public_id_for_internal(TEST_DUPLICATE_HOST_INTERNAL_A),
        Some(TEST_DUPLICATE_HOST_ID)
    );
    assert_eq!(
        graph.get_public_id_for_internal(TEST_DUPLICATE_CHILD_INTERNAL_B),
        Some(TEST_DUPLICATE_CHILD_ID_B)
    );
    assert_eq!(graph.get_public_id_for_internal("missing"), None);
    assert_eq!(
        graph.resolve_node("missing").unwrap_err(),
        ResolveError::NotFound
    );
}

#[test]
fn serialize_edges_with_distinct_internal_ids_for_duplicate_public_ids() {
    let (graph, _) = Graph::build_from_otti(&build_duplicate_wire_graph());
    let value = serde_json::to_value(&graph).unwrap();
    let edges = value["edges"].as_array().unwrap();
    assert_eq!(edges.len(), 2);
    let first = edges
        .iter()
        .find(|edge| edge["from_internal_id"] == TEST_DUPLICATE_CHILD_INTERNAL_A)
        .expect("first duplicate child edge");
    assert_eq!(first["from"], TEST_DUPLICATE_CHILD_ID_A);
    assert_eq!(first["to"], TEST_DUPLICATE_HOST_ID);
    assert_eq!(first["to_internal_id"], TEST_DUPLICATE_HOST_INTERNAL_A);
    let second = edges
        .iter()
        .find(|edge| edge["from_internal_id"] == TEST_DUPLICATE_CHILD_INTERNAL_B)
        .expect("second duplicate child edge");
    assert_eq!(second["from"], TEST_DUPLICATE_CHILD_ID_B);
    assert_eq!(second["to"], TEST_DUPLICATE_HOST_ID);
    assert_eq!(second["to_internal_id"], TEST_DUPLICATE_HOST_INTERNAL_B);
    assert_ne!(first["to_internal_id"], second["to_internal_id"]);
}

#[test]
fn check_translated_graph_direction_blast_and_route_via() {
    let wire = build_wire_graph();
    let (graph, violations) = Graph::build_from_otti(&wire);
    assert_eq!(violations.len(), 1);
    assert_eq!(violations[0].node.as_deref(), Some(TEST_WEB_ID));
    let runs_edge = graph
        .edges
        .iter()
        .find(|edge| edge.kind == EDGE_KIND_RUNS_ON && edge.from == TEST_VM_ID)
        .expect("hosts edge reversed to runs_on");
    assert_eq!(runs_edge.to, TEST_HOST_ID);
    let blast = graph.build_blast(TEST_WEB_ID).unwrap();
    assert!(blast
        .affected
        .iter()
        .any(|affected| affected.id == TEST_ROUTE_ID));
    let host_blast = graph.build_blast(TEST_HOST_ID).unwrap();
    assert!(host_blast
        .affected
        .iter()
        .any(|affected| affected.id == TEST_VM_ID));
    assert!(host_blast
        .affected
        .iter()
        .any(|affected| affected.id == TEST_WEB_ID && affected.depth == 1));
    assert!(host_blast
        .affected
        .iter()
        .any(|affected| affected.id == TEST_ROUTE_ID));

    // Route via direction: via -> route relation propagates from route back to via.
    let mut wire_with_via = build_wire_graph();
    wire_with_via.nodes.push(Node {
        id: TEST_CADDY_INTERNAL_ID.to_owned(),
        public_id: TEST_CADDY_ID.to_owned(),
        aliases: Vec::new(),
        kind: NODE_KIND_SERVICE.to_owned(),
        state: NodeState::Alive,
        reporter: None,
        metadata: Default::default(),
    });
    wire_with_via.edges.push(Edge {
        from: TEST_ROUTE_INTERNAL_ID.to_owned(),
        to: TEST_CADDY_INTERNAL_ID.to_owned(),
        kind: EdgeKind::RouteVia,
        note: None,
    });
    let (graph_with_via, _) = Graph::build_from_otti(&wire_with_via);
    assert!(graph_with_via
        .build_blast(TEST_CADDY_ID)
        .unwrap()
        .affected
        .iter()
        .any(|affected| affected.id == TEST_ROUTE_ID));
}
