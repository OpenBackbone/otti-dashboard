// Shared browser constants for every dashboard view.

export const VIEWS = ["status", "layers", "services", "containers", "ingress", "network"];
export const GRAPH_VIEWS = ["layers", "services", "containers", "ingress", "network"];
export const AGENTS_VIEWS = ["layers", "containers"];
export const DEFAULT_VIEW = "status";
export const HASH_PREFIX = "#";
export const API_PATHS = {
  graph: "/api/graph",
  changes: "/api/changes",
  status: "/api/status",
  blast: (nodeId) => `/api/blast/${encodeURIComponent(nodeId)}`,
};
export const POLL_INTERVAL_MS = 15000;
export const CLOCK_INTERVAL_MS = 5000;
export const COPY_FEEDBACK_MS = 1200;
export const SYSTEM_DARK_QUERY = "(prefers-color-scheme: dark)";
export const SHORT_TEXT_MAX = 64;
export const SEARCH_SHORTCUT_KEY = "/";
export const SEARCH_CLEAR_KEY = "Escape";
export const HOST_CHAIN_MAX_DEPTH = 5;
export const EVENT_VIEW_CHANGE = "homelab:view-change";
export const EVENT_LIVE_STATUS = "homelab:status";
export const LIVE_STATUS_GLOBAL = "homelabStatus";
export const NODE_KIND_MACHINE = "machine";
export const NODE_KIND_VM = "vm";
export const NODE_KIND_CONTAINER = "container";
export const NODE_KIND_SERVICE = "service";
export const NODE_KIND_ROUTE = "route";
export const NODE_KIND_DEVICE = "device";
export const NODE_KIND_NETWORK = "network";
export const HOST_KINDS = [NODE_KIND_MACHINE, NODE_KIND_VM];
export const GRAPH_NODE_KINDS = [
  NODE_KIND_MACHINE,
  NODE_KIND_VM,
  NODE_KIND_CONTAINER,
  NODE_KIND_SERVICE,
  NODE_KIND_ROUTE,
  NODE_KIND_DEVICE,
  NODE_KIND_NETWORK,
];
export const EDGE_KIND_DEPENDS_ON = "depends_on";
export const EDGE_KIND_RUNS_ON = "runs_on";
export const EDGE_KIND_STARTS_AFTER = "starts_after";
export const EDGE_KIND_VIA = "via";
export const EDGE_KIND_ROUTES_TO = "routes_to";
export const EDGE_KIND_MEMBER_OF = "member_of";
export const VIEW_DESCRIPTIONS = {
  layers: {
    title: "Layers",
    subtitle: "Machines, VMs, services and containers grouped by host. Containment is runs-on.",
  },
  services: {
    title: "Services",
    subtitle: "Dependency columns. Arrows point from a node to what it depends on, moving left to right.",
  },
  containers: {
    title: "Containers",
    subtitle: "Containers grouped by host. Arrows point from a container to what it depends on.",
  },
  ingress: {
    title: "Ingress",
    subtitle: "Public routes flow left to right through shared edge proxies to their targets.",
  },
  network: {
    title: "Network",
    subtitle: "Machines, their VMs and the devices or networks they depend on.",
  },
};
export const KIND_LABELS = {
  machine: "L1 machine",
  vm: "L2 vm",
  container: "L3 container",
  service: "L4 service",
  route: "route",
  device: "device",
  network: "network",
};
export const LIVE_CLASS_ISSUE = "st-issue";
export const LIVE_CLASS_STALE = "st-stale";
export const LIVE_CLASS_IDLE = "st-idle";
export const LIVE_CLASS_UP = "st-up";
export const LIVE_CLASSES = [LIVE_CLASS_ISSUE, LIVE_CLASS_STALE, LIVE_CLASS_IDLE, LIVE_CLASS_UP];
export const NODE_ROLE_LANE = "lane";
export const NODE_ROLE_HOST = "host";
export const NODE_ROLE_NODE = "node";
export const CARD_WIDTH = 148;
export const CARD_HEIGHT = 42;
export const CARD_TEXT_WIDTH = 128;
