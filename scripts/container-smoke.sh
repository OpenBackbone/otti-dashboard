#!/usr/bin/env bash
set -euo pipefail

# Smoke-tests the built otti-dashboard container image passed as $1.
image="$1"

docker run --rm "$image" --help >/dev/null

container_id="$(docker run -d \
  -e DASHBOARD_OTTI_URL=http://127.0.0.1:18080 \
  -e DASHBOARD_OTTI_READ_TOKEN=smoke-read-token \
  -e DASHBOARD_PROMETHEUS_URL=http://127.0.0.1:19090 \
  -e DASHBOARD_GRAFANA_URL=http://127.0.0.1:13000 \
  -e DASHBOARD_LISTEN=127.0.0.1:8099 \
  "$image" serve)"
cleanup() {
  docker rm -f "$container_id" >/dev/null 2>&1 || true
}
trap cleanup EXIT

for _ in $(seq 1 30); do
  if docker exec "$container_id" /usr/local/bin/otti-dashboard healthcheck /healthz >/dev/null 2>&1; then
    exit 0
  fi
  sleep 0.5
done

echo "error: otti-dashboard container failed /healthz within timeout" >&2
docker logs "$container_id" >&2 || true
exit 1
