// Small DOM helpers shared by the status and graph views.

export function getElement(selector, root = document) {
  return root.querySelector(selector);
}

export function getElements(selector, root = document) {
  return Array.from(root.querySelectorAll(selector));
}

export function createElement(tag, className = "", text = null) {
  const element = document.createElement(tag);
  if (className) element.className = className;
  if (text !== null) element.textContent = text;
  return element;
}

export function escapeHtml(value) {
  return String(value ?? "").replace(/[&<>"']/g, (character) => ({
    "&": "&amp;",
    "<": "&lt;",
    ">": "&gt;",
    '"': "&quot;",
    "'": "&#39;",
  }[character]));
}

export async function copyText(value) {
  try {
    await navigator.clipboard.writeText(value);
  } catch {
    const fallback = createElement("textarea", "clipboard-helper");
    fallback.value = value;
    document.body.append(fallback);
    fallback.select();
    document.execCommand("copy");
    fallback.remove();
  }
}
