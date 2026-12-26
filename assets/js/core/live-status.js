// Publishes live status from the status poller to graph nodes as border states.

import {
  EVENT_LIVE_STATUS,
  LIVE_CLASS_IDLE,
  LIVE_CLASS_ISSUE,
  LIVE_CLASS_STALE,
  LIVE_CLASS_UP,
  LIVE_STATUS_GLOBAL,
} from "./constants.js";

const ISSUE_STATUSES = ["down", "stopped", "missing", "unhealthy"];

export function publishLiveStatus(payload) {
  window[LIVE_STATUS_GLOBAL] = payload;
  document.dispatchEvent(new CustomEvent(EVENT_LIVE_STATUS));
}

export function getLiveStatus(nodeKey) {
  const nodes = (window[LIVE_STATUS_GLOBAL] || {}).nodes || {};
  return nodes[nodeKey];
}

export function getLiveStatusClass(status) {
  if (ISSUE_STATUSES.includes(status)) return LIVE_CLASS_ISSUE;
  if (status === "stale") return LIVE_CLASS_STALE;
  if (status === "idle") return LIVE_CLASS_IDLE;
  if (status === "up") return LIVE_CLASS_UP;
  return "";
}

export function getLiveStatusTone(status) {
  if (status === "up") return "ok";
  if (ISSUE_STATUSES.includes(status)) return "bad";
  if (status === "stale" || status === "idle") return "warn";
  return "";
}
