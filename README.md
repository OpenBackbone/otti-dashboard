<p align="center">
  <img src="docs/otti-dashboard.png" width="128" height="128" alt="Otti Dashboard">
</p>

<h1 align="center">Otti Dashboard</h1>

<p align="center">See your whole homelab at a glance, in your browser.</p>

## Why

Your agents run your machines, but you still want to know what's going on
without asking them. Otti Dashboard shows what
[Otti](https://github.com/OpenBackbone/otti) knows, on one page:

- **is everything up?** The health of every service and container, with
  problems listed first;
- **what runs where**, from physical machines down to containers and public
  routes;
- **what breaks if this goes down:** select a node in a graph view to see its
  blast radius;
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

1. Use any coding agent that supports skills.
2. Install the Otti skill:

   ```sh
   npx skills add OpenBackbone/otti
   ```

3. Ask your agent: *"Deploy Otti Dashboard next to my Otti server."*

The dashboard ships as a container image. It also needs Prometheus and Grafana,
which the [otti-platform](https://github.com/OpenBackbone/otti-platform)
observability stack provides.

## Learn more

- [Reference](docs/reference.md): configuration, an example `compose.yaml`,
  how status is worked out, and the HTTP API.
- [Contributing](CONTRIBUTING.md): build, test and frontend layout.

## License

[Apache-2.0](LICENSE).
