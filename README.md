# Otti Dashboard

See your whole homelab at a glance, in your browser.

## Why

Your agents run your machines, but you still want to know what's going on
without asking them. Otti Dashboard shows what
[Otti](https://github.com/OpenBackbone/otti) knows, on one page:

- **is everything up?** Each app, container and device as a green or red tile,
  with problems listed first;
- **what runs where**, from physical machines down to containers and public
  routes;
- **what breaks if this goes down:** click anything to see its blast radius;
- **what your agents are doing right now:** their open changes, on the nodes
  they touch.

It only reads, so looking can never break anything.

```mermaid
flowchart LR
  Otti -->|graph, changes| Dashboard
  Prometheus -->|live status| Dashboard
  Dashboard --> You
```

## Get started

Ask your agent: *"Deploy Otti Dashboard next to my Otti server."* If your
agent doesn't know Otti yet, install the skill first with
`npx skills add OpenBackbone/otti`.

The dashboard ships as the container image
`ghcr.io/openbackbone/otti-dashboard`. It also needs Prometheus and Grafana,
which the [otti-platform](https://github.com/OpenBackbone/otti-platform)
observability stack provides.

## Learn more

- [Reference](docs/reference.md): configuration, an example `compose.yaml`,
  how status is worked out, and the HTTP API.
- [Contributing](CONTRIBUTING.md): build, test and frontend layout.

## License

[Apache-2.0](LICENSE).
