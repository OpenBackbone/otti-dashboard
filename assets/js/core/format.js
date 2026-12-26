// Formatting and graph-node access helpers shared by every view.

import { NODE_KIND_CONTAINER, NODE_KIND_ROUTE, NODE_KIND_SERVICE, SHORT_TEXT_MAX } from "./constants.js";

const ADDRESS_KEYS = {
  lan: ["lan", "lan_ip"],
  mesh: ["mesh", "mesh_ip"],
  public: ["public", "public_ip"],
};

const SECONDS_PER_MINUTE = 60;
const SECONDS_PER_HOUR = SECONDS_PER_MINUTE * 60;
const SECONDS_PER_DAY = SECONDS_PER_HOUR * 24;
const SHORT_AGO_SECONDS = 90;
const MEDIUM_AGO_SECONDS = SECONDS_PER_HOUR * 1.5;
const LONG_AGO_SECONDS = SECONDS_PER_DAY * 1.5;

export function shortenText(value, maxLength = SHORT_TEXT_MAX) {
  return value && value.length > maxLength ? `${value.slice(0, maxLength - 1)}…` : value;
}

export function formatAgo(timestamp, now = Date.now()) {
  if (!timestamp) return "?";
  const seconds = (now - new Date(timestamp).getTime()) / 1000;
  if (seconds < SHORT_AGO_SECONDS) return `${Math.max(0, Math.round(seconds))}s ago`;
  if (seconds < MEDIUM_AGO_SECONDS) return `${Math.round(seconds / SECONDS_PER_MINUTE)}m ago`;
  if (seconds < LONG_AGO_SECONDS) return `${Math.round(seconds / SECONDS_PER_HOUR)}h ago`;
  return `${Math.round(seconds / SECONDS_PER_DAY)}d ago`;
}

export function stripScheme(value) {
  return (value || "").replace(/^\w+:\/\//, "").replace(/\/$/, "");
}

export function getNodeKey(node) {
  return node.internal_id || node.id;
}

export function getHostKey(node) {
  return node.host_internal_id || node.host;
}

export function getEdgeFrom(edge) {
  return edge.from_internal_id || edge.from;
}

export function getEdgeTo(edge) {
  return edge.to_internal_id || edge.to;
}

export function getBlastKey(blast) {
  return blast ? blast.internal_id || blast.id : null;
}

export function getChangeInternalIds(change) {
  return change.internal_node_ids || (change.touches || []).map((touch) => touch.internal_id).filter(Boolean);
}

export function getMetadata(node, keys) {
  for (const key of keys) {
    const value = node.metadata && node.metadata[key];
    if (typeof value === "string" && value.trim()) return value.trim();
  }
  return null;
}

export function getDesignation(node) {
  return (getMetadata(node, ["designation"]) || "").toLowerCase();
}

export function isAgent(node) {
  return node.kind === "container" && getDesignation(node) === "agent";
}

export function getShortLabel(node) {
  if (!node) return "";
  const raw = node.label || node.id || "";
  if (node.kind === NODE_KIND_ROUTE) return raw.split(".")[0] || raw;
  if (node.kind === NODE_KIND_CONTAINER || node.kind === NODE_KIND_SERVICE) {
    const parts = raw.split("/");
    return parts[parts.length - 1] || raw;
  }
  return raw;
}

export function getHostAddress(node) {
  const lan = getMetadata(node, ADDRESS_KEYS.lan);
  if (lan) return `lan ${lan}`;
  const mesh = getMetadata(node, ADDRESS_KEYS.mesh);
  if (mesh) return `mesh ${mesh}`;
  const publicAddress = getMetadata(node, ADDRESS_KEYS.public);
  if (publicAddress) return `public ${publicAddress}`;
  return "";
}
