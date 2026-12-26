# Contributing to Otti Dashboard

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
