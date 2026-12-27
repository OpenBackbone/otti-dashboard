// HTML renderers for the graph details panel, blast radius output and open
// changes. All graph-supplied strings are escaped before they reach the DOM.

import {
  EDGE_KIND_DEPENDS_ON,
  EDGE_KIND_MEMBER_OF,
  EDGE_KIND_ROUTES_TO,
  EDGE_KIND_RUNS_ON,
  EDGE_KIND_STARTS_AFTER,
  EDGE_KIND_VIA,
  KIND_LABELS,
} from "../core/constants.js";
import { escapeHtml } from "../core/dom.js";
import {
  formatUntil,
  getBlastKey,
  getChangeInternalIds,
  getEdgeFrom,
  getEdgeTo,
  getHostKey,
} from "../core/format.js";
import { getContainersOnHost, getHostChain, getWorkloadsOnHost } from "../core/graph-index.js";
import { getLiveStatusTone } from "../core/live-status.js";

const DEPENDENCY_KINDS = [
  EDGE_KIND_DEPENDS_ON,
  EDGE_KIND_RUNS_ON,
  EDGE_KIND_STARTS_AFTER,
  EDGE_KIND_VIA,
  EDGE_KIND_ROUTES_TO,
  EDGE_KIND_MEMBER_OF,
];

const STATE_TONES = {
  alive: "ok",
  conflict: "bad",
  lost: "bad",
  stopped: "warn",
};

function nodeLink(nodeIndex, nodeKey) {
  const raw = nodeIndex.get(nodeKey);
  const label = raw ? raw.id || raw.label || nodeKey : nodeKey;
  return `<button type="button" class="link" data-node-id="${escapeHtml(nodeKey)}">${escapeHtml(label)}</button>`;
}

function hostChainHtml(nodeIndex, hostKey) {
  const chain = getHostChain(nodeIndex, hostKey);
  if (!chain.length) return nodeLink(nodeIndex, hostKey);
  return chain.map((key) => nodeLink(nodeIndex, key)).join(" → ");
}

function renderLinkList(title, items) {
  if (!items.length) return "";
  return `<h4 class="detail-heading">${escapeHtml(title)}</h4><ul class="link-list">${items.map((item) => `<li>${item}</li>`).join("")}</ul>`;
}

/** Renders a single open-change card. Clicking it focuses the touched nodes. */
export function renderChangeCard(change) {
  const internalIds = getChangeInternalIds(change);
  const nodes = change.nodes || [];
  const incident = String(change.state || "").toLowerCase().includes("incident")
    || String(change.kind || "").toLowerCase().includes("incident");
  const closed = String(change.state || "").toLowerCase() === "closed";
  const classes = ["change-card"];
  if (incident) classes.push("incident");
  if (closed) classes.push("closed");
  return `<article class="${classes.join(" ")}" data-nodes="${escapeHtml(JSON.stringify(internalIds))}" tabindex="0" role="button">
    <div class="sum">${escapeHtml(change.intent || change.summary || "Open change")}</div>
    <div class="sub">${escapeHtml(change.state || "")} · ${escapeHtml(change.actor || "unknown")} · ${escapeHtml(nodes.join(", ") || "no touches")}</div>
    <div class="sub">expires ${escapeHtml(formatUntil(change.expires_at))} · <code>${escapeHtml(change.id || "")}</code></div>
  </article>`;
}

/** Renders the list of open change cards, or the empty-state text. */
export function renderChangesList(changes) {
  if (!changes || !changes.length) return `<p class="dim">No open changes.</p>`;
  return changes.map(renderChangeCard).join("");
}

/** Renders the default details panel before a node is selected. */
export function renderEmptyDetails() {
  return `<div class="details-empty">
    <h3>Select a node</h3>
    <p class="hint">Click any card in the graph to see its host chain, dependencies, open changes and blast radius.</p>
  </div>`;
}

function renderBlastPanel(blast, nodeIndex) {
  const summary = blast.summary || {};
  const tier1 = summary.tier1 || [];
  const affected = blast.affected || [];
  const rows = affected.map((item) => {
    const key = item.internal_id || item.id;
    const details = `${item.kind || ""}${item.tier ? ` t${item.tier}` : ""}${item.edge ? ` ← ${item.edge}` : ""}${item.through ? ` ${item.through}` : ""}`;
    return `<li>${nodeLink(nodeIndex, key)} <span class="dim">${escapeHtml(details)}</span></li>`;
  });
  const changes = blast.changes || [];
  const changeBlock = changes.length
    ? `<h4 class="detail-heading">Changes touching this blast radius</h4><div class="changes-inline">${renderChangesList(changes)}</div>`
    : "";
  const list = rows.length ? `<ul class="link-list">${rows.join("")}</ul>` : `<p class="dim">Nothing depends on it.</p>`;
  return `<div class="blast-panel">
    <p class="blast-summary">${summary.services || 0} services · ${summary.containers || 0} containers · ${summary.hosts || 0} hosts · ${summary.routes || 0} routes affected</p>
    ${tier1.length ? `<p class="tier-one"><b>Tier 1:</b> ${escapeHtml(tier1.join(", "))}</p>` : ""}
    ${list}
    ${changeBlock}
    <p class="hint">Some affected nodes may be outside this view.</p>
  </div>`;
}

function renderMetadataRows(node) {
  return Object.entries(node.metadata || {})
    .filter(([key]) => !["id", "name"].includes(key))
    .map(([key, value]) => {
      let formatted = value;
      if (Array.isArray(value)) formatted = value.join(", ");
      else if (typeof value === "object" && value !== null) formatted = JSON.stringify(value);
      return `<dt>${escapeHtml(key)}</dt><dd>${escapeHtml(formatted)}</dd>`;
    });
}

function collectNeedsRows(nodeIndex, edges, nodeKey) {
  const rows = [];
  for (const edge of edges) {
    if (getEdgeFrom(edge) !== nodeKey || !DEPENDENCY_KINDS.includes(edge.kind)) continue;
    const label = edge.label ? ` <span class="dim">${escapeHtml(edge.label)}</span>` : "";
    rows.push(`${nodeLink(nodeIndex, getEdgeTo(edge))}<span class="kind-tag">${escapeHtml(edge.kind)}</span>${label}`);
  }
  return rows;
}

function collectUsedByRows(nodeIndex, edges, nodeKey) {
  const sources = new Set();
  for (const edge of edges) {
    if (getEdgeTo(edge) === nodeKey) sources.add(getEdgeFrom(edge));
  }
  return Array.from(sources).map((sourceKey) => nodeLink(nodeIndex, sourceKey));
}

/**
 * Renders the full details panel for a selected node key.
 * Returns HTML with data-node-id links and a #blast-btn action for the controller.
 */
export function renderNodeDetails({ graph, nodeIndex, nodeKey, changes, liveStatus, blast }) {
  const node = nodeIndex.get(nodeKey);
  if (!node) return `<p class="hint">Node ${escapeHtml(nodeKey)} is no longer in the graph.</p>`;
  const edges = (graph && graph.edges) || [];
  const hostKey = getHostKey(node);
  const tierPill = node.tier ? ` <span class="pill t${node.tier}">tier ${node.tier}</span>` : "";
  const stateTone = STATE_TONES[node.state] || "";
  const liveTone = getLiveStatusTone(liveStatus);
  const statePills = [
    `<span class="state-pill ${stateTone}">Otti ${escapeHtml(node.state || "unknown")}</span>`,
    liveStatus ? `<span class="state-pill ${liveTone}">live ${escapeHtml(liveStatus)}</span>` : "",
  ].join("");

  const sections = [];
  const metadataRows = renderMetadataRows(node);
  if (metadataRows.length) {
    sections.push(`<h4 class="detail-heading">Metadata</h4><dl class="detail-grid">${metadataRows.join("")}</dl>`);
  }

  if (hostKey) {
    sections.push(renderLinkList("Runs on", [hostChainHtml(nodeIndex, hostKey)]));
  }
  if (node.kind === "container" || node.kind === "service" || node.kind === "vm" || node.kind === "machine") {
    const containers = getContainersOnHost(graph, nodeKey).map((key) => nodeLink(nodeIndex, key));
    sections.push(renderLinkList("Containers here", containers));
    const workloads = getWorkloadsOnHost(graph, nodeKey).map((key) => nodeLink(nodeIndex, key));
    sections.push(renderLinkList("Services and workloads", workloads));
  }
  const needsRows = collectNeedsRows(nodeIndex, edges, nodeKey);
  sections.push(renderLinkList("Needs", needsRows));
  const usedByRows = collectUsedByRows(nodeIndex, edges, nodeKey);
  sections.push(renderLinkList("Used by", usedByRows));

  const blastActive = Boolean(blast && getBlastKey(blast) === nodeKey);
  const blastHtml = blastActive ? renderBlastPanel(blast, nodeIndex) : "";
  const touchingChanges = (changes || []).filter((change) => getChangeInternalIds(change).includes(nodeKey));

  return `
    <div class="detail-head"><h3>${escapeHtml(node.label || node.id)}</h3>${tierPill}</div>
    <p class="detail-meta"><span>${escapeHtml(KIND_LABELS[node.kind] || node.kind || "node")}</span> · <code>${escapeHtml(node.id)}</code></p>
    <div class="state-row">${statePills}</div>
    ${sections.join("")}
    <div class="detail-actions">
      <button type="button" class="blast-btn${blastActive ? " active" : ""}" id="blast-btn">${blastActive ? "Clear blast radius" : "Blast radius"}</button>
    </div>
    <div id="blast-out">${blastHtml}</div>
    ${touchingChanges.length ? `<h4 class="detail-heading">Open changes (${touchingChanges.length})</h4><div class="changes-inline">${renderChangesList(touchingChanges)}</div>` : ""}
  `;
}
