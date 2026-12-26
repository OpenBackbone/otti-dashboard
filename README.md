# Otti Dashboard

**Otti Dashboard** is the read-only web UI for
[OpenBackbone/otti](https://github.com/OpenBackbone/otti) and **Prometheus**:
the live Otti graph (nodes, edges, liveness, metadata), open coordination
**changes**, transitive **blast radius**, and live container/probe **status**.

- Container image: `ghcr.io/openbackbone/otti-dashboard` (`linux/amd64`, `linux/arm64`)
- Homelab stack: [`OpenBackbone/otti-platform`](https://github.com/OpenBackbone/otti-platform) (add as a workload overlay or run standalone with Docker Compose below)

The dashboard is a client only. It has no Docker socket, no control network
and no write path. Graph and changes come from `otti-server` over HTTP with a
read-scoped bearer token; live container and probe state come from Prometheus
and its blackbox exporter.

```text
             Otti server                         Prometheus + blackbox
     GET /v1/graph, /v1/changes (ETag)                 GET /api/v1/query
                  │ conditional GET                        │ every 15 s
                  ▼                                        ▼
        ┌───────────────────── Otti Dashboard ──────────────────────┐
        │ translated graph + blast radius + changes   live status   │
        │      /api/graph  /api/changes  /api/blast  /api/status    │
        └───────────────────────────────────────────────────────────┘
     Status │ Layers │ Services │ Containers │ Ingress │ Network
```

## Frontend

The browser UI is plain static assets served from the binary; there is no
build step. `assets/index.html` is the shell, styled by four CSS modules:

| CSS module | Holds |
| --- | --- |
| `assets/css/tokens.css` | Design tokens: light palette in `:root` and a dark palette under `prefers-color-scheme: dark`, plus radii, shadows, fonts and layout sizes (also read by the graph stylesheet) |
| `assets/css/base.css` | Shell, header, shared `.pill-group` controls and legend |
| `assets/css/status.css` | Status view tiles nested under their Otti host chain |
| `assets/css/graph.css` | Graph canvas, zoom controls, details panel and open changes |

JavaScript modules:

| Module | Holds |
| --- | --- |
| `assets/js/main.js` | Entry point: boots the status view and graph controller, `/` search shortcut, Escape clear, copy buttons and hash routing |
| `assets/js/status.js` | Default live Status view: tiles, filters, search and needs-attention section |
| `assets/js/core/constants.js` | Views, node/edge kinds, labels, view descriptions, API paths, event names and card sizes |
| `assets/js/core/dom.js` | DOM lookup, creation, escaping and clipboard helpers |
| `assets/js/core/api.js` | JSON fetch helper |
| `assets/js/core/format.js` | Shortening, relative time, node/edge key access and metadata helpers |
| `assets/js/core/graph-index.js` | Node lookup, host chain and hosted containers/workloads |
| `assets/js/core/live-status.js` | Live status classes/tones and `homelab:status` event publishing |
| `assets/js/core/router.js` | Hash view routing and view-change events |
| `assets/js/graph/model.js` | Visible nodes per view (with the agents toggle), raw view edges, Cytoscape elements/lanes with roles, sizes, labels, search text and change annotations |
| `assets/js/graph/layouts.js` | Deterministic layouts: Layers/Containers packed host blocks, Services dependency columns, Ingress lanes (Public routes / Shared edge / Targets), Network lanes (L1 machines / L2 VMs / Network & devices) |
| `assets/js/graph/style.js` | Token-driven Cytoscape stylesheet from computed CSS custom properties for roles, kinds, live states, underlays and edge kinds |
| `assets/js/graph/details.js` | Escaped HTML for node details, blast panel and open changes |
| `assets/js/graph/controller.js` | Refresh state, render, camera fit/zoom/width/resize, selection, blast toggle, search match/dim and count, live status updates, system theme stylesheet refresh |

The default view is the live **Status** view. The graph views are **Layers**,
**Services**, **Containers**, **Ingress** and **Network**, with the `agents`
toggle shown in Layers and Containers. The UI follows the system light/dark
preference via `prefers-color-scheme`; changing it while the page is open
re-reads the tokens and restyles the graph without resetting the view,
selection, zoom or pan. The canvas supports scroll/pinch zoom,
drag pan, **Fit** / **Width** buttons and +/− zoom controls with a zoom
percentage label. Clicking a card selects it and opens its details; detail and
change links focus the linked node(s), and change cards are keyboard-activatable
(Enter/Space). `/` focuses search (matches are highlighted, others dimmed),
Escape clears it. All static assets are embedded via `STATIC_ASSETS` in
`src/constant.rs`; list any new JS/CSS file there.

## Configuration

`serve` environment:

| Variable | Default | Purpose |
| --- | --- | --- |
| `DASHBOARD_LISTEN` | `0.0.0.0:8099` | HTTP listen address |
| `DASHBOARD_OTTI_URL` | required | Otti base URL, no trailing slash needed |
| `DASHBOARD_OTTI_READ_TOKEN` | required | Read-scoped Otti bearer token |
| `DASHBOARD_PROMETHEUS_URL` | required | Prometheus base URL |
| `DASHBOARD_REFRESH_SECONDS` | `15` | Otti and observability refresh interval |
| `DASHBOARD_GRAFANA_URL` | required | Grafana base for container dashboard links |
| `DASHBOARD_GRAFANA_DASHBOARD` | `homelab-container` | Grafana dashboard UID (matches the `observability` blueprint default) |

Pass `DASHBOARD_OTTI_READ_TOKEN` from a host-only `.env` file (mode `0600`)
rather than committing secrets. Mint a read-scoped token from `otti-server`
using `POST /v1/tokens` with `{"scope":"read"}` and your server's admin token
(see [Otti API guide](https://github.com/OpenBackbone/otti/blob/main/docs/api.md)).
Tokens are never logged or included in errors.

Example `compose.yaml` (pin a release or `sha-<commit>` image tag):

```yaml
services:
  otti-dashboard:
    image: ghcr.io/openbackbone/otti-dashboard:<tag>
    restart: unless-stopped
    ports:
      - "127.0.0.1:8099:8099"
    env_file:
      - .env
    environment:
      DASHBOARD_LISTEN: "0.0.0.0:8099"
      DASHBOARD_OTTI_URL: "http://<otti-server-host>:8787"
      DASHBOARD_PROMETHEUS_URL: "http://<prometheus-host>:9090"
      DASHBOARD_GRAFANA_URL: "https://grafana.example.com"
      RUST_LOG: info
    healthcheck:
      test: ["CMD-SHELL", "/usr/local/bin/otti-dashboard healthcheck /healthz && /usr/local/bin/otti-dashboard healthcheck /readyz"]
      interval: 15s
      timeout: 5s
      retries: 4
      start_period: 30s
```

The Otti client (`src/otti/mod.rs`) uses a reqwest client with `no_proxy`, an
8-second timeout, `Authorization: Bearer <token>`, and conditional `GET`s with
strong `ETag` / `If-None-Match`. `304 Not Modified` keeps the last-good
graph/changes; errors keep the last-good data and set the error field. The
client redacts the configured bearer token from every error message, including
problem details or raw response bodies that reflect the `Authorization` header.

## Graph and blast radius

Otti nodes keep their `public_id` as the dashboard node ID. Otti's internal
node IDs are retained (`internal_id`) and all edge traversal, blast-radius
walks and change matching use internal IDs, so duplicate public IDs or aliases
never merge unrelated nodes. Lookups by public ID, alias or internal ID must
match exactly one node: unknown IDs return `404`, and ambiguous public IDs or
aliases return `409` with the sorted internal `candidates`, mirroring Otti.

Edges are translated to consumer → dependency direction:

| Otti edge | Dashboard edge | Notes |
| --- | --- | --- |
| `hosts` (`host -> child`) | `runs_on` (`child -> host`) | reversed |
| `depends_on` (`from -> to`) | `depends_on` | same |
| `startup` (`from -> to`) | `starts_after` | same |
| `route_destination` (`route -> target`) | `routes_to` | carries route label/access metadata |
| `route_via` (`route -> intermediary`) | `via` | same |

Blast radius of X is everything that reaches X over propagating edges
(`runs_on`, `depends_on`, `starts_after`, `routes_to`, `via`). `/api/blast/{id}`
returns `needs`, transitive `affected` with depth/edge/through, `summary`, and
the open changes touching any node in the blast radius.

Otti violations are mapped to public node IDs where possible and exposed in
`/api/graph` (`violations`). Open changes come from `/v1/changes` with internal
touch IDs resolved to public IDs (`nodes` and `touches[].node`); the change
revision comes from that endpoint's strong `ETag` and is independent of the
graph revision. `<id>` lookups in `/api/blast/{id}` and
`/api/changes?node=ID` reject ambiguous public IDs or aliases with `409` and
sorted internal `candidates`.

## Live status and optional metadata

Otti supplies nodes, edges, liveness (`alive`, `stopped`, `lost`, `unknown`,
`conflict`) and free-form metadata. Prometheus supplies Docker container state
and host presence; blackbox supplies HTTP/TCP probes.

Mapping uses public IDs and metadata, and degrades with warnings when optional
metadata is absent:

| Data | Resolution |
| --- | --- |
| Prometheus host label | host node metadata `grafana` / `grafana_host` / `prometheus_host` / `host_label`, or fallback to host public ID/name/aliases |
| Container sample | host + Prometheus container `name`; non-reserved metadata `container_name` / `docker_name`, matching public ID/service name, `<service>-service` / `<service>-container` wrapper names, common Compose `<project>-<service>-1` / `<project>_<service>_1` names, or `<project>` for a solo non-default project container |
| Blackbox route probe | key `route:<hostname>` matched to Otti `route` node with that public ID |
| Blackbox service/device probe | metadata `probe` / `probe_key` / `probe_service` / `service`, public ID, name, last public-ID segment, or `<project>` for a solo non-default project container; matched on service, container and device nodes |
| Host/VM public, mesh & LAN | metadata `public` / `public_ip`, `mesh` / `mesh_ip`, `lan` / `lan_ip` |
| Public route URL/access | route metadata `url`, `path`; `access` / `access_scope` (`mfa`, `native`) |
| Service addresses & options | metadata `tier`, `on_demand`, `public_url` / `external_url`, `mesh_url`, `lan_url` (legacy `local_url` is classified into `mesh_url` when its host matches any host's `mesh` address or `mesh`/`local_kind: mesh` metadata, otherwise `lan_url`), `note`, `links` |

Without optional metadata, the board still works from Otti node kind/state/public ID
and edges; metrics links, local buttons and some badges stay absent, and unmatched
Prometheus host/container/probe keys produce warnings in `/api/status`.

Statuses roll up per container/service tile:

| Status | Meaning | Issue? |
| --- | --- | --- |
| `up` | Probe answered, container running, or Otti alive | no |
| `down` | Probe failed, container restarting, or Otti conflict/stopped host | yes |
| `unhealthy` | Container running with failing Docker healthcheck | yes |
| `stopped` | Container stopped and not `on_demand` | yes |
| `missing` | Container expected by Otti/Prometheus host but no sample | yes |
| `idle` | Container stopped and `on_demand` | no |
| `stale` | Host missing from Prometheus; showing last known/liveness state | no (host is) |
| `unknown` / `unchecked` | First check pending, no evidence, or nothing to probe | no |

A matching local blackbox probe rolls up onto its container tile: a running or
unknown container with a failing probe shows `down` (or `up` when a probe proves
an unknown container reachable) and reports the probe latency. Stopped, idle,
missing and stale containers skip this rollup, so a stopped `on_demand`
container stays `idle`. Device node state uses the same rollup over Otti
liveness. If an external route probe fails while the local
service is up, the tile shows `edge down`. Prometheus failures keep the previous
discovery and add an `observability_error` plus warning; `/healthz` and
`/readyz` remain based on the Otti readiness rules below.

## HTTP API

| Method and path | What |
| --- | --- |
| `GET /api/status` | tiles, hosts, live per-node status, warnings, staleness, `observability_error` |
| `GET /api/graph` | translated `nodes`/`edges`, Otti `revision`, `loaded_at`, `violations`, last refresh `error` |
| `GET /api/changes?node=ID` | effective-open Otti changes with public `nodes`/`touches`, the independent changes `revision` from its `ETag`, `error`; ambiguous `node` is `409` with internal `candidates` |
| `GET /api/blast/{id}` | `needs`, transitive `affected` (with internal IDs), `summary`, open `changes` touching the radius, graph `revision`; ambiguous `id` is `409` with internal `candidates` |
| `GET /healthz` | `ok` whenever the process is serving, even during upstream failures |
| `GET /readyz` | `200 ok` only after initial graph + changes fetch and with no current graph/changes error; `503` before or on error |

There is no write endpoint.

## Failure behavior

- Before the first graph + changes fetch, `/readyz` returns `503` and `/healthz`
  returns `200 ok`.
- A failed Otti graph or changes refresh keeps the last-good data served, sets
  the error field on the corresponding API, and makes `/readyz` return `503`
  until the next successful refresh. Graph and changes refresh independently:
  a changes-only failure keeps the graph and its revision, and recovery keeps
  the last changes revision until a new one arrives. `/healthz` stays `200 ok`.
- A Prometheus refresh failure keeps the previous tiles and adds the error to
  `/api/status`; `/readyz` is unaffected because Otti remains healthy.
- Background refresh tasks are supervised and restart if they stop; the server
  never exits because an upstream failed. Tokens never appear in logs/errors.

## Healthcheck

```sh
otti-dashboard serve
otti-dashboard healthcheck            # GET /healthz
otti-dashboard healthcheck /readyz    # GET /readyz
```

The `compose.yaml` example above runs both checks in its Docker healthcheck.

## Build and test

```sh
cargo test --locked
cargo build --locked
cargo clippy --all-targets --locked
```

Integration tests live under `tests/it/`: `common/` holds the mock Otti and
Prometheus servers, fixture builders and test constants; `otti_client.rs`
covers conditional `ETag`/304 auth and token redaction (including reflected
tokens in problem details and raw bodies); `graph_and_blast.rs` covers edge
direction, blast radius and duplicate public-ID ambiguity by internal identity;
`server_api.rs` covers readiness, the HTTP APIs, independent changes revisions,
changes-only refresh failure/recovery and live fallbacks; `live_status.rs`
covers status mapping, refresh-relative staleness, local probe rollup on
containers and single-container project name/probe matching. Tests use local
mock servers only (no live Otti, no secrets).

## Security

No Docker access, management credentials, or write endpoints. The Otti read
token has read scope only; never commit `.env`.
Vendored: `assets/vendor/cytoscape.min.js` (Cytoscape 3.35.0, MIT).

## License

Licensed under the Apache License, Version 2.0. See [LICENSE](LICENSE).
