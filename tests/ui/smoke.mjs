// Headless browser smoke test for the Otti Dashboard frontend.
// Reuses the synthetic API fixtures under tests/it/data/.

import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import fs from "node:fs";
import http from "node:http";
import { createRequire } from "node:module";
import net from "node:net";
import path from "node:path";
import { fileURLToPath } from "node:url";

const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT_MODULE || "playwright");

const CURRENT_DIR = path.dirname(fileURLToPath(import.meta.url));
const REPO_ROOT = path.resolve(CURRENT_DIR, "../..");
const FIXTURE_DIR = path.join(REPO_ROOT, "tests", "it", "data");
const DEFAULT_BINARY = path.join(REPO_ROOT, "target", "debug", "otti-dashboard");

const GRAPH_FIXTURE = "otti_graph.json";
const CHANGES_FIXTURE = "otti_changes.json";
const PROMETHEUS_FIXTURE = "prometheus_query.json";

const LOOPBACK_HOST = "127.0.0.1";
const OTTI_GRAPH_PATH = "/v1/graph";
const OTTI_CHANGES_PATH = "/v1/changes";
const PROMETHEUS_QUERY_PATH = "/api/v1/query";
const READYZ_PATH = "/readyz";
const API_STATUS_PATH = "/api/status";
const FAST_REFRESH_SECONDS = "1";
const MOCK_READ_TOKEN = "ui-smoke-read-token";
const MOCK_ETAG = '"rev-1"';
const HTTP_STATUS_OK = 200;
const HTTP_STATUS_NOT_FOUND = 404;
const HEADER_CONTENT_TYPE = "content-type";
const HEADER_ETAG = "etag";
const CONTENT_TYPE_JSON = "application/json";
const EXPECTED_HOST_TEXT = "host-a";
const READY_TIMEOUT_MS = 15_000;
const READY_POLL_MS = 200;
const VIEW_WAIT_MS = 10_000;
const COLOR_SCHEMES = ["light", "dark"];
const GRAPH_VIEW_BUTTON = 'button[data-view="layers"]';
const STATUS_GROUPS_SELECTOR = "#groups";
const GRAPH_VIEW_SELECTOR = "#graph-view";
const CYTOSCAPE_CANVAS_SELECTOR = "#cy canvas";
const LOADING_PLACEHOLDER = "Loading…";

/** Reads a synthetic JSON fixture from tests/it/data/. */
function readFixture(filename) {
  return fs.readFileSync(path.join(FIXTURE_DIR, filename), "utf8");
}

/** Reserves an ephemeral loopback TCP port and returns its port number. */
function allocateLoopbackPort() {
  return new Promise((resolve, reject) => {
    const probe = net.createServer();
    probe.once("error", reject);
    probe.listen(0, LOOPBACK_HOST, () => {
      const address = probe.address();
      const port = typeof address === "object" && address ? address.port : 0;
      probe.close((closeError) => {
        if (closeError) {
          reject(closeError);
          return;
        }
        resolve(port);
      });
    });
  });
}

/** Starts a mock HTTP server answering Otti and Prometheus read endpoints. */
function startMockBackends() {
  const graphBody = readFixture(GRAPH_FIXTURE);
  const changesBody = readFixture(CHANGES_FIXTURE);
  const prometheusBody = readFixture(PROMETHEUS_FIXTURE);

  const server = http.createServer((request, response) => {
    const pathname = new URL(request.url ?? "/", `http://${LOOPBACK_HOST}`).pathname;
    if (pathname === OTTI_GRAPH_PATH) {
      response.writeHead(HTTP_STATUS_OK, {
        [HEADER_CONTENT_TYPE]: CONTENT_TYPE_JSON,
        [HEADER_ETAG]: MOCK_ETAG,
      });
      response.end(graphBody);
      return;
    }
    if (pathname === OTTI_CHANGES_PATH) {
      response.writeHead(HTTP_STATUS_OK, {
        [HEADER_CONTENT_TYPE]: CONTENT_TYPE_JSON,
        [HEADER_ETAG]: MOCK_ETAG,
      });
      response.end(changesBody);
      return;
    }
    if (pathname === PROMETHEUS_QUERY_PATH) {
      response.writeHead(HTTP_STATUS_OK, {
        [HEADER_CONTENT_TYPE]: CONTENT_TYPE_JSON,
      });
      response.end(prometheusBody);
      return;
    }
    response.writeHead(HTTP_STATUS_NOT_FOUND);
    response.end();
  });

  return new Promise((resolve, reject) => {
    server.once("error", reject);
    server.listen(0, LOOPBACK_HOST, () => {
      const address = server.address();
      const port = typeof address === "object" && address ? address.port : 0;
      resolve({ server, baseUrl: `http://${LOOPBACK_HOST}:${port}` });
    });
  });
}

/** Polls /readyz and /api/status until the dashboard finishes its initial sync. */
async function waitForReady(baseUrl) {
  const deadline = Date.now() + READY_TIMEOUT_MS;
  while (Date.now() < deadline) {
    try {
      const ready = await fetch(`${baseUrl}${READYZ_PATH}`);
      if (ready.ok) {
        const statusResponse = await fetch(`${baseUrl}${API_STATUS_PATH}`);
        if (statusResponse.ok) {
          const payload = await statusResponse.json();
          if (Array.isArray(payload.hosts) && payload.hosts.length > 0) {
            return;
          }
        }
      }
    } catch {
      // Server is still starting.
    }
    await new Promise((resolve) => setTimeout(resolve, READY_POLL_MS));
  }
  throw new Error(`otti-dashboard did not populate status at ${baseUrl}${API_STATUS_PATH}`);
}

/** Verifies status view and Cytoscape graph view render cleanly in one color scheme. */
async function verifyDashboardScheme(browser, baseUrl, colorScheme) {
  const context = await browser.newContext({ colorScheme });
  const page = await context.newPage();
  const errors = [];
  page.on("pageerror", (error) => errors.push(`pageerror: ${error.message}`));
  page.on("console", (message) => {
    if (message.type() === "error") {
      errors.push(`console.error: ${message.text()}`);
    }
  });

  try {
    const response = await page.goto(baseUrl, { waitUntil: "networkidle" });
    assert.ok(response && response.ok(), `expected 200 for ${baseUrl}`);

    await page.waitForFunction(
      ({ selector, placeholder, hostText }) => {
        const node = document.querySelector(selector);
        if (!node) {
          return false;
        }
        const text = node.textContent ?? "";
        return !text.includes(placeholder) && text.includes(hostText);
      },
      {
        selector: STATUS_GROUPS_SELECTOR,
        placeholder: LOADING_PLACEHOLDER,
        hostText: EXPECTED_HOST_TEXT,
      },
      { timeout: VIEW_WAIT_MS }
    );

    await page.click(GRAPH_VIEW_BUTTON);
    await page.waitForSelector(`${GRAPH_VIEW_SELECTOR}:not([hidden])`, {
      timeout: VIEW_WAIT_MS,
    });
    await page.waitForSelector(CYTOSCAPE_CANVAS_SELECTOR, { timeout: VIEW_WAIT_MS });

    const canvasBox = await page.locator(CYTOSCAPE_CANVAS_SELECTOR).first().boundingBox();
    assert.ok(
      canvasBox && canvasBox.width > 0 && canvasBox.height > 0,
      `expected non-empty Cytoscape canvas in ${colorScheme} mode`
    );
    assert.deepEqual(errors, [], `unexpected browser errors in ${colorScheme} mode`);
  } finally {
    await context.close();
  }
}

/** Runs the full UI smoke test against a live otti-dashboard process. */
async function runSmoke() {
  const binaryPath = process.env.OTTI_DASHBOARD_BIN || DEFAULT_BINARY;
  assert.ok(fs.existsSync(binaryPath), `missing dashboard binary at ${binaryPath}`);

  const { server, baseUrl: mockUrl } = await startMockBackends();
  let child = null;
  let browser = null;
  let stderrLog = "";

  try {
    const listenPort = await allocateLoopbackPort();
    const dashboardUrl = `http://${LOOPBACK_HOST}:${listenPort}`;

    child = spawn(binaryPath, ["serve"], {
      env: {
        ...process.env,
        DASHBOARD_LISTEN: `${LOOPBACK_HOST}:${listenPort}`,
        DASHBOARD_OTTI_URL: mockUrl,
        DASHBOARD_OTTI_READ_TOKEN: MOCK_READ_TOKEN,
        DASHBOARD_PROMETHEUS_URL: mockUrl,
        DASHBOARD_GRAFANA_URL: mockUrl,
        DASHBOARD_REFRESH_SECONDS: FAST_REFRESH_SECONDS,
      },
      stdio: ["ignore", "pipe", "pipe"],
    });
    child.stderr.on("data", (chunk) => {
      stderrLog += chunk.toString();
    });

    await waitForReady(dashboardUrl);
    browser = await chromium.launch();
    for (const colorScheme of COLOR_SCHEMES) {
      await verifyDashboardScheme(browser, dashboardUrl, colorScheme);
    }
    console.log("UI smoke passed for color schemes:", COLOR_SCHEMES.join(", "));
  } catch (error) {
    console.error("otti-dashboard stderr:\n", stderrLog);
    throw error;
  } finally {
    if (browser) {
      await browser.close().catch(() => {});
    }
    if (child && !child.killed) {
      child.kill("SIGTERM");
    }
    await new Promise((resolve) => server.close(() => resolve()));
  }
}

await runSmoke();
