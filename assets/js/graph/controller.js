// Initializes and drives the Cytoscape graph views.

import { AGENTS_VIEWS, API_PATHS, EVENT_LIVE_STATUS, EVENT_VIEW_CHANGE, LIVE_CLASSES, NODE_ROLE_LANE, POLL_INTERVAL_MS, SYSTEM_DARK_QUERY, VIEW_DESCRIPTIONS } from "../core/constants.js";
import { escapeHtml, getElement as $ } from "../core/dom.js";
import { fetchJSON } from "../core/api.js";
import { getLiveStatus as liveStatus, getLiveStatusClass as liveClass } from "../core/live-status.js";
import { formatAgo as ago, getBlastKey as blastKey, getNodeKey as nodeKey } from "../core/format.js";
import { buildNodeIndex, resolveNode } from "../core/graph-index.js";
import { buildElements, collectVisibleNodes } from "./model.js";
import { computeLayout } from "./layouts.js";
import { buildGraphStylesheet } from "./style.js";
import { renderChangesList, renderEmptyDetails, renderNodeDetails } from "./details.js";
import { getCurrentView, setView } from "../core/router.js";

const MIN_ZOOM = 0.55;
const MAX_ZOOM = 2.2;
const MIN_FIT_ZOOM = 0.85;
const MAX_FIT_ZOOM = 1.2;
const MIN_FOCUS_ZOOM = 0.85;
const MAX_FOCUS_ZOOM = 1.4;
const FIT_PADDING = 24;
const FOCUS_PADDING = 72;
const ZOOM_STEP = 1.2;
const RESIZE_DEBOUNCE_MS = 120;

let cy = null;
let resizeTimer = null;
const renderedViews = new Set();
const state = { graph: null, nodeIndex: new Map(), changes: [], stamp: "", selected: null, blast: null };

function clamp(value, minimum, maximum) {
  return Math.min(maximum, Math.max(minimum, value));
}

function isInteractiveNode(node) {
  return node.data("role") !== NODE_ROLE_LANE;
}
function getInteractiveNodes() {
  return cy.nodes().filter(isInteractiveNode);
}

function resolveNodeKey(id) {
  const match = resolveNode(state.nodeIndex, id);
  return match ? nodeKey(match) : id;
}
const showAgents = () => $("#show-agents").checked;

function updateZoomLabel() {
  if (!cy) return;
  $("#zoom-level").textContent = `${Math.round(cy.zoom() * 100)}%`;
}

function applyViewport(zoom, panX, panY) {
  cy.zoom(zoom);
  cy.pan({ x: panX, y: panY });
  updateZoomLabel();
}

function fitBox(box, padding, minZoom, maxZoom) {
  const availableWidth = Math.max(40, cy.width() - padding * 2);
  const availableHeight = Math.max(40, cy.height() - padding * 2);
  if (!box || box.w <= 0 || box.h <= 0) return;
  const fitZoom = Math.min(availableWidth / box.w, availableHeight / box.h);
  if (fitZoom >= minZoom) {
    const zoom = clamp(fitZoom, minZoom, maxZoom);
    const centerX = box.x1 + box.w / 2;
    const centerY = box.y1 + box.h / 2;
    applyViewport(zoom, cy.width() / 2 - zoom * centerX, cy.height() / 2 - zoom * centerY);
    return;
  }
  const widthZoom = Math.max(availableWidth / box.w, minZoom);
  const zoom = clamp(widthZoom, minZoom, maxZoom);
  const centerX = box.x1 + box.w / 2;
  applyViewport(zoom, cy.width() / 2 - zoom * centerX, padding - zoom * box.y1);
}

function fitDefault() {
  if (!cy) return;
  fitBox(cy.elements().boundingBox(), FIT_PADDING, MIN_FIT_ZOOM, MAX_FIT_ZOOM);
}

function fitWidth() {
  if (!cy) return;
  const box = cy.elements().boundingBox();
  if (!box || box.w <= 0) return;
  const availableWidth = Math.max(40, cy.width() - FIT_PADDING * 2);
  const zoom = clamp(availableWidth / box.w, MIN_FIT_ZOOM, MAX_FIT_ZOOM);
  const centerX = box.x1 + box.w / 2;
  applyViewport(zoom, cy.width() / 2 - zoom * centerX, FIT_PADDING - zoom * box.y1);
}

function zoomAroundCenter(factor) {
  if (!cy) return;
  const centerX = cy.width() / 2;
  const centerY = cy.height() / 2;
  const currentZoom = cy.zoom();
  const pan = cy.pan();
  const modelX = (centerX - pan.x) / currentZoom;
  const modelY = (centerY - pan.y) / currentZoom;
  const nextZoom = clamp(currentZoom * factor, MIN_ZOOM, MAX_ZOOM);
  applyViewport(nextZoom, centerX - modelX * nextZoom, centerY - modelY * nextZoom);
}

function applyLive() {
  if (!cy) return;
  getInteractiveNodes().forEach((node) => {
    node.removeClass(LIVE_CLASSES.join(" "));
    const raw = state.nodeIndex.get(node.id());
    const status = liveStatus(raw ? nodeKey(raw) : node.id());
    const className = liveClass(status);
    if (className) node.addClass(className);
  });
}

function applySelectionClasses() {
  if (!cy) return;
  getInteractiveNodes().removeClass("selected");
  cy.edges().removeClass("focused");
  if (!state.selected) return;
  const selectedNode = cy.getElementById(state.selected);
  if (!selectedNode.nonempty() || selectedNode.data("role") === NODE_ROLE_LANE) return;
  selectedNode.addClass("selected");
  selectedNode.connectedEdges().addClass("focused");
}

function render(fitCamera) {
  if (!state.graph) return;
  const view = getCurrentView();
  const visibleKeys = collectVisibleNodes(view, state.graph, showAgents());
  const layout = computeLayout(view, state.graph, visibleKeys);
  const elements = buildElements(view, state.graph, state.changes, visibleKeys, layout);
  cy.batch(() => {
    cy.elements().remove();
    cy.add([...elements.lanes, ...elements.edges, ...elements.nodes]);
  });
  applyLive();
  if (state.blast) applyBlastClasses(state.blast);
  applySelectionClasses();
  applySearch();
  if (fitCamera) fitDefault();
  else updateZoomLabel();
}

// ------------------------------------------------------------ data

async function refresh() {
  let g, changes;
  try {
    [g, changes] = await Promise.all([fetchJSON(API_PATHS.graph), fetchJSON(API_PATHS.changes)]);
  } catch (e) {
    banner(`Cannot reach the dashboard: ${e.message}`);
    return;
  }
  const stamp = `${g.revision}|${g.loaded_at}|${(g.nodes || []).length}`;
  const chStamp = JSON.stringify((changes.changes || []).map((c) => [c.id, c.state, c.nodes, c.internal_node_ids, c.expires_at]));
  const structural = stamp !== state.stamp;
  const changesChanged = chStamp !== state.stampCh;
  state.graph = g;
  state.nodeIndex = buildNodeIndex(g);
  if (state.selected) state.selected = resolveNodeKey(state.selected);
  state.changes = changes.changes || [];
  state.stamp = stamp;
  state.stampCh = chStamp;
  state.graphError = g.error || null;
  state.changesError = changes.error || null;

  const msgs = [];
  if (g.error) msgs.push(`Otti graph refresh failed; showing the last good graph.\n${g.error}`);
  if (changes.error) msgs.push(`Otti changes refresh failed; showing the last good changes.\n${changes.error}`);
  const errs = (g.violations || []).filter((v) => v.severity === "error");
  if (errs.length) msgs.push(`${errs.length} Otti violation(s):\n` + errs.map((v) => `• ${v.rule}${v.node ? ` (${v.node})` : ""}${v.value ? `: ${v.value}` : ""}`).join("\n"));
  banner(msgs.join("\n\n"));
  $("#meta").textContent = `rev ${g.revision || "?"} · loaded ${ago(g.loaded_at)} · ${(g.nodes || []).length} nodes · ${state.changes.length} open change${state.changes.length === 1 ? "" : "s"}`;
  $("#agents-toggle").hidden = !AGENTS_VIEWS.includes(getCurrentView());

  if (structural || changesChanged) {
    renderChanges();
    if (getCurrentView() === "status") {
      if (state.selected) renderDetails();
    } else {
      const needsFit = !renderedViews.has(getCurrentView());
      render(needsFit);
      renderedViews.add(getCurrentView());
      if (state.selected) renderDetails();
    }
  }
}

function banner(text) {
  const b = $("#banner");
  b.hidden = !text; b.textContent = text || "";
}

function renderChanges() {
  $("#changes").innerHTML = renderChangesList(state.changes);
  $("#changes-count").textContent = String(state.changes.length);
}

function renderDetails() {
  const details = $("#details");
  if (!state.selected) {
    details.innerHTML = renderEmptyDetails();
    return;
  }
  details.innerHTML = renderNodeDetails({
    graph: state.graph,
    nodeIndex: state.nodeIndex,
    nodeKey: state.selected,
    changes: state.changes,
    liveStatus: liveStatus(state.selected),
    blast: state.blast,
  });
  applySelectionClasses();
}

// ------------------------------------------------------------ interaction

function isNodeInView(key) {
  return Boolean(cy && cy.getElementById(key).nonempty());
}

function focusNodes(ids) {
  if (!ids || !ids.length) return;
  const keys = ids.map(resolveNodeKey);
  if (getCurrentView() === "status") setView("layers");
  else if (!isNodeInView(keys[0]) && getCurrentView() !== "layers") setView("layers");
  if (!cy) return;
  let selection = cy.collection();
  for (const key of keys) {
    const node = cy.getElementById(key);
    if (node.nonempty() && isInteractiveNode(node)) selection = selection.union(node);
  }
  if (selection.nonempty()) {
    fitBox(selection.boundingBox(), FOCUS_PADDING, MIN_FOCUS_ZOOM, MAX_FOCUS_ZOOM);
  }
  showDetails(keys[0]);
}

function showDetails(id) {
  id = resolveNodeKey(id);
  if (state.blast && blastKey(state.blast) !== id) { state.blast = null; clearBlastClasses(); }
  state.selected = id;
  renderDetails();
}

async function toggleBlast(id) {
  id = resolveNodeKey(id);
  if (state.blast && blastKey(state.blast) === id) {
    state.blast = null;
    clearBlastClasses();
    renderDetails();
    return;
  }
  const targetNode = state.nodeIndex.get(id);
  const target = (targetNode && (targetNode.internal_id || targetNode.id)) || id;
  try {
    const blast = await fetchJSON(API_PATHS.blast(target));
    if (state.selected !== id) return;
    state.blast = { ...blast, internal_id: blast.internal_id || target };
    applyBlastClasses(state.blast);
    renderDetails();
  } catch (e) {
    if (state.selected !== id) return;
    const output = $("#blast-out");
    if (output) output.innerHTML = `<p class="hint">Cannot load blast radius: ${escapeHtml(e.message)}</p>`;
  }
}

function clearBlastClasses() {
  if (!cy) return;
  cy.elements().removeClass("blast origin faded");
}

function applyBlastClasses(blast) {
  if (!cy || !blast) return;
  clearBlastClasses();
  const target = blastKey(blast);
  const affectedIds = new Set([target, ...((blast.affected || []).map((item) => item.internal_id || item.id))]);
  cy.batch(() => {
    getInteractiveNodes().forEach((node) => {
      if (node.id() === target) node.addClass("origin");
      else if (affectedIds.has(node.id())) node.addClass("blast");
      else node.addClass("faded");
    });
    cy.edges().forEach((edge) => {
      if (affectedIds.has(edge.source().id()) && affectedIds.has(edge.target().id())) edge.addClass("blast");
      else edge.addClass("faded");
    });
  });
}

function focusChangeCard(card) {
  let ids = [];
  try {
    ids = JSON.parse(card.dataset.nodes || "[]");
  } catch {
    ids = [];
  }
  focusNodes(ids);
}

function handleDetailsClick(event) {
  const link = event.target.closest("[data-node-id]");
  if (link) {
    focusNodes([link.dataset.nodeId]);
    return;
  }
  const blastButton = event.target.closest("#blast-btn");
  if (blastButton && state.selected) {
    toggleBlast(state.selected);
    return;
  }
  const card = event.target.closest(".change-card");
  if (card) focusChangeCard(card);
}

function handleChangesClick(event) {
  const card = event.target.closest(".change-card");
  if (card) focusChangeCard(card);
}

function handleChangeCardKey(event) {
  if (event.key !== "Enter" && event.key !== " ") return;
  const card = event.target.closest(".change-card");
  if (!card) return;
  event.preventDefault();
  focusChangeCard(card);
}

function applySearch() {
  if (!cy) return;
  const interactive = getInteractiveNodes();
  interactive.removeClass("match search-dim");
  if (getCurrentView() === "status") return;
  const query = $("#search").value.trim().toLowerCase();
  const countElement = $("#search-count");
  if (!query) {
    countElement.textContent = "";
    return;
  }
  const matches = interactive.filter((node) => String(node.data("search") || "").includes(query));
  const matchedIds = new Set(matches.map((node) => node.id()));
  interactive.forEach((node) => {
    if (!matchedIds.has(node.id())) node.addClass("search-dim");
  });
  matches.addClass("match");
  countElement.textContent = `${matches.length} match${matches.length === 1 ? "" : "es"}`;
}

function handleNodeTap(event) {
  const node = event.target;
  if (!isInteractiveNode(node)) return;
  showDetails(node.id());
}

function handleNodeHoverIn(event) {
  if (!isInteractiveNode(event.target)) return;
  cy.container().style.cursor = "pointer";
}

function handleNodeHoverOut() {
  if (cy) cy.container().style.cursor = "";
}

function handleViewChange(event) {
  const view = event.detail.view;
  if (view === "status" || !cy) return;
  cy.resize();
  const description = VIEW_DESCRIPTIONS[view];
  if (description) {
    $("#graph-title").textContent = description.title;
    $("#graph-subtitle").textContent = description.subtitle;
  }
  if (!state.graph) return;
  render(true);
  renderedViews.add(view);
}

function handleResize() {
  if (!cy || getCurrentView() === "status") return;
  clearTimeout(resizeTimer);
  resizeTimer = setTimeout(() => {
    cy.resize();
    fitDefault();
  }, RESIZE_DEBOUNCE_MS);
}

function applySystemTheme() {
  if (!cy) return;
  cy.style(buildGraphStylesheet());
}

export function initGraph() {
  cy = cytoscape({
    container: $("#cy"),
    wheelSensitivity: 0.22,
    minZoom: MIN_ZOOM,
    maxZoom: MAX_ZOOM,
    boxSelectionEnabled: false,
    style: buildGraphStylesheet(),
  });
  cy.on("zoom", updateZoomLabel);
  cy.on("tap", "node", handleNodeTap);
  cy.on("mouseover", "node", handleNodeHoverIn);
  cy.on("mouseout", "node", handleNodeHoverOut);
  cy.on("mouseover", "edge", (ev) => ev.target.addClass("hover"));
  cy.on("mouseout", "edge", (ev) => ev.target.removeClass("hover"));
  updateZoomLabel();
  $("#zoom-in").addEventListener("click", () => zoomAroundCenter(ZOOM_STEP));
  $("#zoom-out").addEventListener("click", () => zoomAroundCenter(1 / ZOOM_STEP));
  $("#zoom-fit").addEventListener("click", fitDefault);
  $("#zoom-width").addEventListener("click", fitWidth);
  $("#search").addEventListener("input", applySearch);
  $("#show-agents").addEventListener("change", () => {
    if (getCurrentView() !== "status") render(true);
  });
  $("#details").addEventListener("click", handleDetailsClick);
  $("#details").addEventListener("keydown", handleChangeCardKey);
  $("#changes").addEventListener("click", handleChangesClick);
  $("#changes").addEventListener("keydown", handleChangeCardKey);

  document.addEventListener(EVENT_LIVE_STATUS, () => {
    applyLive();
    if (state.selected) renderDetails();
  });
  document.addEventListener(EVENT_VIEW_CHANGE, handleViewChange);
  window.addEventListener("resize", handleResize);
  window.matchMedia(SYSTEM_DARK_QUERY).addEventListener("change", applySystemTheme);

  refresh();
  setInterval(refresh, POLL_INTERVAL_MS);
  return {
    getCy: () => cy,
    showNode: (id) => focusNodes([id]),
  };
}
