// Hash-based view routing and view-change events.

import { AGENTS_VIEWS, DEFAULT_VIEW, EVENT_VIEW_CHANGE, GRAPH_VIEWS, HASH_PREFIX, VIEWS } from "./constants.js";
import { getElement, getElements } from "./dom.js";

let currentView = DEFAULT_VIEW;

export function getCurrentView() {
  return currentView;
}

export function getViewFromLocation() {
  const view = location.hash.slice(HASH_PREFIX.length);
  return VIEWS.includes(view) ? view : DEFAULT_VIEW;
}

export function setView(view) {
  if (!VIEWS.includes(view)) return;
  currentView = view;
  getElements("#views button").forEach((button) => button.classList.toggle("active", button.dataset.view === view));
  const isGraph = GRAPH_VIEWS.includes(view);
  getElement("#graph-view").hidden = !isGraph;
  getElement("#legend").hidden = !isGraph;
  getElement("#status-view").hidden = isGraph;
  getElement("#agents-toggle").hidden = !AGENTS_VIEWS.includes(view);
  if (location.hash !== `${HASH_PREFIX}${view}`) history.replaceState(null, "", `${HASH_PREFIX}${view}`);
  document.dispatchEvent(new CustomEvent(EVENT_VIEW_CHANGE, { detail: { view } }));
}

export function startRouter() {
  for (const button of getElements("#views button")) button.addEventListener("click", () => setView(button.dataset.view));
  setView(getViewFromLocation());
  addEventListener("hashchange", () => {
    const view = location.hash.slice(HASH_PREFIX.length);
    if (VIEWS.includes(view) && view !== currentView) setView(view);
  });
}
