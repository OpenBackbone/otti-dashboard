//! Constants shared by integration tests.

/// Otti read token used by the primary client tests.
pub const TEST_OTTI_TOKEN: &str = "secret-read-token-123";
/// Wrong token used to exercise authorization failures.
pub const TEST_WRONG_TOKEN: &str = "wrong-secret-token-999";
/// Token used by the server integration tests.
pub const TEST_BASIC_TOKEN: &str = "test-token";
/// Token used by the duplicate-identity integration tests.
pub const TEST_DUPLICATE_TOKEN: &str = "duplicate-token";
/// Owner token ID attached to fixture changes.
pub const TEST_OWNER_TOKEN_ID: &str = "tok-owner";
/// Actor attached to fixture changes.
pub const TEST_ACTOR: &str = "agent";
/// Loopback bind address for mock servers.
pub const TEST_BIND_ADDRESS: &str = "127.0.0.1:0";
/// Unreachable Prometheus URL for tests that do not need live data.
pub const TEST_UNREACHABLE_PROMETHEUS_URL: &str = "http://127.0.0.1:1";
/// Grafana URL used by live status tests.
pub const TEST_GRAFANA_URL: &str = "https://grafana.example.test";
/// Grafana dashboard UID override used by settings tests.
pub const TEST_GRAFANA_DASHBOARD_OVERRIDE: &str = "custom-dashboard";
/// Blank environment value used to exercise required-variable checks.
pub const TEST_BLANK_ENV_VALUE: &str = "   ";
/// Placeholder URL used to check redacted settings debug output.
pub const TEST_PLACEHOLDER_URL: &str = "http://x";
/// Token used by the truncation-boundary redaction regression test.
pub const TEST_BOUNDARY_TOKEN: &str = "Zr4qLm9Xv2Kp7Tb5Wc8N";
/// Padding character placed before a token in the truncation-boundary test.
pub const TEST_BOUNDARY_PADDING: &str = "#";
/// Original graph ETag.
pub const TEST_GRAPH_ETAG: &str = "\"g1\"";
/// Original changes ETag.
pub const TEST_CHANGES_ETAG: &str = "\"c1\"";
/// Second changes ETag used for independent revision tests.
pub const TEST_CHANGES_ETAG_SECOND: &str = "\"c2\"";
/// Strong ETag returned by mismatched-304 mock responses.
pub const TEST_MISMATCHED_ETAG: &str = "\"mismatch\"";
/// Original graph revision.
pub const TEST_GRAPH_REVISION: &str = "rev-1";
/// Changes revision derived from the first changes ETag.
pub const TEST_CHANGES_REVISION: &str = "c1";
/// Changes revision derived from the second changes ETag.
pub const TEST_CHANGES_REVISION_SECOND: &str = "c2";
/// Timeout for test HTTP clients, in seconds.
pub const TEST_HTTP_TIMEOUT_SECONDS: u64 = 5;
/// Fast refresh interval used by server tests, in seconds.
pub const TEST_REFRESH_SECONDS_FAST: u64 = 1;
/// Normal refresh interval used by live status fixtures, in seconds.
pub const TEST_REFRESH_SECONDS_NORMAL: u64 = 15;
/// Short refresh interval used by staleness tests, in seconds.
pub const TEST_REFRESH_SECONDS_SHORT: u64 = 5;
/// Long refresh interval used by staleness tests, in seconds.
pub const TEST_REFRESH_SECONDS_LONG: u64 = 20;
/// Age of a discovery fixture used by staleness tests, in seconds.
pub const TEST_STALE_AGE_SECONDS: i64 = 60;
/// Poll interval used by waiting helpers, in milliseconds.
pub const TEST_POLL_INTERVAL_MILLIS: u64 = 100;
/// Standard number of poll attempts.
pub const TEST_WAIT_ATTEMPTS: usize = 60;
/// Opened timestamp of the first fixture change.
pub const TEST_CHANGE_OPENED_AT: &str = "2026-12-19T00:00:00Z";
/// Expiry timestamp of the first fixture change.
pub const TEST_CHANGE_EXPIRES_AT: &str = "2026-12-19T01:00:00Z";
/// Opened timestamp of the second fixture change.
pub const TEST_CHANGE_SECOND_OPENED_AT: &str = "2026-12-19T00:10:00Z";
/// Expiry timestamp of the second fixture change.
pub const TEST_CHANGE_SECOND_EXPIRES_AT: &str = "2026-12-19T01:10:00Z";
/// Lease length attached to fixture changes, in seconds.
pub const TEST_LEASE_SECONDS: u32 = 3600;
/// Probe latency used by live status fixtures, in milliseconds.
pub const TEST_SAMPLE_LATENCY_MILLIS: u64 = 12;
/// Probe latency used by the mock Prometheus server, in seconds.
pub const TEST_SAMPLE_LATENCY_SECONDS: &str = "0.012";
/// Sample timestamp used by mock Prometheus query responses.
pub const TEST_SAMPLE_TIMESTAMP: u64 = 0;
/// Host public ID used by the primary fixture graph.
pub const TEST_HOST_ID: &str = "host-a";
/// Host alias used by alias-only host label tests.
pub const TEST_HOST_ALIAS: &str = "host-a-ssh";
/// Host internal ID used by the primary fixture graph.
pub const TEST_HOST_INTERNAL_ID: &str = "n-host";
/// Host reporter used by the primary fixture graph.
pub const TEST_HOST_REPORTER: &str = "r-host";
/// VM public ID used by the primary fixture graph.
pub const TEST_VM_ID: &str = "vm-a";
/// VM internal ID used by the primary fixture graph.
pub const TEST_VM_INTERNAL_ID: &str = "n-vm";
/// Container public ID used by the primary fixture graph.
pub const TEST_WEB_ID: &str = "host-a/app/web";
/// Container internal ID used by the primary fixture graph.
pub const TEST_WEB_INTERNAL_ID: &str = "n-web";
/// Prometheus container name for the primary container fixture.
pub const TEST_WEB_CONTAINER_NAME: &str = "app-web-1";
/// Native service public ID used by the primary fixture graph.
pub const TEST_NATIVE_ID: &str = "host-a/default/native";
/// Native service internal ID used by the primary fixture graph.
pub const TEST_NATIVE_INTERNAL_ID: &str = "n-native";
/// Route public ID used by the primary fixture graph.
pub const TEST_ROUTE_ID: &str = "app.example.test";
/// Route internal ID used by the primary fixture graph.
pub const TEST_ROUTE_INTERNAL_ID: &str = "n-route";
/// Caddy public ID used by route-via fixtures.
pub const TEST_CADDY_ID: &str = "caddy";
/// Caddy internal ID used by route-via fixtures.
pub const TEST_CADDY_INTERNAL_ID: &str = "n-caddy";
/// Violation rule ID used by the primary fixture graph.
pub const TEST_VIOLATION_RULE: &str = "test.rule";
/// Docker image metadata used by the primary fixture graph.
pub const TEST_DOCKER_IMAGE: &str = "app/web:1";
/// Designation metadata used by the native service fixture.
pub const TEST_DESIGNATION: &str = "app";
/// First change ID used by the primary fixture graph.
pub const TEST_CHANGE_ID: &str = "chg-1";
/// First change intent used by the primary fixture graph.
pub const TEST_CHANGE_INTENT: &str = "update web";
/// First change touch text used by the primary fixture graph.
pub const TEST_CHANGE_TOUCH_TEXT: &str = "web";
/// Second change ID used by server tests.
pub const TEST_CHANGE_ID_SECOND: &str = "chg-2";
/// Second change intent used by server tests.
pub const TEST_CHANGE_INTENT_SECOND: &str = "update vm";
/// Second change touch text used by server tests.
pub const TEST_CHANGE_TOUCH_TEXT_SECOND: &str = "vm-a";
/// First duplicate change ID.
pub const TEST_DUPLICATE_CHANGE_A: &str = "chg-a";
/// Second duplicate change ID.
pub const TEST_DUPLICATE_CHANGE_B: &str = "chg-b";
/// Duplicate graph revision.
pub const TEST_DUPLICATE_REVISION: &str = "rev-dup";
/// Duplicate host public ID.
pub const TEST_DUPLICATE_HOST_ID: &str = "host-dup";
/// Shared alias for the duplicate host nodes.
pub const TEST_DUPLICATE_SHARED_ALIAS: &str = "shared";
/// First duplicate host internal ID.
pub const TEST_DUPLICATE_HOST_INTERNAL_A: &str = "n-dup-a";
/// Second duplicate host internal ID.
pub const TEST_DUPLICATE_HOST_INTERNAL_B: &str = "n-dup-b";
/// First duplicate host reporter.
pub const TEST_DUPLICATE_REPORTER_A: &str = "rep-a";
/// Second duplicate host reporter.
pub const TEST_DUPLICATE_REPORTER_B: &str = "rep-b";
/// First duplicate child public ID.
pub const TEST_DUPLICATE_CHILD_ID_A: &str = "host-dup/default/a";
/// Second duplicate child public ID.
pub const TEST_DUPLICATE_CHILD_ID_B: &str = "host-dup/default/b";
/// First duplicate child internal ID.
pub const TEST_DUPLICATE_CHILD_INTERNAL_A: &str = "n-child-a";
/// Second duplicate child internal ID.
pub const TEST_DUPLICATE_CHILD_INTERNAL_B: &str = "n-child-b";
/// Unmatched container name returned by the mock Prometheus server.
pub const TEST_GHOST_CONTAINER_NAME: &str = "ghost-1";
/// Probe identifier for the primary web service.
pub const TEST_WEB_PROBE_IDENTIFIER: &str = "web";
/// Metadata key for a container image on a fixture graph node.
pub const TEST_METADATA_KEY_DOCKER_IMAGE: &str = "docker.image";
/// Metadata key for a service designation on a fixture graph node.
pub const TEST_METADATA_KEY_DESIGNATION: &str = "designation";
/// Metadata key for route access mode on a fixture graph node.
pub const TEST_METADATA_KEY_ACCESS: &str = "access";
/// On-demand container public ID.
pub const TEST_IDLE_ID: &str = "host-a/app/idle";
/// On-demand container internal ID.
pub const TEST_IDLE_INTERNAL_ID: &str = "n-idle";
/// On-demand container Prometheus name.
pub const TEST_IDLE_CONTAINER_NAME: &str = "app-idle-1";
/// On-demand container probe key.
pub const TEST_IDLE_PROBE_KEY: &str = "idle";
/// Unknown remote container public ID.
pub const TEST_REMOTE_ID: &str = "host-a/app/remote";
/// Unknown remote container internal ID.
pub const TEST_REMOTE_INTERNAL_ID: &str = "n-remote";
/// Unknown remote container probe key.
pub const TEST_REMOTE_PROBE_KEY: &str = "remote";
/// Solo Gitea project container public ID.
pub const TEST_GITEA_ID: &str = "host-a/gitea/server";
/// Solo Gitea project container internal ID.
pub const TEST_GITEA_INTERNAL_ID: &str = "n-gitea";
/// Solo Gitea project name used as its Prometheus name and probe key.
pub const TEST_GITEA_PROJECT_NAME: &str = "gitea";
/// Solo Minecraft project name used as its probe key.
pub const TEST_MINECRAFT_PROJECT_NAME: &str = "minecraft";
/// Solo Xbox redirect project name used as its probe key.
pub const TEST_XBOX_REDIRECT_PROJECT_NAME: &str = "xbox-redirect";
/// Solo Minecraft project container public ID.
pub const TEST_MINECRAFT_ID: &str = "host-a/minecraft/mc";
/// Solo Minecraft project container internal ID.
pub const TEST_MINECRAFT_INTERNAL_ID: &str = "n-minecraft";
/// Solo Xbox redirect project container public ID.
pub const TEST_XBOX_REDIRECT_ID: &str = "host-a/xbox-redirect/nginx";
/// Solo Xbox redirect project container internal ID.
pub const TEST_XBOX_REDIRECT_INTERNAL_ID: &str = "n-xbox-redirect";
/// Multi-container Loki public ID.
pub const TEST_OBS_LOKI_ID: &str = "host-a/obs/loki";
/// Multi-container Loki internal ID.
pub const TEST_OBS_LOKI_INTERNAL_ID: &str = "n-loki";
/// Multi-container Loki Prometheus name.
pub const TEST_OBS_LOKI_CONTAINER_NAME: &str = "obs-loki-1";
/// Multi-container Prometheus public ID.
pub const TEST_OBS_PROMETHEUS_ID: &str = "host-a/obs/prom";
/// Multi-container Prometheus internal ID.
pub const TEST_OBS_PROMETHEUS_INTERNAL_ID: &str = "n-prom";
/// Multi-container Prometheus Prometheus name.
pub const TEST_OBS_PROMETHEUS_CONTAINER_NAME: &str = "obs-prom-1";
/// Shared multi-container project name that must not collapse onto one container.
pub const TEST_OBS_PROJECT_NAME: &str = "obs";
/// Wrapper-suffix container public ID.
pub const TEST_WRAPPED_ID: &str = "host-a/app/wrapped";
/// Wrapper-suffix container internal ID.
pub const TEST_WRAPPED_INTERNAL_ID: &str = "n-wrapped";
/// Wrapper-suffix container Prometheus name.
pub const TEST_WRAPPED_CONTAINER_NAME: &str = "wrapped-container";
/// Prometheus container name shared by alpha live-status fixtures.
pub const TEST_ALPHA_CONTAINER_NAME: &str = "app-alpha-1";
/// Prometheus container name shared by beta live-status fixtures.
pub const TEST_BETA_CONTAINER_NAME: &str = "app-beta-1";
/// Lowercase authorization header name used by test mocks.
pub const TEST_HEADER_AUTHORIZATION: &str = "authorization";
/// First duplicate fixture change intent.
pub const TEST_DUPLICATE_CHANGE_INTENT_A: &str = "change a";
/// Second duplicate fixture change intent.
pub const TEST_DUPLICATE_CHANGE_INTENT_B: &str = "change b";
/// Prefix of the mock reflected failure title.
pub const TEST_REFLECTED_FAILURE_TITLE_PREFIX: &str = "upstream ";
/// Suffix after the source in the mock reflected failure title.
pub const TEST_REFLECTED_FAILURE_TITLE_SOURCE_SUFFIX: &str = " failure (";
/// Prefix of the mock reflected failure detail.
pub const TEST_REFLECTED_FAILURE_DETAIL_PREFIX: &str = "upstream rejected request with ";
/// Prefix of the mock unauthorized reflected title.
pub const TEST_REFLECTED_UNAUTHORIZED_TITLE_PREFIX: &str = "bad credentials ";
/// Prefix of the mock unauthorized reflected detail.
pub const TEST_REFLECTED_UNAUTHORIZED_DETAIL_PREFIX: &str = "reflected header: ";
/// Prefix of the mock reflected raw text body.
pub const TEST_REFLECTED_TEXT_PREFIX: &str = "upstream failure echoing ";
/// Closing parenthesis of a mock reflected title.
pub const TEST_CLOSING_PARENTHESIS: &str = ")";
/// Mock source name for graph failures.
pub const TEST_PROBLEM_SOURCE_GRAPH: &str = "graph";
/// Mock source name for changes failures.
pub const TEST_PROBLEM_SOURCE_CHANGES: &str = "changes";
/// Prometheus result type used by mock query responses.
pub const TEST_PROMETHEUS_RESULT_TYPE_VECTOR: &str = "vector";
/// Prometheus success sample value used by mock query responses.
pub const TEST_PROMETHEUS_VALUE_ONE: &str = "1";
/// Lowercase If-None-Match header name used by test mocks.
pub const TEST_HEADER_IF_NONE_MATCH: &str = "if-none-match";
/// Media type for RFC 9457 problem responses.
pub const TEST_PROBLEM_MEDIA_TYPE: &str = "application/problem+json";
/// Generic problem type URI used by test mocks.
pub const TEST_PROBLEM_TYPE: &str = "about:blank";
/// Unauthorized problem title used by test mocks.
pub const TEST_PROBLEM_TITLE_UNAUTHORIZED: &str = "Unauthorized";
/// Unauthorized problem detail used by test mocks.
pub const TEST_PROBLEM_DETAIL_UNAUTHORIZED: &str = "bad token";
/// Unauthorized problem code used by test mocks.
pub const TEST_PROBLEM_CODE_UNAUTHORIZED: &str = "unauthorized";
/// Internal problem code used by test mocks.
pub const TEST_PROBLEM_CODE_INTERNAL: &str = "internal";
/// Mock route probe status key for the primary fixture route.
pub const TEST_ROUTE_PROBE_KEY: &str = "route:app.example.test";
/// Unmatched probe key used by live status fixtures.
pub const TEST_UNMATCHED_PROBE_KEY: &str = "unmatched-service";
/// Agentless device public ID used by live status probe fixtures.
pub const TEST_DEVICE_ID: &str = "device-a";
/// Agentless device internal ID used by live status probe fixtures.
pub const TEST_DEVICE_INTERNAL_ID: &str = "n-device-a";
/// Inferred collision key shared by the explicit-precedence test.
pub const TEST_EXPLICIT_PRECEDENCE_KEY: &str = "shared";
/// Earlier public ID whose inferred name would match the collision key.
pub const TEST_EXPLICIT_PRECEDENCE_A_ID: &str = "host-a/a/shared";
/// Internal ID of the earlier inferred node.
pub const TEST_EXPLICIT_PRECEDENCE_A_INTERNAL_ID: &str = "n-precedence-a";
/// Later public ID that explicitly claims the collision key.
pub const TEST_EXPLICIT_PRECEDENCE_B_ID: &str = "host-a/z/other";
/// Internal ID of the later explicit node.
pub const TEST_EXPLICIT_PRECEDENCE_B_INTERNAL_ID: &str = "n-precedence-b";
/// Explicit container name claimed before inferred sample matches.
pub const TEST_EXPLICIT_CONTAINER_NAME: &str = "explicit-container";
/// Explicit probe key claimed before inferred probe matches.
pub const TEST_EXPLICIT_PROBE_KEY: &str = "explicit-probe";
/// Explicit probe key with no Prometheus sample, used to reject inference.
pub const TEST_EXPLICIT_MISSING_PROBE_KEY: &str = "explicit-missing";
/// Public ID shared by duplicate live-status regression nodes.
pub const TEST_DUPLICATE_STATUS_ID: &str = "host-a/app/dup";
/// Internal ID of the first duplicate live-status node.
pub const TEST_DUPLICATE_STATUS_INTERNAL_A: &str = "n-status-dup-a";
/// Internal ID of the second duplicate live-status node.
pub const TEST_DUPLICATE_STATUS_INTERNAL_B: &str = "n-status-dup-b";
/// Public ID shared by two hosts with distinct Prometheus labels.
pub const TEST_DUPLICATE_LIVE_HOST_ID: &str = "host-live-dup";
/// Internal ID of the first duplicate-live host.
pub const TEST_DUPLICATE_LIVE_HOST_INTERNAL_A: &str = "n-live-host-a";
/// Internal ID of the second duplicate-live host.
pub const TEST_DUPLICATE_LIVE_HOST_INTERNAL_B: &str = "n-live-host-b";
/// Prometheus host label of the first duplicate-live host.
pub const TEST_DUPLICATE_LIVE_HOST_LABEL_A: &str = "live-host-a";
/// Prometheus host label of the second duplicate-live host.
pub const TEST_DUPLICATE_LIVE_HOST_LABEL_B: &str = "live-host-b";
/// Public ID of the first duplicate-live container.
pub const TEST_DUPLICATE_LIVE_CONTAINER_ID_A: &str = "host-live-dup/app/alpha";
/// Internal ID of the first duplicate-live container.
pub const TEST_DUPLICATE_LIVE_CONTAINER_INTERNAL_A: &str = "n-live-alpha";
/// Public ID of the second duplicate-live container.
pub const TEST_DUPLICATE_LIVE_CONTAINER_ID_B: &str = "host-live-dup/app/beta";
/// Internal ID of the second duplicate-live container.
pub const TEST_DUPLICATE_LIVE_CONTAINER_INTERNAL_B: &str = "n-live-beta";
/// Shared public ID of two hosts where only the second declares an explicit label.
pub const TEST_EXPLICIT_HOST_ID: &str = "host-explicit-shared";
/// Internal ID (sorting first) of the host without an explicit Prometheus label.
pub const TEST_EXPLICIT_HOST_INTERNAL_A: &str = "n-explicit-host-a";
/// Internal ID (sorting second) of the host with the explicit Prometheus label.
pub const TEST_EXPLICIT_HOST_INTERNAL_B: &str = "n-explicit-host-b";
/// Public ID of the container on the first explicit-label host.
pub const TEST_EXPLICIT_HOST_CONTAINER_ID_A: &str = "host-explicit-shared/app/beta";
/// Internal ID of the container on the first explicit-label host.
pub const TEST_EXPLICIT_HOST_CONTAINER_INTERNAL_A: &str = "n-explicit-container-a";
/// Public ID of the container on the second explicit-label host.
pub const TEST_EXPLICIT_HOST_CONTAINER_ID_B: &str = "host-explicit-shared/app/alpha";
/// Internal ID of the container on the second explicit-label host.
pub const TEST_EXPLICIT_HOST_CONTAINER_INTERNAL_B: &str = "n-explicit-container-b";
/// Shared inferred public ID of two hosts without explicit labels.
pub const TEST_FALLBACK_HOST_ID: &str = "host-fallback-shared";
/// Internal ID (sorting first) of the first fallback-label host.
pub const TEST_FALLBACK_HOST_INTERNAL_A: &str = "n-fallback-host-a";
/// Internal ID (sorting second) of the second fallback-label host.
pub const TEST_FALLBACK_HOST_INTERNAL_B: &str = "n-fallback-host-b";
/// Public ID of the container on the first fallback-label host.
pub const TEST_FALLBACK_CONTAINER_ID_A: &str = "host-fallback-shared/app/alpha";
/// Internal ID of the container on the first fallback-label host.
pub const TEST_FALLBACK_CONTAINER_INTERNAL_A: &str = "n-fallback-container-a";
/// Public ID of the container on the second fallback-label host.
pub const TEST_FALLBACK_CONTAINER_ID_B: &str = "host-fallback-shared/app/beta";
/// Internal ID of the container on the second fallback-label host.
pub const TEST_FALLBACK_CONTAINER_INTERNAL_B: &str = "n-fallback-container-b";
/// Explicit Prometheus host label for the explicit-label host regression test.
pub const TEST_EXPLICIT_LABEL_HOST_PROMETHEUS_LABEL: &str = "metrics-a";
/// Public ID of the host declaring an explicit Prometheus label and a shared alias.
pub const TEST_EXPLICIT_LABEL_HOST_ID: &str = "host-explicit-metrics";
/// Internal ID of the host declaring an explicit Prometheus label and a shared alias.
pub const TEST_EXPLICIT_LABEL_HOST_INTERNAL: &str = "n-explicit-label-host";
/// Public ID of the host relying on the shared inferred label.
pub const TEST_INFERRED_LABEL_HOST_ID: &str = "host-inferred-shared";
/// Internal ID of the host relying on the shared inferred label.
pub const TEST_INFERRED_LABEL_HOST_INTERNAL: &str = "n-inferred-label-host";
/// Public ID of the container on the explicit-label host.
pub const TEST_EXPLICIT_LABEL_CONTAINER_ID: &str = "host-explicit-metrics/app/alpha";
/// Internal ID of the container on the explicit-label host.
pub const TEST_EXPLICIT_LABEL_CONTAINER_INTERNAL: &str = "n-explicit-label-container";
/// Public ID of the container on the inferred-label host.
pub const TEST_INFERRED_LABEL_CONTAINER_ID: &str = "host-inferred-shared/app/beta";
/// Internal ID of the container on the inferred-label host.
pub const TEST_INFERRED_LABEL_CONTAINER_INTERNAL: &str = "n-inferred-label-container";
/// Malformed ETag containing a quoted list with a comma.
pub const TEST_INVALID_ETAG_LIST: &str = "\"a\", \"b\"";
/// Malformed ETag containing an embedded newline.
pub const TEST_INVALID_ETAG_NEWLINE: &str = "\"bad\nvalue\"";
/// Valid strong ETag with simple visible text.
pub const TEST_VALID_ETAG_SIMPLE: &str = "\"rev-1\"";
/// Valid strong ETag containing path and separator characters.
pub const TEST_VALID_ETAG_PATH: &str = "\"v1/abc:123\"";
/// Valid strong ETag containing UTF-8 obs-text.
pub const TEST_UTF8_ETAG: &str = "\"rev-é\"";
/// JSON field for the graph or changes revision in API responses.
pub const TEST_JSON_FIELD_REVISION: &str = "revision";
/// JSON field listing graph nodes.
pub const TEST_JSON_FIELD_NODES: &str = "nodes";
/// JSON field listing graph edges.
pub const TEST_JSON_FIELD_EDGES: &str = "edges";
/// JSON field listing graph violations.
pub const TEST_JSON_FIELD_VIOLATIONS: &str = "violations";
/// JSON field naming a violation rule.
pub const TEST_JSON_FIELD_RULE: &str = "rule";
/// JSON field for a node or change public ID.
pub const TEST_JSON_FIELD_ID: &str = "id";
/// JSON field for a node internal Otti ID.
pub const TEST_JSON_FIELD_INTERNAL_ID: &str = "internal_id";
/// JSON field for a node host internal Otti ID.
pub const TEST_JSON_FIELD_HOST_INTERNAL_ID: &str = "host_internal_id";
/// JSON field naming a node on a violation.
pub const TEST_JSON_FIELD_NODE: &str = "node";
/// JSON field naming an edge kind.
pub const TEST_JSON_FIELD_KIND: &str = "kind";
/// JSON field naming an edge source public ID.
pub const TEST_JSON_FIELD_FROM: &str = "from";
/// JSON field naming an edge target public ID.
pub const TEST_JSON_FIELD_TO: &str = "to";
/// JSON field naming an edge source internal ID.
pub const TEST_JSON_FIELD_FROM_INTERNAL_ID: &str = "from_internal_id";
/// JSON field naming an edge target internal ID.
pub const TEST_JSON_FIELD_TO_INTERNAL_ID: &str = "to_internal_id";
/// JSON field listing changes or open changes.
pub const TEST_JSON_FIELD_CHANGES: &str = "changes";
/// JSON field carrying an API or upstream error message.
pub const TEST_JSON_FIELD_ERROR: &str = "error";
/// JSON field carrying a status string.
pub const TEST_JSON_FIELD_STATUS: &str = "status";
/// JSON field listing blast-radius affected nodes.
pub const TEST_JSON_FIELD_AFFECTED: &str = "affected";
/// JSON field listing live service tiles.
pub const TEST_JSON_FIELD_SERVICES: &str = "services";
/// JSON field listing live hosts.
pub const TEST_JSON_FIELD_HOSTS: &str = "hosts";
/// JSON field listing ambiguous resolution candidates.
pub const TEST_JSON_FIELD_CANDIDATES: &str = "candidates";
/// JSON field listing a tile's containers.
pub const TEST_JSON_FIELD_CONTAINERS: &str = "containers";
/// JSON field listing a change's touches.
pub const TEST_JSON_FIELD_TOUCHES: &str = "touches";
/// JSON field listing live status warnings.
pub const TEST_JSON_FIELD_WARNINGS: &str = "warnings";
/// JSON field carrying the observability refresh error.
pub const TEST_JSON_FIELD_OBSERVABILITY_ERROR: &str = "observability_error";
/// JSON field carrying a tile's external URL.
pub const TEST_JSON_FIELD_EXTERNAL_URL: &str = "external_url";
/// JSON field listing external route probe views.
pub const TEST_JSON_FIELD_EXTERNALS: &str = "externals";
/// JSON field indicating route access mode.
pub const TEST_JSON_FIELD_ACCESS: &str = "access";
/// JSON field carrying a host liveness state.
pub const TEST_JSON_FIELD_STATE: &str = "state";
/// JSON field naming a container.
pub const TEST_JSON_FIELD_NAME: &str = "name";
/// JSON field listing internal node IDs on a change.
pub const TEST_JSON_FIELD_INTERNAL_NODE_IDS: &str = "internal_node_ids";
/// Unknown node ID used by the blast API 404 test.
pub const TEST_UNKNOWN_NODE_ID: &str = "unknown";
/// Unknown static asset path used by the asset 404 test.
pub const TEST_UNKNOWN_ASSET_PATH: &str = "/missing-asset.js";
/// Removed annotations endpoint path checked by the API test.
pub const TEST_REMOVED_ANNOTATIONS_PATH: &str = "/api/annotations";
/// Removed model endpoint path checked by the API test.
pub const TEST_REMOVED_MODEL_PATH: &str = "/api/model";
/// Base path for blast-radius API requests.
pub const TEST_API_BLAST_PREFIX: &str = "/api/blast";
/// Query parameter prefix filtering changes by node.
pub const TEST_CHANGES_NODE_QUERY_PREFIX: &str = "?node=";
/// Path of the raw Otti `GET /v1/graph` fixture relative to the package root.
pub const OTTI_GRAPH_FIXTURE_PATH: &str = "tests/it/data/otti_graph.json";
/// Path of the raw Otti `GET /v1/changes` fixture relative to the package root.
pub const OTTI_CHANGES_FIXTURE_PATH: &str = "tests/it/data/otti_changes.json";
/// Path of the raw Prometheus `GET /api/v1/query` fixture relative to the package root.
pub const PROMETHEUS_QUERY_FIXTURE_PATH: &str = "tests/it/data/prometheus_query.json";
/// Synthetic host public IP used by address-separation live-status tests.
pub const TEST_HOST_PUBLIC_IP: &str = "203.0.113.10";
/// Synthetic host LAN IP used by address-separation live-status tests.
pub const TEST_HOST_LAN_IP: &str = "192.0.2.10";
/// Synthetic host mesh IP used by address-separation live-status tests.
pub const TEST_HOST_MESH_IP: &str = "100.64.0.10";
/// Synthetic public URL used by address-separation live-status tests.
pub const TEST_PUBLIC_SERVICE_URL: &str = "https://dual.example.test/";
/// Synthetic LAN HTTP URL used by address-separation live-status tests.
pub const TEST_LOCAL_LAN_URL: &str = "http://192.0.2.10:8080/";
/// Synthetic mesh HTTP URL used by address-separation live-status tests.
pub const TEST_LOCAL_MESH_URL: &str = "http://100.64.0.10:9090/ui/";
/// Synthetic mesh host:port address used by address-separation live-status tests.
pub const TEST_LOCAL_MESH_SOCKET: &str = "100.64.0.10:18080";
/// Synthetic LAN host:port address used by address-separation live-status tests.
pub const TEST_LOCAL_LAN_SOCKET: &str = "192.0.2.10:25565";
/// Synthetic SMB LAN URL used by address-separation live-status tests.
pub const TEST_LOCAL_SMB_URL: &str = "smb://192.0.2.10";
/// Synthetic HTTP URL explicitly marked as mesh via legacy metadata.
pub const TEST_LOCAL_EXPLICIT_MESH_URL: &str = "http://198.51.100.20:8443/";
/// Container public ID for the mesh HTTP test node.
pub const TEST_LOCAL_MESH_HTTP_ID: &str = "host-a/app/mesh-http";
/// Container internal ID for the mesh HTTP test node.
pub const TEST_LOCAL_MESH_HTTP_INTERNAL_ID: &str = "n-mesh-http";
/// Container public ID for the mesh socket test node.
pub const TEST_LOCAL_MESH_SOCKET_ID: &str = "host-a/app/mesh-socket";
/// Container internal ID for the mesh socket test node.
pub const TEST_LOCAL_MESH_SOCKET_INTERNAL_ID: &str = "n-mesh-socket";
/// Container public ID for the LAN socket test node.
pub const TEST_LOCAL_LAN_SOCKET_ID: &str = "host-a/app/lan-socket";
/// Container internal ID for the LAN socket test node.
pub const TEST_LOCAL_LAN_SOCKET_INTERNAL_ID: &str = "n-lan-socket";
/// Native service public ID for the SMB test node.
pub const TEST_LOCAL_SMB_ID: &str = "host-a/default/smb";
/// Native service internal ID for the SMB test node.
pub const TEST_LOCAL_SMB_INTERNAL_ID: &str = "n-smb";
/// Container public ID for the explicit mesh metadata test node.
pub const TEST_LOCAL_EXPLICIT_MESH_ID: &str = "host-a/app/explicit-mesh";
/// Container internal ID for the explicit mesh metadata test node.
pub const TEST_LOCAL_EXPLICIT_MESH_INTERNAL_ID: &str = "n-explicit-mesh";
/// Container public ID for the node with public, mesh and LAN URLs.
pub const TEST_DUAL_REACHABILITY_ID: &str = "host-a/app/dual";
/// Container internal ID for the node with public, mesh and LAN URLs.
pub const TEST_DUAL_REACHABILITY_INTERNAL_ID: &str = "n-dual";
/// Container public ID for an internal-only node with no addresses.
pub const TEST_INTERNAL_ONLY_ID: &str = "host-a/app/internal";
/// Container internal ID for an internal-only node with no addresses.
pub const TEST_INTERNAL_ONLY_INTERNAL_ID: &str = "n-internal";
/// JSON field carrying a host's public address.
pub const TEST_JSON_FIELD_PUBLIC: &str = "public";
/// JSON field carrying a host's LAN address.
pub const TEST_JSON_FIELD_LAN: &str = "lan";
/// JSON field carrying a host's mesh address.
pub const TEST_JSON_FIELD_MESH: &str = "mesh";
/// JSON field carrying a tile's mesh URL.
pub const TEST_JSON_FIELD_MESH_URL: &str = "mesh_url";
/// JSON field carrying a tile's LAN URL.
pub const TEST_JSON_FIELD_LAN_URL: &str = "lan_url";
