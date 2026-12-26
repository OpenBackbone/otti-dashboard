# Integration test fixtures

Raw wire-format response fixtures served by the local mock servers. Every
value is synthetic (`host-a`, `app.example.test`); no real homelab names,
addresses, tokens or captured responses are stored here. The JSON shapes are
taken from the upstream wire definitions and docs below, not guessed.

## `otti_graph.json`

Response body of `OpenBackbone/otti` `v0.2.0` `GET /v1/graph` (the response
carries a strong `ETag` with `revision`). Field names, optional fields and
enum casing come from `crates/otti-api/src/graph.rs` (`Graph`, `Node`,
`Edge`, `Violation`, `NodeState`, `EdgeKind`, `Severity`), and the endpoint
is served by `crates/otti-server/src/read_routes.rs` (`get_graph`). The
fixture is a synthetic instance of that contract.

## `otti_changes.json`

Response body of `OpenBackbone/otti` `v0.2.0` `GET /v1/changes` (with its own
strong `ETag`). Keys and enum casing come from
`crates/otti-api/src/change.rs` (`Change`, `ChangeTouch`, `ChangeState`);
timestamps use RFC 3339 from `crates/otti-api/src/timestamp.rs`
(`Timestamp`). The endpoint is served by
`crates/otti-server/src/change_routes.rs` (`list_changes`). The fixture is a
synthetic instance of that contract.

## `prometheus_query.json`

Response body of the Prometheus HTTP API `GET /api/v1/query` for an instant
vector (`status`, `data.resultType`, `data.result[].metric`,
`value: [timestamp, "sample"]`). The format is documented under
<https://prometheus.io/docs/prometheus/latest/querying/api/#instant-queries>
and parsed by `src/live/prom.rs` (`query_prometheus`). The sample labels and
timestamp are synthetic.
