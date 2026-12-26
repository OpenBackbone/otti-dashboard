// Deterministic, readable layouts for the five graph views. Host views use
// packed host blocks; Services uses left-to-right dependency columns; Ingress
// and Network use visible lanes with column headers.

import {
  CARD_HEIGHT,
  CARD_WIDTH,
  EDGE_KIND_ROUTES_TO,
  EDGE_KIND_VIA,
  HOST_KINDS,
  NODE_KIND_CONTAINER,
  NODE_KIND_DEVICE,
  NODE_KIND_MACHINE,
  NODE_KIND_NETWORK,
  NODE_KIND_ROUTE,
  NODE_KIND_SERVICE,
  NODE_KIND_VM,
} from "../core/constants.js";
import { getEdgeFrom, getEdgeTo, getHostKey, getNodeKey, getShortLabel } from "../core/format.js";
import { buildNodeIndex } from "../core/graph-index.js";
import { collectViewEdges } from "./model.js";

const PAD_X = 10;
const GAP_X = 8;
const GAP_Y = 8;
const PAD_BOTTOM = 12;
const LANE_HEADER = 34;
const HOST_LANE_HEADER = 46;
const LANE_GAP_X = 16;
const LANE_ROW_GAP = 18;
const SHELF_MAX_WIDTH = 1020;
const RANK_LANE_GAP = 14;
const RANK_MAX_ROWS = 18;
const INGRESS_LANE_GAP = 28;
const NETWORK_LANE_GAP = 30;
const NETWORK_ROW_GAP = 10;

const HOST_COLS_ONE_MAX = 4;
const HOST_COLS_TWO_MAX = 12;
const HOST_COLS = { one: 1, two: 2, three: 3 };

const KIND_ORDER = {
  [NODE_KIND_MACHINE]: 0,
  [NODE_KIND_VM]: 1,
  [NODE_KIND_SERVICE]: 2,
  [NODE_KIND_CONTAINER]: 3,
  [NODE_KIND_ROUTE]: 4,
  [NODE_KIND_DEVICE]: 5,
  [NODE_KIND_NETWORK]: 6,
};

/** Orders two graph nodes by their short labels, case-insensitively. */
function compareLabels(a, b) {
  return getShortLabel(a).toLowerCase().localeCompare(getShortLabel(b).toLowerCase());
}

/** Orders two node keys by host, kind and short label for stable column placement. */
function compareKeysByHostKindLabel(nodeIndex, a, b) {
  const first = nodeIndex.get(a);
  const second = nodeIndex.get(b);
  const hostCompare = String(getHostKey(first) || "").localeCompare(String(getHostKey(second) || ""));
  if (hostCompare) return hostCompare;
  const kindCompare = (KIND_ORDER[first.kind] ?? 9) - (KIND_ORDER[second.kind] ?? 9);
  if (kindCompare) return kindCompare;
  return compareLabels(first, second) || a.localeCompare(b);
}

/** Computes a host box width that fits the given number of card columns. */
function laneWidth(cols) {
  return PAD_X * 2 + cols * CARD_WIDTH + Math.max(0, cols - 1) * GAP_X;
}

/** Computes a box height with a header, card rows and bottom padding. */
function laneHeight(header, rows, gapY) {
  return header + rows * CARD_HEIGHT + Math.max(0, rows - 1) * gapY + PAD_BOTTOM;
}

/** Picks the card column count used to lay out a host's children. */
function hostCols(childCount) {
  if (childCount <= HOST_COLS_ONE_MAX) return HOST_COLS.one;
  if (childCount <= HOST_COLS_TWO_MAX) return HOST_COLS.two;
  return HOST_COLS.three;
}

/** Returns visible hosts in depth-first tree order, children before siblings. */
function orderHostNodes(graph, visibleKeys) {
  const hosts = ((graph && graph.nodes) || [])
    .filter((node) => HOST_KINDS.includes(node.kind) && visibleKeys.has(getNodeKey(node)));
  const hostKeys = new Set(hosts.map(getNodeKey));
  const childrenByParent = new Map();
  for (const host of hosts) {
    const parentKey = getHostKey(host);
    if (!parentKey) continue;
    if (!childrenByParent.has(parentKey)) childrenByParent.set(parentKey, []);
    childrenByParent.get(parentKey).push(host);
  }
  for (const list of childrenByParent.values()) list.sort(compareLabels);
  const roots = hosts.filter((host) => !hostKeys.has(getHostKey(host))).sort(compareLabels);
  const ordered = [];
  const seen = new Set();
  for (const root of roots) {
    const stack = [root];
    while (stack.length) {
      const node = stack.pop();
      const key = getNodeKey(node);
      if (seen.has(key)) continue;
      seen.add(key);
      ordered.push(node);
      const children = (childrenByParent.get(key) || []).slice().reverse();
      stack.push(...children);
    }
  }
  for (const host of hosts.slice().sort(compareLabels)) {
    if (!seen.has(getNodeKey(host))) ordered.push(host);
  }
  return ordered;
}

/** Shelves boxes into rows up to maxWidth, tallest first within each row. */
function packBoxes(boxes, maxWidth, rowGap) {
  const shelf = boxes.slice().sort((a, b) => b.height - a.height || a.order - b.order);
  let cursorX = 0;
  let cursorY = 0;
  let rowHeight = 0;
  for (const box of shelf) {
    if (cursorX > 0 && cursorX + box.width > maxWidth) {
      cursorX = 0;
      cursorY += rowHeight + rowGap;
      rowHeight = 0;
    }
    box.x = cursorX;
    box.y = cursorY;
    cursorX += box.width + LANE_GAP_X;
    rowHeight = Math.max(rowHeight, box.height);
  }
  return boxes;
}

/** Builds one sized host box per visible host with its sorted visible children. */
function buildHostBoxes(graph, visibleKeys) {
  const nodeIndex = buildNodeIndex(graph);
  const childrenByHost = new Map();
  for (const key of visibleKeys) {
    const node = nodeIndex.get(key);
    if (!node || (node.kind !== NODE_KIND_CONTAINER && node.kind !== NODE_KIND_SERVICE)) continue;
    const hostKey = getHostKey(node);
    if (!hostKey) continue;
    if (!childrenByHost.has(hostKey)) childrenByHost.set(hostKey, []);
    childrenByHost.get(hostKey).push(key);
  }
  const hosts = orderHostNodes(graph, visibleKeys);
  const boxes = hosts.map((host, order) => {
    const hostKey = getNodeKey(host);
    const children = (childrenByHost.get(hostKey) || []).slice().sort((a, b) => {
      const first = nodeIndex.get(a);
      const second = nodeIndex.get(b);
      return (KIND_ORDER[first.kind] ?? 9) - (KIND_ORDER[second.kind] ?? 9)
        || compareLabels(first, second) || a.localeCompare(b);
    });
    const cols = children.length ? hostCols(children.length) : HOST_COLS.one;
    const rows = Math.max(1, Math.ceil(children.length / cols));
    const header = HOST_LANE_HEADER;
    return {
      hostKey,
      children,
      cols,
      rows,
      order,
      width: Math.max(laneWidth(cols), laneWidth(HOST_COLS.one)),
      height: children.length ? laneHeight(header, rows, GAP_Y) : header + PAD_BOTTOM,
      x: 0,
      y: 0,
    };
  });
  return { boxes, childrenByHost };
}

/** Lays out hosts as packed boxes with their workloads placed in a card grid. */
function buildHostLayout(graph, visibleKeys) {
  const positions = new Map();
  const sizes = new Map();
  const laneHostIds = new Set();
  const lanes = [];
  const { boxes } = buildHostBoxes(graph, visibleKeys);
  packBoxes(boxes, SHELF_MAX_WIDTH, LANE_ROW_GAP);
  for (const box of boxes) {
    const startX = box.x + PAD_X + CARD_WIDTH / 2;
    const startY = box.y + HOST_LANE_HEADER + CARD_HEIGHT / 2;
    box.children.forEach((childKey, index) => {
      const column = index % box.cols;
      const row = Math.floor(index / box.cols);
      positions.set(childKey, {
        x: startX + column * (CARD_WIDTH + GAP_X),
        y: startY + row * (CARD_HEIGHT + GAP_Y),
      });
    });
    positions.set(box.hostKey, { x: box.x + box.width / 2, y: box.y + box.height / 2 });
    sizes.set(box.hostKey, { width: box.width, height: box.height });
    laneHostIds.add(box.hostKey);
  }
  return { positions, sizes, laneHostIds, lanes };
}

/** Counts unique dependency edges between visible nodes and builds their adjacency lists. */
function countDependencies(edges, visibleKeys) {
  const adjacency = new Map();
  const indegree = new Map();
  const seenPairs = new Set();
  for (const key of visibleKeys) {
    adjacency.set(key, []);
    indegree.set(key, 0);
  }
  for (const edge of edges) {
    const from = getEdgeFrom(edge);
    const to = getEdgeTo(edge);
    if (from === to || !visibleKeys.has(from) || !visibleKeys.has(to)) continue;
    const pair = `${from}>${to}`;
    if (seenPairs.has(pair)) continue;
    seenPairs.add(pair);
    adjacency.get(from).push(to);
    indegree.set(to, (indegree.get(to) || 0) + 1);
  }
  for (const list of adjacency.values()) list.sort();
  return { adjacency, indegree };
}

/** Assigns dependency ranks via Kahn's algorithm, placing cycle-bound nodes in a final column. */
function computeDependencyRanks(nodeIndex, visibleKeys, edges) {
  const { adjacency, indegree } = countDependencies(edges, visibleKeys);
  const sortedKeys = Array.from(visibleKeys).sort((a, b) => compareKeysByHostKindLabel(nodeIndex, a, b));
  const rank = new Map(sortedKeys.map((key) => [key, 0]));
  const queue = sortedKeys.filter((key) => indegree.get(key) === 0);
  let cursor = 0;
  while (cursor < queue.length) {
    const key = queue[cursor];
    cursor += 1;
    for (const target of adjacency.get(key) || []) {
      rank.set(target, Math.max(rank.get(target) || 0, (rank.get(key) || 0) + 1));
      indegree.set(target, (indegree.get(target) || 0) - 1);
      if (indegree.get(target) === 0) queue.push(target);
    }
  }
  let maxRank = 0;
  for (const value of rank.values()) maxRank = Math.max(maxRank, value);
  for (const key of sortedKeys) {
    if ((indegree.get(key) || 0) > 0) rank.set(key, maxRank + 1);
  }
  return rank;
}

/** Lays out services in dependency-rank columns with one labelled lane per column. */
function buildServicesLayout(graph, visibleKeys) {
  const nodeIndex = buildNodeIndex(graph);
  const edges = collectViewEdges("services", graph, visibleKeys);
  const rank = computeDependencyRanks(nodeIndex, visibleKeys, edges);
  const byRank = new Map();
  for (const key of visibleKeys) {
    const value = rank.get(key) || 0;
    if (!byRank.has(value)) byRank.set(value, []);
    byRank.get(value).push(key);
  }
  const positions = new Map();
  const sizes = new Map();
  const lanes = [];
  const laneHostIds = new Set();
  const levels = Array.from(byRank.keys()).sort((a, b) => a - b);
  let cursorX = 0;
  for (const level of levels) {
    const keys = byRank.get(level).slice().sort((a, b) => compareKeysByHostKindLabel(nodeIndex, a, b));
    const cols = Math.max(1, Math.ceil(keys.length / RANK_MAX_ROWS));
    const rows = Math.ceil(keys.length / cols);
    const width = laneWidth(cols);
    const height = laneHeight(LANE_HEADER, rows, GAP_Y);
    const laneLabel = level === 0 ? "1 · Top-level" : `${level + 1} · Depends on →`;
    lanes.push({
      id: `lane:services:${level}`,
      label: laneLabel,
      x: cursorX + width / 2,
      y: height / 2,
      width,
      height,
    });
    keys.forEach((key, index) => {
      const column = Math.floor(index / rows);
      const row = index % rows;
      positions.set(key, {
        x: cursorX + PAD_X + CARD_WIDTH / 2 + column * (CARD_WIDTH + GAP_X),
        y: LANE_HEADER + CARD_HEIGHT / 2 + row * (CARD_HEIGHT + GAP_Y),
      });
    });
    cursorX += width + RANK_LANE_GAP;
  }
  return { positions, sizes, laneHostIds, lanes };
}

/** Finds the free nonnegative row nearest to desiredRow, preferring the lower row on ties. */
function findNearestFreeRow(desiredRow, usedRows) {
  const desired = Math.max(0, desiredRow);
  let lower = Math.floor(desired);
  let upper = lower + 1;
  while (true) {
    const lowerDistance = lower >= 0 ? desired - lower : Infinity;
    const upperDistance = upper - desired;
    if (lowerDistance <= upperDistance) {
      if (lower >= 0 && !usedRows.has(lower)) return lower;
      lower -= 1;
      continue;
    }
    if (!usedRows.has(upper)) return upper;
    upper += 1;
  }
}

/** Records a node's ingress column placement and reserves its row in that column. */
function placeIngressNode(placements, usedRows, key, column, row) {
  placements.set(key, { column, row });
  usedRows[column].add(row);
}

function buildIngressLayout(graph, visibleKeys) {
  const nodes = ((graph && graph.nodes) || []).filter((node) => visibleKeys.has(getNodeKey(node)));
  const nodeIndex = buildNodeIndex(graph);
  const routes = nodes.filter((node) => node.kind === NODE_KIND_ROUTE).sort(compareLabels);
  const edges = collectViewEdges("ingress", graph, visibleKeys);
  const placements = new Map();
  const usedRows = [new Set(), new Set(), new Set()];
  const routeRow = new Map();
  routes.forEach((route, row) => {
    const key = getNodeKey(route);
    routeRow.set(key, row);
    placeIngressNode(placements, usedRows, key, 0, row);
  });
  const targetRows = new Map();
  for (const edge of edges) {
    if (edge.kind !== EDGE_KIND_ROUTES_TO) continue;
    const from = getEdgeFrom(edge);
    const to = getEdgeTo(edge);
    if (!routeRow.has(from) || !nodeIndex.has(to)) continue;
    const preferredRow = routeRow.get(from);
    if (!targetRows.has(to) || preferredRow < targetRows.get(to)) targetRows.set(to, preferredRow);
  }
  const targetEntries = Array.from(targetRows.entries())
    .filter(([key]) => !placements.has(key))
    .map(([key, preferredRow]) => ({ key, preferredRow }))
    .sort((a, b) => a.preferredRow - b.preferredRow || a.key.localeCompare(b.key));
  for (const entry of targetEntries) {
    const row = findNearestFreeRow(entry.preferredRow, usedRows[2]);
    placeIngressNode(placements, usedRows, entry.key, 2, row);
  }
  const viaRows = new Map();
  for (const edge of edges) {
    if (edge.kind !== EDGE_KIND_VIA) continue;
    const from = getEdgeFrom(edge);
    const to = getEdgeTo(edge);
    if (!routeRow.has(from) || !nodeIndex.has(to)) continue;
    const rows = viaRows.get(to) || [];
    rows.push(routeRow.get(from));
    viaRows.set(to, rows);
  }
  const viaEntries = Array.from(viaRows.entries())
    .filter(([key]) => !placements.has(key))
    .map(([key, rows]) => ({
      key,
      average: rows.reduce((sum, value) => sum + value, 0) / rows.length,
    }))
    .sort((a, b) => a.average - b.average || a.key.localeCompare(b.key));
  for (const entry of viaEntries) {
    const row = findNearestFreeRow(entry.average, usedRows[1]);
    placeIngressNode(placements, usedRows, entry.key, 1, row);
  }
  const fallbackKeys = Array.from(visibleKeys)
    .filter((key) => !placements.has(key) && nodeIndex.has(key))
    .sort((a, b) => a.localeCompare(b));
  for (const key of fallbackKeys) {
    const node = nodeIndex.get(key);
    const column = node.kind === NODE_KIND_ROUTE ? 0 : 2;
    const row = findNearestFreeRow(0, usedRows[column]);
    placeIngressNode(placements, usedRows, key, column, row);
  }
  let totalRows = 1;
  for (const rows of usedRows) {
    for (const row of rows) totalRows = Math.max(totalRows, row + 1);
  }
  const laneHeightValue = laneHeight(LANE_HEADER, totalRows, GAP_Y);
  const rowPitch = CARD_HEIGHT + GAP_Y;
  const width = laneWidth(1);
  const columnX = [0, width + INGRESS_LANE_GAP, (width + INGRESS_LANE_GAP) * 2];
  const positions = new Map();
  const sizes = new Map();
  const laneHostIds = new Set();
  for (const [key, entry] of placements) {
    positions.set(key, {
      x: columnX[entry.column] + PAD_X + CARD_WIDTH / 2,
      y: LANE_HEADER + CARD_HEIGHT / 2 + entry.row * rowPitch,
    });
  }
  const labels = ["Public routes", "Shared edge", "Targets"];
  const lanes = labels.map((label, index) => ({
    id: `lane:ingress:${index}`,
    label,
    x: columnX[index] + width / 2,
    y: laneHeightValue / 2,
    width,
    height: laneHeightValue,
  }));
  return { positions, sizes, laneHostIds, lanes };
}

function buildNetworkLayout(graph, visibleKeys) {
  const nodes = ((graph && graph.nodes) || []).filter((node) => visibleKeys.has(getNodeKey(node)));
  const machines = nodes.filter((node) => node.kind === NODE_KIND_MACHINE).sort(compareLabels);
  const vms = nodes.filter((node) => node.kind === NODE_KIND_VM).sort(compareLabels);
  const networkItems = nodes
    .filter((node) => node.kind === NODE_KIND_NETWORK || node.kind === NODE_KIND_DEVICE)
    .sort((a, b) => (KIND_ORDER[a.kind] ?? 9) - (KIND_ORDER[b.kind] ?? 9) || compareLabels(a, b));
  const machineKeys = new Set(machines.map(getNodeKey));
  const vmsByMachine = new Map();
  const unparentedVms = [];
  for (const vm of vms) {
    const parentKey = getHostKey(vm);
    if (parentKey && machineKeys.has(parentKey)) {
      if (!vmsByMachine.has(parentKey)) vmsByMachine.set(parentKey, []);
      vmsByMachine.get(parentKey).push(vm);
    } else {
      unparentedVms.push(vm);
    }
  }
  let rowCursor = 0;
  const machineRows = machines.map((machine) => {
    const children = vmsByMachine.get(getNodeKey(machine)) || [];
    const startRow = rowCursor;
    const span = Math.max(1, children.length);
    rowCursor += span;
    return { machine, children, startRow, span };
  });
  const unparentedStart = rowCursor;
  rowCursor += unparentedVms.length;
  const totalRows = Math.max(1, rowCursor, networkItems.length);
  const rowPitch = CARD_HEIGHT + NETWORK_ROW_GAP;
  const height = laneHeight(LANE_HEADER, totalRows, NETWORK_ROW_GAP);
  const width = laneWidth(1);
  const columnX = [0, width + NETWORK_LANE_GAP, (width + NETWORK_LANE_GAP) * 2];
  const rowY = (row) => LANE_HEADER + CARD_HEIGHT / 2 + row * rowPitch;
  const positions = new Map();
  const sizes = new Map();
  const laneHostIds = new Set();
  for (const entry of machineRows) {
    positions.set(getNodeKey(entry.machine), {
      x: columnX[0] + PAD_X + CARD_WIDTH / 2,
      y: rowY(entry.startRow + (entry.span - 1) / 2),
    });
    entry.children.forEach((child, index) => {
      positions.set(getNodeKey(child), {
        x: columnX[1] + PAD_X + CARD_WIDTH / 2,
        y: rowY(entry.startRow + index),
      });
    });
  }
  unparentedVms.forEach((vm, index) => {
    positions.set(getNodeKey(vm), {
      x: columnX[1] + PAD_X + CARD_WIDTH / 2,
      y: rowY(unparentedStart + index),
    });
  });
  networkItems.forEach((item, index) => {
    positions.set(getNodeKey(item), {
      x: columnX[2] + PAD_X + CARD_WIDTH / 2,
      y: rowY(index),
    });
  });
  const labels = ["L1 machines", "L2 VMs", "Network & devices"];
  const lanes = labels.map((label, index) => ({
    id: `lane:network:${index}`,
    label,
    x: columnX[index] + width / 2,
    y: height / 2,
    width,
    height,
  }));
  return { positions, sizes, laneHostIds, lanes };
}

function emptyLayout() {
  return { positions: new Map(), sizes: new Map(), laneHostIds: new Set(), lanes: [] };
}

/** Computes absolute node positions for a view from its visible node keys. */
export function computeLayout(view, graph, visibleKeys) {
  switch (view) {
    case "layers":
    case "containers":
      return buildHostLayout(graph, visibleKeys);
    case "services":
      return buildServicesLayout(graph, visibleKeys);
    case "ingress":
      return buildIngressLayout(graph, visibleKeys);
    case "network":
      return buildNetworkLayout(graph, visibleKeys);
    default:
      return emptyLayout();
  }
}
