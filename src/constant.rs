//! Constants of the crate.

/// Path of Otti's graph endpoint.
pub const OTTI_GRAPH_PATH: &str = "/v1/graph";
/// Path of Otti's effective-open changes endpoint.
pub const OTTI_CHANGES_PATH: &str = "/v1/changes";
/// Environment variable naming the Otti server base URL.
pub const OTTI_URL_ENV: &str = "DASHBOARD_OTTI_URL";
/// Environment variable carrying the read-scoped Otti bearer token.
pub const OTTI_READ_TOKEN_ENV: &str = "DASHBOARD_OTTI_READ_TOKEN";

/// Environment variable naming the HTTP listen address.
pub const LISTEN_ENV: &str = "DASHBOARD_LISTEN";
/// Default HTTP listen address when the environment variable is absent.
pub const DEFAULT_LISTEN_ADDRESS: &str = "0.0.0.0:8099";
/// Default HTTP listen port used by the healthcheck fallback.
pub const DEFAULT_LISTEN_PORT: &str = "8099";
/// Loopback host the healthcheck connects to.
pub const LOOPBACK_HOST: &str = "127.0.0.1";
/// Separator between a host and port in a socket address.
pub const HOST_PORT_SEPARATOR: &str = ":";

/// Environment variable naming the Prometheus base URL.
pub const PROMETHEUS_URL_ENV: &str = "DASHBOARD_PROMETHEUS_URL";
/// Environment variable naming the Grafana base URL.
pub const GRAFANA_URL_ENV: &str = "DASHBOARD_GRAFANA_URL";
/// Environment variable naming the Grafana container dashboard UID.
pub const GRAFANA_DASHBOARD_ENV: &str = "DASHBOARD_GRAFANA_DASHBOARD";
/// Default Grafana container dashboard UID.
pub const DEFAULT_GRAFANA_DASHBOARD: &str = "homelab-container";
/// Path prefix of one Grafana dashboard.
pub const GRAFANA_DASHBOARD_PATH_PREFIX: &str = "/d/";
/// Grafana URL query parameter selecting the host variable.
pub const GRAFANA_HOST_QUERY_PARAM: &str = "var-host";
/// Grafana URL query parameter selecting the container variable.
pub const GRAFANA_CONTAINER_QUERY_PARAM: &str = "var-container";

/// Environment variable overriding the refresh interval in seconds.
pub const REFRESH_SECONDS_ENV: &str = "DASHBOARD_REFRESH_SECONDS";
/// Default refresh interval in seconds.
pub const DEFAULT_REFRESH_SECONDS: u64 = 15;
/// Lower clamp bound for the configured refresh interval.
pub const MIN_REFRESH_SECONDS: u64 = 1;
/// Upper clamp bound for the configured refresh interval.
pub const MAX_REFRESH_SECONDS: u64 = 3600;
/// Multiplier of the refresh interval before discovery is considered stale.
pub const STALENESS_REFRESH_MULTIPLIER: u64 = 3;
/// Grace period added to the refresh staleness window, in seconds.
pub const STALENESS_GRACE_SECONDS: i64 = 30;

/// HTTP `Authorization` header value prefix for Otti read requests.
pub const BEARER_PREFIX: &str = "Bearer ";
/// HTTP `ETag` header name.
pub const ETAG_HEADER: &str = "ETag";
/// Timeout for one Otti or Prometheus HTTP request, in seconds.
pub const HTTP_TIMEOUT_SECONDS: u64 = 8;
/// User agent sent by the dashboard's HTTP clients.
pub const HTTP_USER_AGENT: &str = "otti-dashboard/0.1";
/// Media type accepted for Otti JSON responses.
pub const HTTP_ACCEPT_JSON: &str = "application/json";
/// Placeholder that replaces secrets in debug output and errors.
pub const REDACTION_PLACEHOLDER: &str = "<redacted>";
/// Prefixes marking a weak ETag that the client rejects.
pub const WEAK_ETAG_PREFIXES: [&str; 2] = ["W/", "w/"];
/// Quote character wrapping a strong ETag.
pub const ETAG_QUOTE: char = '"';
/// Lowest visible `etagc` byte allowed inside a strong ETag (`!`).
pub const ETAG_VISIBLE_CHARACTER: u8 = 0x21;
/// Lowest ordinary visible `etagc` byte allowed inside a strong ETag.
pub const ETAG_VISIBLE_TEXT_MIN: u8 = 0x23;
/// Highest ordinary visible `etagc` byte allowed inside a strong ETag.
pub const ETAG_VISIBLE_TEXT_MAX: u8 = 0x7E;
/// Lowest obs-text `etagc` byte allowed inside a strong ETag.
pub const ETAG_OBS_TEXT_MIN: u8 = 0x80;
/// Maximum characters of a raw upstream error body included in an error.
pub const ERROR_SNIPPET_MAX_CHARS: usize = 300;
/// Suffix appended when a required environment variable is missing.
pub const ERROR_ENVIRONMENT_NOT_SET_SUFFIX: &str = " is not set";
/// Context message when building the Otti HTTP client fails.
pub const ERROR_BUILD_OTTI_HTTP_CLIENT: &str = "build Otti HTTP client";
/// Suffix appended when the Otti URL does not use http or https.
pub const ERROR_OTTI_URL_SCHEME_SUFFIX: &str = " must be an http(s) URL";
/// Prefix of an HTTP request context error naming the method.
pub const ERROR_HTTP_GET_PREFIX: &str = "GET ";
/// Separator between a request path and the upstream base URL in a context error.
pub const ERROR_FROM_SEPARATOR: &str = " from ";
/// Prefix of an Otti JSON body read error.
pub const ERROR_READ_OTTI_JSON_PREFIX: &str = "read Otti JSON from ";
/// Prefix of an Otti JSON body decode error.
pub const ERROR_DECODE_OTTI_JSON_PREFIX: &str = "decode Otti JSON from ";
/// Prefix of an Otti response error naming the endpoint path.
pub const ERROR_OTTI_RESPONSE_PREFIX: &str = "Otti ";
/// Suffix of an Otti response missing its ETag header.
pub const ERROR_RESPONSE_NO_ETAG_SUFFIX: &str = " response has no ETag";
/// Suffix of an Otti response whose ETag is not strong.
pub const ERROR_RESPONSE_NOT_STRONG_ETAG_SUFFIX: &str = " response did not return a strong ETag";
/// Suffix of an Otti response carrying more than one ETag header field.
pub const ERROR_RESPONSE_MULTIPLE_ETAG_SUFFIX: &str = " response has multiple ETag headers";
/// Prefix of an Otti request failure message.
pub const ERROR_OTTI_GET_FAILED_PREFIX: &str = "Otti GET ";
/// Text introducing the HTTP status in an Otti request failure message.
pub const ERROR_OTTI_FAILED_STATUS_PREFIX: &str = " failed (";
/// Closing parenthesis after an HTTP status in an Otti failure message.
pub const ERROR_OTTI_FAILED_STATUS_END: &str = ")";
/// Separator between an HTTP status and the error detail in an Otti failure message.
pub const ERROR_OTTI_FAILED_STATUS_SUFFIX: &str = "): ";
/// Separator between a problem title and code.
pub const ERROR_PROBLEM_TITLE_CODE_SEPARATOR: &str = " [";
/// Separator between a problem code and detail.
pub const ERROR_PROBLEM_CODE_DETAIL_SEPARATOR: &str = "]: ";
/// Suffix of an error when Otti answers 304 without a conditional request.
pub const ERROR_UNSOLICITED_NOT_MODIFIED_SUFFIX: &str =
    " returned 304 Not Modified without If-None-Match";
/// Suffix of an error when a 304 ETag differs from the requested ETag.
pub const ERROR_NOT_MODIFIED_ETAG_MISMATCH_SUFFIX: &str =
    " 304 Not Modified ETag does not match If-None-Match";
/// HTTP scheme prefix.
pub const URL_HTTP_PREFIX: &str = "http://";
/// HTTPS scheme prefix.
pub const URL_HTTPS_PREFIX: &str = "https://";
/// Separator between a URL scheme and its authority.
pub const URL_SCHEME_SEPARATOR: &str = "://";
/// Opening bracket around an IPv6 literal in a URL or socket address.
pub const IPV6_OPEN_BRACKET: char = '[';
/// Closing bracket around an IPv6 literal in a URL or socket address.
pub const IPV6_CLOSE_BRACKET: char = ']';
/// URI path separator.
pub const PATH_SEPARATOR: &str = "/";
/// Default route path when route metadata omits one.
pub const DEFAULT_ROUTE_PATH: &str = "/";

/// Environment variable enabling the tracing filter.
pub const LOG_FILTER_ENV: &str = "RUST_LOG";
/// Default tracing filter when the environment variable is absent.
pub const DEFAULT_LOG_FILTER: &str = "info";
/// Human-facing program name used in command errors.
pub const PROGRAM_NAME: &str = "otti-dashboard";
/// CLI command serving the dashboard.
pub const COMMAND_SERVE: &str = "serve";
/// CLI command checking the local health endpoints.
pub const COMMAND_HEALTHCHECK: &str = "healthcheck";
/// CLI arguments requesting help.
pub const HELP_ARGUMENTS: [&str; 3] = ["-h", "--help", "help"];
/// Usage text printed for help or unknown commands.
pub const USAGE_TEXT: &str = "\
otti-dashboard: read-only Otti Dashboard backed by Otti and Prometheus.

USAGE
  otti-dashboard serve
      Run the read-only web server. Env: DASHBOARD_LISTEN (0.0.0.0:8099),
      DASHBOARD_OTTI_URL, DASHBOARD_OTTI_READ_TOKEN (required in the
      deployment), DASHBOARD_PROMETHEUS_URL (required),
      DASHBOARD_GRAFANA_URL (required), DASHBOARD_REFRESH_SECONDS (15),
      DASHBOARD_GRAFANA_DASHBOARD (homelab-container).
  otti-dashboard healthcheck [path]
      GET http://127.0.0.1:<port><path> (default /healthz; container healthcheck).
";
/// Non-zero exit code reported for CLI errors.
pub const EXIT_CODE_ERROR: u8 = 2;
/// Non-zero exit code reported when a healthcheck fails.
pub const EXIT_CODE_UNHEALTHY: u8 = 1;

/// Liveness endpoint path.
pub const HEALTHZ_PATH: &str = "/healthz";
/// Readiness endpoint path.
pub const READYZ_PATH: &str = "/readyz";
/// Timeout for the healthcheck TCP connection and read, in seconds.
pub const HEALTHCHECK_TIMEOUT_SECONDS: u64 = 3;
/// HTTP version used by the healthcheck request line.
pub const HEALTHCHECK_HTTP_VERSION: &str = "HTTP/1.0";
/// Host header prefix used by the healthcheck request.
pub const HEALTHCHECK_HOST_HEADER_PREFIX: &str = "Host: ";
/// Host header value used by the healthcheck request.
pub const HEALTHCHECK_HOST_HEADER_VALUE: &str = "localhost";
/// Line separator used by raw HTTP/1.0 healthcheck requests.
pub const HTTP_LINE_SEPARATOR: &str = "\r\n";
/// HTTP method used by the healthcheck request.
pub const HEALTHCHECK_HTTP_METHOD: &str = "GET";
/// Response status lines that indicate a successful healthcheck.
pub const HEALTHCHECK_OK_PREFIXES: [&str; 2] = ["HTTP/1.1 200", "HTTP/1.0 200"];

/// Route path of the index page.
pub const ROUTE_PATH_INDEX: &str = "/";
/// Wildcard route pattern serving any registered static asset path.
pub const ROUTE_PATH_STATIC_ASSET_WILDCARD: &str = "/{*path}";
/// Route path of the status API.
pub const ROUTE_PATH_API_STATUS: &str = "/api/status";
/// Route path of the graph API.
pub const ROUTE_PATH_API_GRAPH: &str = "/api/graph";
/// Route path of the changes API.
pub const ROUTE_PATH_API_CHANGES: &str = "/api/changes";
/// Route pattern of the blast-radius API.
pub const ROUTE_PATH_API_BLAST: &str = "/api/blast/{*id}";
/// Body returned by the health endpoints on success.
pub const RESPONSE_BODY_OK: &str = "ok";
/// Media type served for the index page.
pub const CONTENT_TYPE_HTML: &str = "text/html; charset=utf-8";
/// Media type served for JavaScript assets.
pub const CONTENT_TYPE_JAVASCRIPT: &str = "text/javascript; charset=utf-8";
/// Media type served for CSS assets.
pub const CONTENT_TYPE_CSS: &str = "text/css; charset=utf-8";
/// Cache-Control value forcing revalidation of static assets.
pub const CACHE_CONTROL_NO_CACHE: &str = "no-cache";
/// Cache-Control value disabling caching of API responses.
pub const CACHE_CONTROL_NO_STORE: &str = "no-store";
/// Allow header value for routes that only serve GET and HEAD requests.
pub const ALLOW_HEADER_GET_HEAD: &str = "GET,HEAD";
/// Security headers added to every HTTP response.
pub const SECURITY_HEADERS: [(&str, &str); 4] = [
    ("x-content-type-options", "nosniff"),
    ("referrer-policy", "no-referrer"),
    ("x-robots-tag", "noindex, nofollow"),
    (
        "content-security-policy",
        "default-src 'self'; img-src 'self' data:; style-src 'self' 'unsafe-inline'; script-src 'self'; base-uri 'none'; form-action 'self'",
    ),
];
/// Readiness error returned when no Otti graph has loaded yet.
pub const ERROR_GRAPH_NOT_LOADED: &str = "Otti graph not loaded yet";
/// Prefix of an API error naming an unknown node.
pub const ERROR_UNKNOWN_NODE_PREFIX: &str = "unknown node `";
/// Prefix of an API error naming an ambiguous node.
pub const ERROR_AMBIGUOUS_NODE_PREFIX: &str = "ambiguous node `";
/// Closing delimiter around a node ID in an API error.
pub const ERROR_NODE_ID_SUFFIX: &str = "`";
/// Readiness reason reported when no Otti graph has loaded yet.
pub const READY_REASON_GRAPH_NOT_LOADED: &str = "Otti graph not loaded";
/// Readiness reason reported when Otti changes have not loaded yet.
pub const READY_REASON_CHANGES_NOT_LOADED: &str = "Otti changes not loaded";
/// Prefix of a readiness reason quoting the current graph refresh error.
pub const READY_REASON_GRAPH_ERROR_PREFIX: &str = "graph: ";
/// Prefix of a readiness reason quoting the current changes refresh error.
pub const READY_REASON_CHANGES_ERROR_PREFIX: &str = "changes: ";
/// Separator between readiness reasons in the response body.
pub const READY_REASON_SEPARATOR: &str = "; ";
/// Name of the supervised Otti refresh task.
pub const TASK_NAME_OTTI_REFRESH: &str = "otti refresh";
/// Name of the supervised observability refresh task.
pub const TASK_NAME_OBSERVABILITY: &str = "observability";
/// Delay before restarting a stopped background task, in seconds.
pub const SUPERVISOR_RESTART_DELAY_SECONDS: u64 = 5;
/// Delay before retrying observability discovery while no graph is loaded.
pub const OBSERVABILITY_GRAPH_PENDING_DELAY_SECONDS: u64 = 1;

/// Prometheus query endpoint path.
pub const PROMETHEUS_QUERY_PATH: &str = "/api/v1/query";
/// Query string parameter carrying the PromQL expression.
pub const PROMETHEUS_QUERY_PARAM: &str = "query";
/// JSON field holding the Prometheus response status.
pub const PROMETHEUS_RESPONSE_STATUS: &str = "status";
/// Prometheus response status value on success.
pub const PROMETHEUS_RESPONSE_SUCCESS: &str = "success";
/// JSON field holding the Prometheus error message.
pub const PROMETHEUS_RESPONSE_ERROR: &str = "error";
/// JSON field holding the Prometheus response payload.
pub const PROMETHEUS_RESPONSE_DATA: &str = "data";
/// JSON field holding the vector result list.
pub const PROMETHEUS_RESPONSE_RESULT: &str = "result";
/// JSON field holding a sample's labels.
pub const PROMETHEUS_RESPONSE_METRIC: &str = "metric";
/// JSON field holding a sample's timestamp and value pair.
pub const PROMETHEUS_RESPONSE_VALUE: &str = "value";
/// Index of the sample value in Prometheus's `[timestamp, value]` pair.
pub const PROMETHEUS_SAMPLE_VALUE_INDEX: usize = 1;
/// Fallback text when a Prometheus error omits its message.
pub const PROMETHEUS_UNKNOWN_ERROR: &str = "?";
/// PromQL query for running containers.
pub const PROMETHEUS_QUERY_CONTAINER_RUNNING: &str = "container:running";
/// PromQL query for containers missing from Prometheus.
pub const PROMETHEUS_QUERY_CONTAINER_MISSING: &str = "container:missing";
/// PromQL query for unhealthy containers.
pub const PROMETHEUS_QUERY_CONTAINER_UNHEALTHY: &str = "container:unhealthy";
/// PromQL query for hosts missing from Prometheus.
pub const PROMETHEUS_QUERY_HOST_MISSING: &str = "host:missing";
/// PromQL query for the last timestamp Prometheus saw a host.
pub const PROMETHEUS_QUERY_HOST_LAST_SEEN: &str = "host:last_seen:timestamp";
/// PromQL query for blackbox probe success.
pub const PROMETHEUS_QUERY_PROBE_SUCCESS: &str = r#"probe_success{job="blackbox"}"#;
/// PromQL query for blackbox probe duration.
pub const PROMETHEUS_QUERY_PROBE_LATENCY: &str = r#"probe_duration_seconds{job="blackbox"}"#;
/// Prometheus label naming a host.
pub const PROMETHEUS_LABEL_HOST: &str = "host";
/// Prometheus label naming a container.
pub const PROMETHEUS_LABEL_NAME: &str = "name";
/// Prometheus label naming a probe kind.
pub const PROMETHEUS_LABEL_KIND: &str = "kind";
/// Prometheus label naming a route hostname.
pub const PROMETHEUS_LABEL_ROUTE: &str = "route";
/// Prometheus label naming a service probe key.
pub const PROMETHEUS_LABEL_SERVICE: &str = "service";
/// Probe kind label value for external route probes.
pub const PROMETHEUS_LABEL_KIND_EXTERNAL: &str = "external";
/// Probe success value at or above which a probe counts as up.
pub const PROBE_SUCCESS_THRESHOLD: f64 = 1.0;
/// Number of milliseconds in one second.
pub const MILLISECONDS_PER_SECOND: f64 = 1000.0;

/// Docker container state reported as running.
pub const CONTAINER_STATE_RUNNING: &str = "running";
/// Docker container state reported as restarting.
pub const CONTAINER_STATE_RESTARTING: &str = "restarting";
/// Docker container state reported as exited.
pub const CONTAINER_STATE_EXITED: &str = "exited";
/// Docker container state reported as dead.
pub const CONTAINER_STATE_DEAD: &str = "dead";
/// Docker container state reported as created.
pub const CONTAINER_STATE_CREATED: &str = "created";
/// Docker container state reported as paused.
pub const CONTAINER_STATE_PAUSED: &str = "paused";
/// Docker health status reported as unhealthy.
pub const CONTAINER_HEALTH_UNHEALTHY: &str = "unhealthy";

/// Otti node kind for a physical machine.
pub const NODE_KIND_MACHINE: &str = "machine";
/// Otti node kind for a virtual machine.
pub const NODE_KIND_VM: &str = "vm";
/// Otti node kind for a host.
pub const NODE_KIND_HOST: &str = "host";
/// Otti node kind for a container.
pub const NODE_KIND_CONTAINER: &str = "container";
/// Otti node kind for a service.
pub const NODE_KIND_SERVICE: &str = "service";
/// Otti node kind for an agentless device.
pub const NODE_KIND_DEVICE: &str = "device";
/// Otti node kind for a route.
pub const NODE_KIND_ROUTE: &str = "route";
/// Translated edge kind from a dependent node to its host.
pub const EDGE_KIND_RUNS_ON: &str = "runs_on";
/// Translated edge kind for a dependency.
pub const EDGE_KIND_DEPENDS_ON: &str = "depends_on";
/// Translated edge kind for startup ordering.
pub const EDGE_KIND_STARTS_AFTER: &str = "starts_after";
/// Translated edge kind from a route to its target.
pub const EDGE_KIND_ROUTES_TO: &str = "routes_to";
/// Translated edge kind from a route to an intermediary.
pub const EDGE_KIND_VIA: &str = "via";
/// Liveness name for an alive node.
pub const NODE_STATE_ALIVE: &str = "alive";
/// Liveness name for a stopped node or container.
pub const NODE_STATE_STOPPED: &str = "stopped";
/// Liveness name for a lost node.
pub const NODE_STATE_LOST: &str = "lost";
/// Liveness name for an unknown node.
pub const NODE_STATE_UNKNOWN: &str = "unknown";
/// Liveness name for a node in conflict.
pub const NODE_STATE_CONFLICT: &str = "conflict";

/// Status severity for unchecked nodes.
pub const STATUS_SEVERITY_UNCHECKED: u8 = 0;
/// Status severity for up nodes.
pub const STATUS_SEVERITY_UP: u8 = 1;
/// Status severity for idle nodes.
pub const STATUS_SEVERITY_IDLE: u8 = 2;
/// Status severity for unknown nodes.
pub const STATUS_SEVERITY_UNKNOWN: u8 = 3;
/// Status severity for stale nodes.
pub const STATUS_SEVERITY_STALE: u8 = 4;
/// Status severity for unhealthy containers.
pub const STATUS_SEVERITY_UNHEALTHY: u8 = 5;
/// Status severity for stopped containers.
pub const STATUS_SEVERITY_STOPPED: u8 = 6;
/// Status severity for missing containers.
pub const STATUS_SEVERITY_MISSING: u8 = 7;
/// Status severity for down nodes.
pub const STATUS_SEVERITY_DOWN: u8 = 8;

/// Sort value used for nodes without a tier.
pub const DEFAULT_TIER_SORT_VALUE: u8 = 9;
/// Tier counted as top priority.
pub const TOP_TIER: u8 = 1;

/// Access mode string for MFA-protected routes.
pub const ACCESS_MFA: &str = "mfa";
/// Access mode string for native-auth routes.
pub const ACCESS_NATIVE: &str = "native";
/// Access mode string for public routes without an explicit auth badge.
pub const ACCESS_PUBLIC: &str = "public";
/// Access mode string for overlay-mesh services.
pub const ACCESS_MESH: &str = "mesh";
/// Access mode string for local-network services.
pub const ACCESS_LAN: &str = "lan";
/// Access mode string for internal-only services without an external, mesh or LAN address.
pub const ACCESS_PRIVATE: &str = "private";
/// Route metadata values meaning MFA protection.
pub const ACCESS_MFA_VALUES: [&str; 3] = [ACCESS_MFA, "browser-mfa", "browser_mfa"];
/// Legacy local kind value classifying a `local_url` as a mesh address.
pub const LOCAL_KIND_MESH: &str = "mesh";
/// Probe key prefix for route probes.
pub const ROUTE_PROBE_PREFIX: &str = "route:";
/// Text form of a true boolean metadata value.
pub const BOOLEAN_TRUE_TEXT: &str = "true";
/// Numeric text form of a true boolean metadata value.
pub const BOOLEAN_ONE_TEXT: &str = "1";

/// Metadata key naming a node.
pub const METADATA_KEY_NAME: &str = "name";
/// Metadata keys supplying a graph display label.
pub const METADATA_KEYS_DISPLAY_LABEL: [&str; 4] =
    [METADATA_KEY_NAME, "label", "display_name", "dashboard.name"];
/// Metadata keys supplying a node tier.
pub const METADATA_KEYS_TIER: [&str; 2] = ["tier", "dashboard.tier"];
/// Metadata keys supplying route access from a route node.
pub const METADATA_KEYS_ACCESS: [&str; 3] = ["access", "access_scope", "dashboard.access"];
/// Metadata keys supplying route access mode.
pub const METADATA_KEYS_ROUTE_ACCESS_MODE: [&str; 3] =
    ["access", "dashboard.access", "access_mode"];
/// Metadata keys supplying route access scope.
pub const METADATA_KEYS_ACCESS_SCOPE: [&str; 1] = ["access_scope"];
/// Metadata keys supplying the Prometheus host label.
pub const METADATA_KEYS_HOST_LABEL: [&str; 4] =
    ["grafana", "grafana_host", "prometheus_host", "host_label"];
/// Metadata keys supplying a host display name.
pub const METADATA_KEYS_HOST_NAME: [&str; 3] = [METADATA_KEY_NAME, "hostname", "label"];
/// Metadata keys supplying a service display name.
pub const METADATA_KEYS_DISPLAY_NAME: [&str; 2] = [METADATA_KEY_NAME, "display_name"];
/// Metadata keys supplying a host public address.
pub const METADATA_KEYS_PUBLIC: [&str; 2] = ["public", "public_ip"];
/// Metadata keys supplying a host LAN address.
pub const METADATA_KEYS_LAN: [&str; 2] = ["lan", "lan_ip"];
/// Metadata keys supplying a host mesh address.
pub const METADATA_KEYS_MESH: [&str; 2] = ["mesh", "mesh_ip"];
/// Metadata keys supplying a mesh boolean for legacy `local_url` classification.
pub const METADATA_KEYS_MESH_BOOL: [&str; 3] = ["mesh", "is_mesh", "dashboard.mesh"];
/// Metadata key supplying an explicit local kind for legacy `local_url` classification.
pub const METADATA_KEYS_LOCAL_KIND: [&str; 1] = ["local_kind"];
/// Metadata keys marking a container as started on demand.
pub const METADATA_KEYS_ON_DEMAND: [&str; 3] = ["on_demand", "ondemand", "dashboard.on_demand"];
/// Metadata keys supplying a service's LAN URL or address.
pub const METADATA_KEYS_LAN_URL: [&str; 2] = ["lan_url", "dashboard.lan_url"];
/// Metadata keys supplying a service's mesh URL or address.
pub const METADATA_KEYS_MESH_URL: [&str; 2] = ["mesh_url", "dashboard.mesh_url"];
/// Legacy metadata keys supplying an unclassified local URL, split into LAN or mesh.
pub const METADATA_KEYS_LOCAL_URL: [&str; 3] = ["local_url", "dashboard.local", "url"];
/// Metadata keys supplying a route path.
pub const METADATA_KEYS_ROUTE_PATH: [&str; 2] = ["path", "dashboard.path"];
/// Metadata keys supplying an explicit route URL.
pub const METADATA_KEYS_ROUTE_URL: [&str; 2] = ["url", "dashboard.external"];
/// Metadata keys supplying an explicit service public URL.
pub const METADATA_KEYS_EXTERNAL_URL: [&str; 3] =
    ["public_url", "external_url", "dashboard.external"];
/// Metadata keys supplying a node note.
pub const METADATA_KEYS_NOTE: [&str; 3] = ["note", "notes", "dashboard.note"];
/// Non-reserved metadata keys overriding a container's Docker name.
pub const METADATA_KEYS_CONTAINER_NAME: [&str; 2] = ["container_name", "docker_name"];
/// Metadata keys supplying a service probe key.
pub const METADATA_KEYS_PROBE: [&str; 6] = [
    "probe",
    "probe_key",
    "probe_service",
    "service",
    "service_id",
    "dashboard.id",
];
/// Metadata key holding extra display links.
pub const METADATA_KEY_LINKS: &str = "links";
/// Metadata key holding a link's label.
pub const METADATA_KEY_LINK_LABEL: &str = "label";
/// Metadata key holding a link's URL.
pub const METADATA_KEY_LINK_URL: &str = "url";
/// Fallback label for a metadata link without one.
pub const DEFAULT_LINK_LABEL: &str = "link";

/// Prefix of a warning or log line when an observability refresh fails.
pub const WARNING_OBSERVABILITY_REFRESH_FAILED_PREFIX: &str = "observability refresh failed: ";
/// Prefix of a warning when an Otti graph refresh fails.
pub const WARNING_OTTI_GRAPH_REFRESH_FAILED_PREFIX: &str = "Otti graph refresh failed: ";
/// Prefix of a warning when an Otti changes refresh fails.
pub const WARNING_OTTI_CHANGES_REFRESH_FAILED_PREFIX: &str = "Otti changes refresh failed: ";
/// Log line printed after an Otti graph loads.
pub const LOG_OTTI_GRAPH_LOADED: &str = "Otti graph loaded";
/// Log line printed after Otti changes load.
pub const LOG_OTTI_CHANGES_LOADED: &str = "Otti changes loaded";
/// Prefix of the log line naming the HTTP listen address.
pub const LOG_LISTENING_PREFIX: &str = "listening on ";
/// Text between the supervisor task name and its stop result.
pub const LOG_TASK_STOPPED_SUFFIX: &str = " task stopped (";
/// Text announcing the restart delay after a supervisor task stops.
pub const LOG_TASK_RESTART_PREFIX: &str = "); restarting in ";
/// Unit suffix after the supervisor task restart delay.
pub const LOG_TASK_RESTART_SUFFIX: &str = " s";
/// Prefix of a warning naming a Prometheus container without an Otti node.
pub const WARNING_UNMATCHED_CONTAINER_PREFIX: &str = "Prometheus container `";
/// Separator between container name and host label in an unmatched-container warning.
pub const WARNING_UNMATCHED_CONTAINER_HOST_SEPARATOR: &str = "` on `";
/// Suffix of an unmatched-container warning.
pub const WARNING_UNMATCHED_CONTAINER_SUFFIX: &str = "` does not match an Otti container node";
/// Host error when Otti reports alive while Prometheus is missing the host.
pub const HOST_ERROR_ALIVE_MISSING_PROMETHEUS: &str =
    "Otti reports alive, but host is missing from Prometheus";
/// Prefix of a host error quoting Otti liveness state.
pub const HOST_ERROR_LIVENESS_PREFIX: &str = "Otti liveness: ";
/// Prefix of a host error quoting Otti unknown state.
pub const HOST_ERROR_STATE_PREFIX: &str = "Otti state: ";

/// Compose project name used when a container belongs to the default project.
pub const COMPOSE_PROJECT_DEFAULT: &str = "default";
/// Separators accepted in Compose container names.
pub const COMPOSE_SEPARATORS: [char; 2] = ['-', '_'];
/// Suffixes matching Compose wrapper container names for a service.
pub const CONTAINER_WRAPPER_SUFFIXES: [&str; 2] = ["-service", "-container"];

/// One static asset served by the dashboard HTTP server.
pub struct StaticAsset {
    /// Request path the asset is served under.
    pub path: &'static str,
    /// Media type sent in the `Content-Type` header.
    pub content_type: &'static str,
    /// Asset contents compiled into the binary.
    pub body: &'static str,
}

/// Static assets served by the dashboard HTTP server.
pub const STATIC_ASSETS: &[StaticAsset] = &[
    StaticAsset {
        path: ROUTE_PATH_INDEX,
        content_type: CONTENT_TYPE_HTML,
        body: include_str!("../assets/index.html"),
    },
    StaticAsset {
        path: "/js/status.js",
        content_type: CONTENT_TYPE_JAVASCRIPT,
        body: include_str!("../assets/js/status.js"),
    },
    StaticAsset {
        path: "/vendor/cytoscape.min.js",
        content_type: CONTENT_TYPE_JAVASCRIPT,
        body: include_str!("../assets/vendor/cytoscape.min.js"),
    },
    StaticAsset {
        path: "/css/tokens.css",
        content_type: CONTENT_TYPE_CSS,
        body: include_str!("../assets/css/tokens.css"),
    },
    StaticAsset {
        path: "/css/base.css",
        content_type: CONTENT_TYPE_CSS,
        body: include_str!("../assets/css/base.css"),
    },
    StaticAsset {
        path: "/css/status.css",
        content_type: CONTENT_TYPE_CSS,
        body: include_str!("../assets/css/status.css"),
    },
    StaticAsset {
        path: "/css/graph.css",
        content_type: CONTENT_TYPE_CSS,
        body: include_str!("../assets/css/graph.css"),
    },
    StaticAsset {
        path: "/js/main.js",
        content_type: CONTENT_TYPE_JAVASCRIPT,
        body: include_str!("../assets/js/main.js"),
    },
    StaticAsset {
        path: "/js/core/constants.js",
        content_type: CONTENT_TYPE_JAVASCRIPT,
        body: include_str!("../assets/js/core/constants.js"),
    },
    StaticAsset {
        path: "/js/core/dom.js",
        content_type: CONTENT_TYPE_JAVASCRIPT,
        body: include_str!("../assets/js/core/dom.js"),
    },
    StaticAsset {
        path: "/js/core/format.js",
        content_type: CONTENT_TYPE_JAVASCRIPT,
        body: include_str!("../assets/js/core/format.js"),
    },
    StaticAsset {
        path: "/js/core/api.js",
        content_type: CONTENT_TYPE_JAVASCRIPT,
        body: include_str!("../assets/js/core/api.js"),
    },
    StaticAsset {
        path: "/js/core/live-status.js",
        content_type: CONTENT_TYPE_JAVASCRIPT,
        body: include_str!("../assets/js/core/live-status.js"),
    },
    StaticAsset {
        path: "/js/core/graph-index.js",
        content_type: CONTENT_TYPE_JAVASCRIPT,
        body: include_str!("../assets/js/core/graph-index.js"),
    },
    StaticAsset {
        path: "/js/core/router.js",
        content_type: CONTENT_TYPE_JAVASCRIPT,
        body: include_str!("../assets/js/core/router.js"),
    },
    StaticAsset {
        path: "/js/graph/model.js",
        content_type: CONTENT_TYPE_JAVASCRIPT,
        body: include_str!("../assets/js/graph/model.js"),
    },
    StaticAsset {
        path: "/js/graph/layouts.js",
        content_type: CONTENT_TYPE_JAVASCRIPT,
        body: include_str!("../assets/js/graph/layouts.js"),
    },
    StaticAsset {
        path: "/js/graph/style.js",
        content_type: CONTENT_TYPE_JAVASCRIPT,
        body: include_str!("../assets/js/graph/style.js"),
    },
    StaticAsset {
        path: "/js/graph/details.js",
        content_type: CONTENT_TYPE_JAVASCRIPT,
        body: include_str!("../assets/js/graph/details.js"),
    },
    StaticAsset {
        path: "/js/graph/controller.js",
        content_type: CONTENT_TYPE_JAVASCRIPT,
        body: include_str!("../assets/js/graph/controller.js"),
    },
];
