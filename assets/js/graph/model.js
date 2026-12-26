// Turns the raw Otti graph into Cytoscape elements for each graph view. The
// layout module decides positions and lane geometry; this module owns which
// nodes and edges belong to a view and how they are labelled.

import {
  CARD_HEIGHT,
  CARD_TEXT_WIDTH,
  CARD_WIDTH,
  EDGE_KIND_DEPENDS_ON,
  EDGE_KIND_MEMBER_OF,
  EDGE_KIND_ROUTES_TO,
  EDGE_KIND_RUNS_ON,
  EDGE_KIND_STARTS_AFTER,
  EDGE_KIND_VIA,
  NODE_KIND_CONTAINER,
  NODE_KIND_DEVICE,
  NODE_KIND_MACHINE,
  NODE_KIND_NETWORK,
  NODE_KIND_ROUTE,
  NODE_KIND_SERVICE,
  NODE_KIND_VM,
  NODE_ROLE_HOST,
  NODE_ROLE_LANE,
  NODE_ROLE_NODE,
} from "../core/constants.js";
import {
  getChangeInternalIds,
  getEdgeFrom,
  getEdgeTo,
  getHostAddress,
  getHostKey,
  getNodeKey,
  getShortLabel,
  isAgent,
  shortenText,
} from "../core/format.js";
import { buildNodeIndex } from "../core/graph-index.js";

const EDGE_LABEL_MAX = 80;
const AGENT_FILTERED_KINDS = [NODE_KIND_CONTAINER];

const VIEW_EDGE_KINDS = {
  layers: [],
  services: [EDGE_KIND_DEPENDS_ON, EDGE_KIND_STARTS_AFTER],
  containers: [EDGE_KIND_DEPENDS_ON],
  ingress: [EDGE_KIND_ROUTES_TO, EDGE_KIND_VIA],
  network: [EDGE_KIND_MEMBER_OF, EDGE_KIND_RUNS_ON, EDGE_KIND_DEPENDS_ON],
};

/** Collects the graph node keys shown by a view, honoring the agents toggle. */
export function collectVisibleNodes(view, graph, showAgents) {
  const nodes = (graph && graph.nodes) || [];
  const nodeIndex = buildNodeIndex(graph);
  const visible = new Set();
  const add = (node) => { if (node) visible.add(getNodeKey(node)); };
  const allowKind = (node) => showAgents || !AGENT_FILTERED_KINDS.includes(node.kind) || !isAgent(node);

  if (view === "layers") {
    for (const node of nodes) {
      if ([NODE_KIND_MACHINE, NODE_KIND_VM, NODE_KIND_SERVICE, NODE_KIND_CONTAINER].includes(node.kind) && allowKind(node)) add(node);
    }
    return visible;
  }
  if (view === "services") {
    for (const node of nodes) {
      if ([NODE_KIND_SERVICE, NODE_KIND_CONTAINER, NODE_KIND_VM, NODE_KIND_MACHINE].includes(node.kind)) add(node);
    }
    return visible;
  }
  if (view === "containers") {
    const hostKeys = new Set();
    for (const node of nodes) {
      if (node.kind !== NODE_KIND_CONTAINER || !allowKind(node)) continue;
      add(node);
      const hostKey = getHostKey(node);
      if (hostKey) hostKeys.add(hostKey);
    }
    for (const hostKey of hostKeys) add(nodeIndex.get(hostKey));
    return visible;
  }
  if (view === "ingress") {
    const routeKeys = new Set(nodes.filter((node) => node.kind === NODE_KIND_ROUTE).map(getNodeKey));
    for (const routeKey of routeKeys) visible.add(routeKey);
    for (const edge of (graph && graph.edges) || []) {
      if (!routeKeys.has(getEdgeFrom(edge))) continue;
      if (![EDGE_KIND_ROUTES_TO, EDGE_KIND_VIA].includes(edge.kind)) continue;
      add(nodeIndex.get(getEdgeTo(edge)));
    }
    return visible;
  }
  if (view === "network") {
    for (const node of nodes) {
      if ([NODE_KIND_NETWORK, NODE_KIND_MACHINE, NODE_KIND_VM, NODE_KIND_DEVICE].includes(node.kind)) add(node);
    }
    return visible;
  }
  for (const node of nodes) add(node);
  return visible;
}

/** Returns the raw graph edges drawn in a view, with both ends visible. */
export function collectViewEdges(view, graph, visibleKeys) {
  const allowedKinds = VIEW_EDGE_KINDS[view] || [];
  if (!allowedKinds.length) return [];
  return ((graph && graph.edges) || []).filter((edge) => {
    const from = getEdgeFrom(edge);
    const to = getEdgeTo(edge);
    return allowedKinds.includes(edge.kind) && from !== to && visibleKeys.has(from) && visibleKeys.has(to);
  });
}

function countChangesByNode(changes) {
  const counts = new Map();
  for (const change of changes || []) {
    for (const internalId of getChangeInternalIds(change)) {
      counts.set(internalId, (counts.get(internalId) || 0) + 1);
    }
  }
  return counts;
}

function getDisplayText(node, isHostLane, changeCount) {
  const flag = changeCount ? ` ⚑${changeCount}` : "";
  const shortLabel = getShortLabel(node);
  if (!isHostLane) return `${shortLabel}${flag}`;
  const address = getHostAddress(node);
  return `${shortLabel}${flag}${address ? `\n${address}` : ""}`;
}

function getSearchText(node) {
  return [node.label, node.id, getShortLabel(node), getHostAddress(node)]
    .filter(Boolean)
    .join(" ")
    .toLowerCase();
}

/**
 * Builds the Cytoscape elements for a view from the visible keys and the
 * computed layout.
 */
export function buildElements(view, graph, changes, visibleKeys, layout) {
  const nodeIndex = buildNodeIndex(graph);
  const changeCounts = countChangesByNode(changes);
  const nodes = [];
  for (const key of visibleKeys) {
    const raw = nodeIndex.get(key);
    if (!raw) continue;
    const isHostLane = layout.laneHostIds.has(key);
    const size = layout.sizes.get(key) || { width: CARD_WIDTH, height: CARD_HEIGHT };
    const changeCount = changeCounts.get(key) || 0;
    const classes = [raw.kind];
    if (isAgent(raw)) classes.push("agent");
    if (changeCount) classes.push("annotated");
    nodes.push({
      group: "nodes",
      data: {
        id: key,
        kind: raw.kind,
        role: isHostLane ? NODE_ROLE_HOST : NODE_ROLE_NODE,
        display: getDisplayText(raw, isHostLane, changeCount),
        search: getSearchText(raw),
        width: size.width,
        height: size.height,
        textWidth: isHostLane ? Math.max(72, size.width - 28) : CARD_TEXT_WIDTH,
        host: getHostKey(raw) || undefined,
        tier: raw.tier,
      },
      classes: classes.join(" "),
      position: layout.positions.get(key) || { x: 0, y: 0 },
    });
  }
  const edges = collectViewEdges(view, graph, visibleKeys).map((edge, index) => {
    const from = getEdgeFrom(edge);
    const to = getEdgeTo(edge);
    return {
      group: "edges",
      data: {
        id: `e${index}:${from}>${to}:${edge.kind}`,
        source: from,
        target: to,
        kind: edge.kind,
        label: edge.label ? shortenText(edge.label, EDGE_LABEL_MAX) : "",
      },
    };
  });
  const lanes = layout.lanes.map((lane) => ({
    group: "nodes",
    data: {
      id: lane.id,
      role: NODE_ROLE_LANE,
      label: lane.label,
      width: lane.width,
      height: lane.height,
    },
    position: { x: lane.x, y: lane.y },
    classes: "lane",
    selectable: false,
    grabbable: false,
  }));
  return { nodes, edges, lanes };
}
