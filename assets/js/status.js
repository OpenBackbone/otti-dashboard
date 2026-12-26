// Status view: one tile per Otti container or native service, nested under its
// Otti host chain. Polls /api/status and publishes it as window.homelabStatus
// (+ a "homelab:status" event) for the graph views.
"use strict";

import { API_PATHS, CLOCK_INTERVAL_MS, POLL_INTERVAL_MS } from "./core/constants.js";
import { getElement, getElements } from "./core/dom.js";
import { fetchJSON } from "./core/api.js";
import { publishLiveStatus } from "./core/live-status.js";
import { getHostKey as tileHostKey, getNodeKey as nodeKey, stripScheme } from "./core/format.js";

export function initStatus() {
  const SLOW_MS = 300;
  const params = new URLSearchParams(location.search);
  const initialFilter = params.get("filter") === "external" ? "public" : (params.get("filter") || "all");
  const st = { data: null, filter: initialFilter, query: "", signature: "" };
  const els = {
    groups: getElement("#groups"), attention: getElement("#attention"), summary: getElement("#summary"), updated: getElement("#updated"),
    warnings: getElement("#warnings"), search: getElement("#search"), searchCount: getElement("#search-count"), refresh: getElement("#refresh"), tile: getElement("#tile-template"),
  };
  const STATE_TEXT = { down: "down", unhealthy: "unhealthy", stopped: "stopped", missing: "missing", idle: "idle",
    stale: "host unreachable", unknown: "checking" };

  // ---------------------------------------------------------------- data

  async function load() {
    els.refresh.disabled = true;
    try {
      st.data = await fetchJSON(API_PATHS.status, { cache: "no-store" });
      publishLiveStatus(st.data);
      render(false);
    } catch (e) {
      els.warnings.hidden = false;
      els.warnings.textContent = `Cannot reach /api/status: ${e.message}`;
    } finally {
      els.refresh.disabled = false;
      updateTimestamp();
    }
  }

  const services = () => (st.data && st.data.services) || [];
  const hosts = () => (st.data && st.data.hosts) || [];
  const hostParentKey = (h) => h.parent_internal_id || h.parent;
  const hostById = () => new Map(hosts().map((h) => [nodeKey(h), h]));
  const hostIssue = (h) => h.status === "down" || h.status === "stale";

  // ---------------------------------------------------------------- render

  function slow(ms) { return ms != null && ms >= SLOW_MS; }

  function signature(list) {
    return JSON.stringify([st.filter, st.query, st.data && st.data.warnings, st.data && st.data.stale,
      hosts().map((h) => [nodeKey(h), h.id, h.parent_internal_id, h.status, h.public, h.mesh, h.lan]),
      list.map((s) => [nodeKey(s), s.id, s.host_internal_id, s.status, s.local_status, s.external_status, s.issue, s.name, s.external_url, s.mesh_url, s.lan_url,
        s.note, s.extra_links, s.stale_since, s.metrics_url, s.containers.map((c) => c.status),
        slow(s.latency_ms), slow(s.external_latency_ms)])]);
  }

  function render(force) {
    if (!st.data) return;
    const list = filtered();
    renderSummary();
    updateSearchCount(list);
    const sig = signature(list);
    if (!force && sig === st.signature) { refreshTooltips(); return; }
    st.signature = sig;
    renderWarnings();
    renderAttention();
    renderGroups(list);
  }

  // Hosts in Otti order; each holds tiles placed directly on it, then its
  // child VMs recursively. Tiles without a host come last.
  function renderGroups(list) {
    els.groups.replaceChildren();
    if (!list.length) {
      const p = document.createElement("p");
      p.className = "empty";
      p.textContent = services().length ? "No services match this search or filter." : "No services discovered yet.";
      els.groups.append(p);
      return;
    }
    const byHost = new Map();
    const across = [];
    for (const s of list) {
      const hostKey = tileHostKey(s);
      if (!hostKey) { across.push(s); continue; }
      if (!byHost.has(hostKey)) byHost.set(hostKey, []);
      byHost.get(hostKey).push(s);
    }
    const children = new Map();
    for (const h of hosts()) {
      const parentKey = hostParentKey(h);
      if (!parentKey) continue;
      if (!children.has(parentKey)) children.set(parentKey, []);
      children.get(parentKey).push(h);
    }
    const filtering = st.filter !== "all" || st.query.trim();
    const hasContent = (h) => byHost.has(nodeKey(h)) || (!filtering && hostIssue(h)) || (children.get(nodeKey(h)) || []).some(hasContent);

    const section = (h, level) => {
      const el = document.createElement("section");
      el.className = h.kind === "machine" ? "machine" : "vm";
      if (hostIssue(h)) el.classList.add("has-issue");
      el.append(hostHead(h, level));
      const tiles = (byHost.get(nodeKey(h)) || []).sort(byName);
      if (tiles.length) {
        const grid = document.createElement("div");
        grid.className = "grid";
        for (const s of tiles) grid.append(renderTile(s));
        el.append(grid);
      }
      for (const c of children.get(nodeKey(h)) || []) if (hasContent(c)) el.append(section(c, level + 1));
      return el;
    };
    for (const h of hosts().filter((x) => !hostParentKey(x))) if (hasContent(h)) els.groups.append(section(h, 1));

    if (across.length) {
      const el = document.createElement("section");
      el.className = "machine";
      const head = document.createElement("div");
      head.className = "host-head";
      head.innerHTML = `<span class="name">Across hosts</span><span class="layer">L4 services with containers on several hosts</span>`;
      const grid = document.createElement("div");
      grid.className = "grid";
      for (const s of across.sort(byName)) grid.append(renderTile(s));
      el.append(head, grid);
      els.groups.append(el);
    }
  }

  function byName(a, b) { return a.modeled - b.modeled || a.name.toLowerCase().localeCompare(b.name.toLowerCase()); }

  function hostHead(h, level) {
    const head = document.createElement("div");
    head.className = "host-head";
    const name = document.createElement("span");
    name.className = "name";
    name.textContent = h.name;
    const layer = document.createElement("span");
    layer.className = "layer";
    layer.textContent = h.kind === "machine" ? "L1 machine" : `L2 vm${level > 2 ? " (nested)" : ""} · Otti ${h.state || "?"}`;
    const addr = document.createElement("span");
    addr.className = "addr";
    for (const [kind, value] of [["public", h.public], ["mesh", h.mesh], ["lan", h.lan]]) {
      if (!value) continue;
      const tag = document.createElement("span");
      tag.className = `addr-tag ${kind}`;
      tag.textContent = `${kind} ${value}`;
      addr.append(tag);
    }
    const docker = document.createElement("span");
    docker.className = `docker ${h.status || ""}`;
    docker.textContent = h.status === "down" ? "host down" : h.status === "stale" ? "host stale" : h.status === "up" ? "alive" : `Otti: ${h.state || "unknown"}`;
    if (h.error) docker.title = h.error;
    const graph = document.createElement("button");
    graph.className = "link";
    graph.textContent = "graph";
    graph.title = "Show in the Layers view";
    graph.addEventListener("click", () => window.homelab && window.homelab.showNode(nodeKey(h)));
    head.append(name, layer, addr, docker, graph);
    return head;
  }

  function renderAttention() {
    const issues = services().filter((s) => s.issue);
    const down = hosts().filter(hostIssue);
    const grid = els.attention.querySelector(".grid");
    grid.replaceChildren();
    if ((!issues.length && !down.length) || st.filter === "issues") { els.attention.hidden = true; return; }
    for (const h of down) grid.append(hostTile(h));
    for (const s of issues) grid.append(renderTile(s));
    els.attention.hidden = false;
  }

  function hostTile(h) {
    const node = els.tile.content.firstElementChild.cloneNode(true);
    node.classList.add("has-issue");
    node.querySelector(".dot").classList.add("down");
    node.querySelector("h3").textContent = h.name;
    node.querySelector(".badges").append(badge("", h.kind === "machine" ? "L1" : "L2", h.kind));
    node.querySelector(".state").textContent = h.status === "stale" ? "host stale" : "host down";
    node.querySelector(".state").classList.add("bad");
    node.querySelector(".chips").textContent = "containers below show their last known state";
    node.querySelector(".sub").textContent = h.error || "";
    node.querySelector(".actions").append(graphButton(nodeKey(h)));
    return node;
  }

  function renderTile(s) {
    const node = els.tile.content.firstElementChild.cloneNode(true);
    node.dataset.id = nodeKey(s);
    node.classList.add(`is-${s.status}`);
    if (s.issue) node.classList.add("has-issue");
    if (!s.modeled) node.classList.add("unmodeled");
    node.querySelector(".dot").classList.add(s.status);
    node.querySelector("h3").textContent = s.name;

    const badges = node.querySelector(".badges");
    if (s.tier === 1) badges.append(badge("t1", "t1", "Tier 1: relied on daily"));
    if (s.access === "mfa" || s.access === "native") {
      badges.append(badge(s.access, s.access, s.access === "mfa" ? "Public access requires Authelia MFA" : "App handles its own login"));
    }
    if (s.stale_since) {
      node.classList.add("is-stale");
      badges.append(badge("stale", "stale", `Host unreachable; container state from ${new Date(s.stale_since).toLocaleTimeString()}`));
    }

    const stateEl = node.querySelector(".state");
    const text = stateText(s);
    stateEl.textContent = text;
    stateEl.classList.add(s.issue ? "bad" : s.status);
    stateEl.hidden = !text;

    // L3: the containers that implement it (or "native" for host services).
    const chips = node.querySelector(".chips");
    if (s.containers.length) {
      for (const c of s.containers) {
        const chip = document.createElement("span");
        chip.className = "chip";
        chip.title = `L3 container ${c.id || c.name} on ${c.host}: ${c.status}${c.state ? ` (${c.state}${c.health ? ", " + c.health : ""})` : ""}`;
        const dot = document.createElement("span");
        dot.className = `mini-dot ${c.status}`;
        chip.append(dot, document.createTextNode(c.name));
        if (!tileHostKey(s)) {
          const h = document.createElement("span");
          h.className = "host";
          h.textContent = `@${c.host}`;
          chip.append(h);
        }
        chips.append(chip);
      }
    } else if (tileHostKey(s)) {
      const host = hostById().get(tileHostKey(s)) || hostById().get(s.host) || {};
      chips.textContent = `native on ${host.name || s.host || tileHostKey(s)}`;
    }

    node.querySelector(".sub").textContent = s.note || shortAddress(s);

    const actions = node.querySelector(".actions");
    if (s.external_url) actions.append(publicButton(s));
    if (s.mesh_url) actions.append(meshButton(s));
    if (s.lan_url) actions.append(lanButton(s));
    for (const link of s.extra_links || []) actions.append(extraLink(link));
    if (s.metrics_url) {
      actions.append(extraLink({ label: "metrics", url: s.metrics_url, title: "Grafana: CPU, memory, restarts and logs", newTab: true }));
    }
    if (s.modeled) actions.append(graphButton(nodeKey(s)));
    if (s.lan_url || s.mesh_url || s.external_url) actions.append(copyButton(s));
    node.title = tooltip(s);
    return node;
  }

  function badge(kind, text, title) {
    const el = document.createElement("span");
    el.className = `badge ${kind}`;
    el.textContent = text;
    el.title = title;
    return el;
  }

  function graphButton(id) {
    const b = document.createElement("button");
    b.type = "button";
    b.className = "btn ghost";
    b.textContent = "graph";
    b.title = "Show in the Layers view (blast radius, dependencies)";
    b.addEventListener("click", () => window.homelab && window.homelab.showNode(id));
    return b;
  }

  function publicButton(s) {
    const a = document.createElement("a");
    a.className = "btn primary";
    a.href = s.external_url;
    a.target = "_blank";
    a.rel = "noreferrer noopener";
    a.title = s.external_url;
    const dot = document.createElement("span");
    dot.className = `mini-dot ${s.external_status || "unchecked"}`;
    a.append(dot, document.createTextNode("Public ↗"));
    return a;
  }

  function meshButton(s) {
    const v = s.mesh_url;
    if (/^https?:\/\//.test(v)) {
      const a = document.createElement("a");
      a.className = "btn mesh";
      a.href = v;
      a.target = "_blank";
      a.rel = "noreferrer noopener";
      a.title = v;
      a.textContent = "Mesh ↗";
      return a;
    }
    const b = document.createElement("button");
    b.type = "button";
    b.className = "btn mono mesh";
    b.dataset.copy = v;
    b.textContent = `mesh ${v}`;
    b.title = `Copy mesh address (${v})`;
    return b;
  }

  function lanButton(s) {
    const v = s.lan_url;
    if (/^(https?|smb):\/\//.test(v)) {
      const a = document.createElement("a");
      a.className = "btn";
      a.href = v;
      a.target = "_blank";
      a.rel = "noreferrer noopener";
      a.title = v;
      a.textContent = v.startsWith("smb:") ? "SMB ↗" : "LAN ↗";
      return a;
    }
    const b = document.createElement("button");
    b.type = "button";
    b.className = "btn mono";
    b.dataset.copy = v;
    b.textContent = v;
    b.title = `Copy LAN address (${v})`;
    return b;
  }

  function extraLink(link) {
    const a = document.createElement("a");
    a.className = "btn ghost";
    a.href = link.url;
    a.title = link.title || link.url;
    a.textContent = link.label;
    if (link.newTab || /^https?:/.test(link.url)) { a.target = "_blank"; a.rel = "noreferrer noopener"; }
    return a;
  }

  function copyButton(s) {
    const [label, v] = s.lan_url ? ["LAN address", s.lan_url]
      : s.mesh_url ? ["mesh address", s.mesh_url]
      : ["public URL", s.external_url];
    const b = document.createElement("button");
    b.type = "button";
    b.className = "btn ghost copy";
    b.dataset.copy = v;
    b.title = `Copy ${label}: ${v}`;
    b.textContent = "⧉";
    return b;
  }

  function stateText(s) {
    if (s.local_status === "up" && ["down", "unhealthy"].includes(s.external_status)) return "edge down";
    if (s.status === "up") {
      const ms = s.latency_ms ?? s.external_latency_ms;
      return slow(ms) ? `slow · ${ms} ms` : "";
    }
    if (s.containers.some((c) => c.state === "restarting")) return "restarting";
    return STATE_TEXT[s.status] || "";
  }

  function shortAddress(s) {
    const parts = [];
    if (s.lan_url) parts.push(`lan ${stripScheme(s.lan_url)}`);
    if (s.mesh_url) parts.push(`mesh ${stripScheme(s.mesh_url)}`);
    if (!parts.length && s.external_url) parts.push(`public ${stripScheme(s.external_url)}`);
    return parts.join(" · ");
  }

  function tooltip(s) {
    const hm = hostById();
    const chain = [];
    for (let h = hm.get(tileHostKey(s)) || hm.get(s.host); h; h = hm.get(hostParentKey(h))) chain.unshift(`${h.kind === "machine" ? "L1" : "L2"} ${h.name}`);
    const lines = [s.name];
    if (chain.length) lines.push(chain.join(" › "));
    for (const c of s.containers) lines.push(`L3 ${c.name}@${c.host}  ${c.status}${c.state ? ` (${c.state})` : ""}`);
    for (const e of s.externals || []) lines.push(`Public    ${e.url}  ${probeText(e.status, e.latency_ms)}`);
    if (s.mesh_url) lines.push(`Mesh      ${s.mesh_url}  ${probeText(s.local_status, s.latency_ms)}`);
    if (s.lan_url) lines.push(`LAN       ${s.lan_url}  ${probeText(s.local_status, s.latency_ms)}`);
    if (s.on_demand) lines.push("Started on demand");
    if (s.stale_since) lines.push(`Stale: host unreachable since ${new Date(s.stale_since).toLocaleTimeString()}`);
    return lines.join("\n");
  }

  function probeText(status, ms) {
    if (!status || status === "unchecked") return "(not probed)";
    return ms == null ? `(${status})` : `(${status}, ${ms} ms)`;
  }

  function refreshTooltips() {
    const byId = new Map(services().map((s) => [nodeKey(s), s]));
    for (const t of getElements("#status-view .tile[data-id]")) {
      const s = byId.get(t.dataset.id);
      if (s) t.title = tooltip(s);
    }
  }

  function updateSearchCount(list) {
    if (getElement("#status-view").hidden) return;
    const query = st.query.trim();
    els.searchCount.textContent = query ? `${list.length} of ${services().length}` : "";
  }

  function renderSummary() {
    const list = services();
    const count = (p) => list.filter(p).length;
    const parts = [
      ["up", count((s) => s.status === "up" && !s.issue), "up"],
      ["idle", count((s) => s.status === "idle"), "idle"],
      ["bad", count((s) => s.issue) + hosts().filter(hostIssue).length, "need attention"],
      ["unknown", count((s) => s.status === "unknown"), "checking"],
    ];
    els.summary.replaceChildren();
    for (const [kind, n, label] of parts) {
      if (n === 0 && kind !== "up") continue;
      const pill = document.createElement("span");
      pill.className = `pill ${kind}`;
      pill.textContent = `${n} ${label}`;
      pill.title = "Live status (Status tab)";
      els.summary.append(pill);
    }
  }

  function renderWarnings() {
    const w = (st.data && st.data.warnings) || [];
    const lines = [];
    if (st.data && st.data.stale) lines.push("<b>Live data is stale</b>: discovery has not completed recently.");
    if (w.length) lines.push(`<b>Warnings</b> (${w.length}):`);
    els.warnings.innerHTML = lines.join("\n");
    for (const x of w) els.warnings.append(document.createTextNode(`\n• ${x}`));
    els.warnings.hidden = !lines.length;
  }

  function filtered() {
    const query = st.query.trim().toLowerCase();
    const hm = hostById();
    return services().filter((s) => {
      if (st.filter === "public" && !s.external_url) return false;
      if (st.filter === "mesh" && !s.mesh_url) return false;
      if (st.filter === "lan" && !s.lan_url) return false;
      if (st.filter === "issues" && !s.issue) return false;
      if (!query) return true;
      const matchedHosts = (s.hosts || []).map((h) => hosts().find((host) => nodeKey(host) === h || host.id === h) || hm.get(h)).filter(Boolean);
      const hostTerms = matchedHosts.flatMap((host) => [host.name, host.id, host.public, host.mesh, host.lan]);
      return [s.name, s.id, ...hostTerms, ...s.containers.map((c) => c.name), s.external_url, s.mesh_url, s.lan_url, s.note]
        .filter(Boolean).join(" ").toLowerCase().includes(query);
    });
  }

  // ---------------------------------------------------------------- misc

  function ago(v) {
    if (!v) return null;
    const sec = Math.max(0, Math.round((Date.now() - new Date(v).getTime()) / 1000));
    if (sec < 5) return "just now";
    if (sec < 60) return `${sec}s ago`;
    const m = Math.floor(sec / 60);
    return m < 60 ? `${m}m ago` : `${Math.floor(m / 60)}h ago`;
  }

  function updateTimestamp() {
    if (!st.data) return;
    const parts = [];
    const d = ago(st.data.updated_at);
    const p = ago(st.data.probed_at);
    if (d) parts.push(`status ${d}`);
    parts.push(p ? `checked ${p}` : "first check running");
    els.updated.textContent = parts.join(" · ");
  }

  function syncUrl() {
    const next = new URLSearchParams();
    if (st.filter !== "all") next.set("filter", st.filter);
    const qs = next.toString();
    history.replaceState(null, "", `${location.pathname}${qs ? "?" + qs : ""}${location.hash}`);
  }

  function setFilter(f) {
    st.filter = f;
    for (const b of getElements(".filters button")) b.classList.toggle("active", b.dataset.filter === f);
  }

  // ---------------------------------------------------------------- events

  els.refresh.addEventListener("click", load);
  els.search.addEventListener("input", (e) => { st.query = e.target.value; render(true); });
  setFilter(st.filter);
  for (const b of getElements(".filters button")) {
    b.addEventListener("click", () => { setFilter(b.dataset.filter); syncUrl(); render(true); });
  }
  document.addEventListener("visibilitychange", () => { if (!document.hidden) load(); });

  load();
  setInterval(() => { if (!document.hidden) load(); }, POLL_INTERVAL_MS);
  setInterval(updateTimestamp, CLOCK_INTERVAL_MS);
}
