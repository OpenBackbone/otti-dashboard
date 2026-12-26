// Entry module: boots the status and graph views, shared search shortcuts,
// copy buttons and hash routing.

import {
  COPY_FEEDBACK_MS,
  EVENT_VIEW_CHANGE,
  SEARCH_CLEAR_KEY,
  SEARCH_SHORTCUT_KEY,
} from "./core/constants.js";
import { copyText, getElement } from "./core/dom.js";
import { startRouter } from "./core/router.js";
import { initGraph } from "./graph/controller.js";
import { initStatus } from "./status.js";

function handleShortcut(event) {
  const search = getElement("#search");
  if (event.key === SEARCH_SHORTCUT_KEY && document.activeElement !== search) {
    event.preventDefault();
    search.focus();
    return;
  }
  if (event.key === SEARCH_CLEAR_KEY && document.activeElement === search) {
    search.value = "";
    search.dispatchEvent(new Event("input", { bubbles: true }));
    search.blur();
  }
}

async function handleCopyClick(event) {
  const button = event.target.closest("[data-copy]");
  if (!button) return;
  await copyText(button.dataset.copy);
  button.classList.add("copied");
  setTimeout(() => button.classList.remove("copied"), COPY_FEEDBACK_MS);
}

function handleViewChange() {
  getElement("#search-count").textContent = "";
  getElement("#search").dispatchEvent(new Event("input", { bubbles: true }));
}

initStatus();
const graph = initGraph();
window.homelab = {
  get cy() { return graph.getCy(); },
  showNode: graph.showNode,
};

document.addEventListener("keydown", handleShortcut);
document.addEventListener("click", handleCopyClick);
document.addEventListener(EVENT_VIEW_CHANGE, handleViewChange);
startRouter();
