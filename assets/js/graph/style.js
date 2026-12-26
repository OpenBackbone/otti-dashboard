// Cytoscape stylesheet for the graph views. Colors come from the same CSS
// tokens as the shell; sizes and weight are fixed so cards stay legible.

import { NODE_ROLE_HOST, NODE_ROLE_NODE } from "../core/constants.js";

const TOKENS = {
  bg: "--bg",
  surface: "--surface",
  lineStrong: "--line-strong",
  line: "--line",
  text: "--text",
  textDim: "--text-dim",
  textFaint: "--text-faint",
  focus: "--focus",
  selection: "--selection",
  ok: "--ok",
  bad: "--bad",
  warn: "--warn",
  idle: "--idle",
  ann: "--ann",
  blast: "--blast",
  blastBg: "--blast-bg",
  edge: "--edge",
  edgeFaint: "--edge-faint",
  laneBg: "--lane-bg",
  laneBorder: "--lane-border",
  kindMachine: "--kind-machine",
  kindMachineBg: "--kind-machine-bg",
  kindVm: "--kind-vm",
  kindVmBg: "--kind-vm-bg",
  kindContainer: "--kind-container",
  kindContainerBg: "--kind-container-bg",
  kindService: "--kind-service",
  kindServiceBg: "--kind-service-bg",
  kindRoute: "--kind-route",
  kindRouteBg: "--kind-route-bg",
  kindDevice: "--kind-device",
  kindDeviceBg: "--kind-device-bg",
  kindNetwork: "--kind-network",
  kindNetworkBg: "--kind-network-bg",
};

const LANE_Z = 0;
const NODE_Z = 10;
const EDGE_Z = 5;
const HOVER_EDGE_Z = 20;
const FOCUS_EDGE_Z = 15;

function readTokens() {
  const styles = getComputedStyle(document.documentElement);
  const result = {};
  for (const [key, variable] of Object.entries(TOKENS)) {
    result[key] = styles.getPropertyValue(variable).trim();
  }
  return result;
}

function laneStyle(tokens) {
  return {
    shape: "round-rectangle",
    label: "data(label)",
    "background-color": tokens.laneBg,
    "background-opacity": 1,
    "border-color": tokens.laneBorder,
    "border-width": 1,
    "border-style": "solid",
    "text-valign": "top",
    "text-halign": "left",
    "text-margin-x": 14,
    "text-margin-y": 10,
    "font-family": "ui-sans-serif, -apple-system, BlinkMacSystemFont, sans-serif",
    "font-size": 10.5,
    "font-weight": 600,
    color: tokens.textDim,
    "text-wrap": "wrap",
    "text-max-width": 180,
    width: "data(width)",
    height: "data(height)",
    events: "no",
    "z-index-compare": "manual",
    "z-index": LANE_Z,
  };
}

function cardStyle(tokens) {
  return {
    shape: "round-rectangle",
    label: "data(display)",
    color: tokens.text,
    "font-family": "ui-sans-serif, -apple-system, BlinkMacSystemFont, sans-serif",
    "font-size": 12,
    "font-weight": 600,
    "line-height": 1.25,
    "text-valign": "center",
    "text-halign": "center",
    "text-wrap": "wrap",
    "text-max-width": "data(textWidth)",
    "background-color": tokens.surface,
    "background-opacity": 1,
    "border-color": tokens.lineStrong,
    "border-width": 1.5,
    width: "data(width)",
    height: "data(height)",
    "min-zoomed-font-size": 9,
    "z-index-compare": "manual",
    "z-index": NODE_Z,
  };
}

function hostLaneStyle(tokens) {
  return {
    "text-valign": "top",
    "text-halign": "left",
    "text-margin-x": 14,
    "text-margin-y": 10,
    "text-wrap": "wrap",
    "text-max-width": "data(textWidth)",
    "line-height": 1.25,
    "background-opacity": 1,
    "border-width": 1.5,
    "z-index-compare": "manual",
    "z-index": LANE_Z + 1,
  };
}

function edgeStyle(tokens) {
  return {
    width: 1.25,
    "line-color": tokens.edge,
    "target-arrow-color": tokens.edge,
    "target-arrow-shape": "triangle",
    "arrow-scale": 0.65,
    "curve-style": "bezier",
    opacity: 0.9,
    label: "",
    "font-family": "ui-sans-serif, -apple-system, BlinkMacSystemFont, sans-serif",
    "font-size": 10.5,
    color: tokens.text,
    "text-rotation": "none",
    "text-wrap": "wrap",
    "text-max-width": 220,
    "text-background-color": tokens.surface,
    "text-background-opacity": 1,
    "text-background-shape": "round-rectangle",
    "text-background-padding": 4,
    "text-border-color": tokens.line,
    "text-border-width": 1,
    "text-border-opacity": 1,
    "text-events": "yes",
    "min-zoomed-font-size": 8.5,
    "z-index-compare": "manual",
    "z-index": EDGE_Z,
  };
}

/** Builds the Cytoscape stylesheet from the current CSS token values. */
export function buildGraphStylesheet() {
  const tokens = readTokens();
  return [
    { selector: 'node[role = "lane"]', style: laneStyle(tokens) },
    { selector: `node[role = "${NODE_ROLE_NODE}"], node[role = "${NODE_ROLE_HOST}"]`, style: cardStyle(tokens) },
    { selector: 'node[kind = "container"]', style: { "background-color": tokens.kindContainerBg, "border-color": tokens.kindContainer } },
    { selector: 'node[kind = "service"]', style: { "background-color": tokens.kindServiceBg, "border-color": tokens.kindService } },
    { selector: 'node[kind = "route"]', style: { "background-color": tokens.kindRouteBg, "border-color": tokens.kindRoute } },
    { selector: 'node[kind = "device"]', style: { "background-color": tokens.kindDeviceBg, "border-color": tokens.kindDevice } },
    { selector: 'node[kind = "network"]', style: { "background-color": tokens.kindNetworkBg, "border-color": tokens.kindNetwork } },
    { selector: `node[role = "${NODE_ROLE_HOST}"]`, style: hostLaneStyle(tokens) },
    { selector: 'node[kind = "machine"]', style: { "background-color": tokens.kindMachineBg, "border-color": tokens.kindMachine } },
    { selector: 'node[kind = "vm"]', style: { "background-color": tokens.kindVmBg, "border-color": tokens.kindVm } },
    { selector: "node.agent", style: { "border-style": "dashed" } },

    { selector: "node.st-up", style: { "border-color": tokens.ok, "border-width": 2 } },
    { selector: "node.st-idle", style: { "border-color": tokens.idle, "background-opacity": 0.6 } },
    { selector: "node.st-stale", style: { "border-color": tokens.warn, "border-style": "dashed", "border-width": 2 } },
    { selector: "node.st-issue", style: { "border-color": tokens.bad, "border-width": 3 } },

    { selector: "node.annotated", style: { "underlay-color": tokens.ann, "underlay-opacity": 0.14, "underlay-padding": 4, "underlay-shape": "round-rectangle" } },
    { selector: "node.match", style: { "border-color": tokens.focus, "border-width": 2.5, "underlay-color": tokens.focus, "underlay-opacity": 0.22, "underlay-padding": 6, "underlay-shape": "round-rectangle" } },
    { selector: "node.selected", style: { "underlay-color": tokens.selection, "underlay-opacity": 0.16, "underlay-padding": 5, "underlay-shape": "round-rectangle" } },
    { selector: "node.blast", style: { "background-color": tokens.blastBg, "border-color": tokens.blast, "border-width": 2, "border-style": "solid", "underlay-color": tokens.blast, "underlay-opacity": 0.14, "underlay-padding": 4, "underlay-shape": "round-rectangle" } },
    { selector: "node.origin", style: { "border-color": tokens.selection, "border-width": 3, "underlay-color": tokens.selection, "underlay-opacity": 0.2, "underlay-padding": 6, "underlay-shape": "round-rectangle" } },
    { selector: "node.search-dim, node.faded", style: { opacity: 0.3 } },

    { selector: "edge", style: edgeStyle(tokens) },
    { selector: 'edge[kind = "runs_on"]', style: { "line-color": tokens.edgeFaint, "target-arrow-color": tokens.edgeFaint, "target-arrow-shape": "none", opacity: 0.75, width: 1 } },
    { selector: 'edge[kind = "member_of"]', style: { "target-arrow-shape": "none", opacity: 0.75 } },
    { selector: 'edge[kind = "starts_after"]', style: { "line-style": "dashed" } },
    { selector: 'edge[kind = "via"]', style: { "line-style": "dotted", opacity: 0.8 } },
    { selector: "edge.hover", style: { "line-color": tokens.text, "target-arrow-color": tokens.text, width: 1.8, opacity: 1, "z-index": HOVER_EDGE_Z } },
    { selector: "edge.hover[label]", style: { label: "data(label)", "z-index": HOVER_EDGE_Z + 1 } },
    { selector: "edge.focused", style: { "line-color": tokens.textDim, "target-arrow-color": tokens.textDim, width: 1.5, opacity: 1, "z-index": FOCUS_EDGE_Z } },
    { selector: "edge.focused[label]", style: { label: "data(label)" } },
    { selector: "edge.blast", style: { "line-color": tokens.blast, "target-arrow-color": tokens.blast, width: 2, opacity: 1 } },
    { selector: "edge.faded", style: { opacity: 0.22 } },
  ];
}
