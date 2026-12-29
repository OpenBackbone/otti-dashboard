# Agent instructions for otti-dashboard

## Layout

- One crate. `src/main.rs` only parses arguments and starts the server; all
  logic lives in library modules under `src/`.
- Constants: `src/constant.rs` (public module). Test-only values:
  `tests/it/common/constant.rs`.
- Frontend assets live under `assets/` (vanilla HTML, CSS, and JS plus vendored
  Cytoscape in `assets/vendor/`).
- Tests: Rust integration tests live under `tests/it/main.rs` (one file per
  area); `src/` holds no `#[cfg(test)]` or `#[test]`. Headless UI smoke tests
  live in `tests/ui/smoke.mjs`.

## Test data

- `tests/it/data/`: synthetic Otti and Prometheus JSON fixtures.
- Fixtures are synthetic: no real hosts, domains, names, or secrets.
