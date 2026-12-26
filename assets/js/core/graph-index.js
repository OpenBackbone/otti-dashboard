// Indexes over the Otti graph for host chains and hosted workloads.

import { HOST_CHAIN_MAX_DEPTH } from "./constants.js";
import { getHostKey, getNodeKey } from "./format.js";

export function buildNodeIndex(graph) {
  return new Map(((graph && graph.nodes) || []).map((node) => [getNodeKey(node), node]));
}

/** Resolves a node by internal key, or by a unique public ID, else returns null. */
export function resolveNode(nodeIndex, id) {
  const direct = nodeIndex.get(id);
  if (direct) return direct;
  let match = null;
  for (const node of nodeIndex.values()) {
    if (node.id !== id) continue;
    if (match) return null;
    match = node;
  }
  return match;
}

export function getHostChain(nodeIndex, hostKey) {
  const chain = [];
  let cursor = hostKey;
  for (let depth = 0; depth < HOST_CHAIN_MAX_DEPTH && cursor; depth += 1) {
    const node = resolveNode(nodeIndex, cursor);
    if (!node) break;
    chain.push(getNodeKey(node));
    cursor = getHostKey(node) || null;
  }
  return chain;
}

export function getContainersOnHost(graph, hostKey) {
  return ((graph && graph.nodes) || [])
    .filter((node) => node.kind === "container" && getHostKey(node) === hostKey)
    .map(getNodeKey);
}

export function getWorkloadsOnHost(graph, hostKey) {
  const nodeIndex = buildNodeIndex(graph);
  return ((graph && graph.nodes) || [])
    .filter((node) => {
      if (node.kind !== "service" && node.kind !== "container") return false;
      const nodeHost = getHostKey(node);
      return nodeHost === hostKey || getHostChain(nodeIndex, nodeHost).includes(hostKey);
    })
    .map(getNodeKey);
}
