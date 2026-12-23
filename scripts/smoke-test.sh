#!/usr/bin/env bash
# End-to-end smoke test: builds the server binary, starts it against a
# throwaway SQLite database on an ephemeral port, and drives the CRUD API over
# real HTTP (health probes, CRUD lifecycle, error envelope, OpenAPI, Swagger UI).
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."

if ! command -v python3 >/dev/null 2>&1; then
    echo "python3 is required to run the smoke test" >&2
    exit 1
fi

if [[ -z "${PORT:-}" ]]; then
    PORT="$(python3 -c 'import socket
s = socket.socket()
s.bind(("127.0.0.1", 0))
print(s.getsockname()[1])
s.close()')"
fi

cargo build --locked --bin example-api

TMP_DIR="$(mktemp -d)"
BIND_ADDR="127.0.0.1:${PORT}" \
DATABASE_URL="sqlite://${TMP_DIR}/smoke.db" \
RUST_LOG="warn" \
    ./target/debug/example-api &
SERVER_PID=$!

cleanup() {
    kill "${SERVER_PID}" 2>/dev/null || true
    wait "${SERVER_PID}" 2>/dev/null || true
    rm -rf "${TMP_DIR}"
}
trap cleanup EXIT

python3 - "${PORT}" <<'PY'
import json
import sys
import time
import urllib.error
import urllib.request

port = int(sys.argv[1])
base = f"http://127.0.0.1:{port}"


def decode(raw, headers):
    if not raw:
        return None
    if "json" in headers.get("content-type", "").lower():
        return json.loads(raw)
    return raw.decode("utf-8", "replace")


def call(method, path, payload=None, raw_body=None, content_type="application/json", extra_headers=None):
    data = None
    headers = dict(extra_headers or {})
    if payload is not None:
        data = json.dumps(payload).encode("utf-8")
        headers["Content-Type"] = content_type
    elif raw_body is not None:
        data = raw_body.encode("utf-8")
        headers["Content-Type"] = content_type
    request = urllib.request.Request(base + path, data=data, headers=headers, method=method)
    try:
        with urllib.request.urlopen(request, timeout=5) as response:
            response_headers = {k.lower(): v for k, v in response.headers.items()}
            return response.status, response_headers, decode(response.read(), response_headers)
    except urllib.error.HTTPError as error:
        response_headers = {k.lower(): v for k, v in error.headers.items()}
        return error.code, response_headers, decode(error.read(), response_headers)


def expect(condition, message):
    if not condition:
        raise AssertionError(message)


# Wait for the server to accept connections.
deadline = time.time() + 15
while True:
    try:
        status, _, body = call("GET", "/health")
        if status == 200:
            break
    except (urllib.error.URLError, ConnectionError, TimeoutError):
        pass
    if time.time() > deadline:
        raise SystemExit("server did not become healthy in time")
    time.sleep(0.1)

expect(status == 200 and body == {"status": "ok"}, f"liveness probe: {status} {body}")
status, _, body = call("GET", "/ready")
expect(status == 200 and body == {"status": "ready"}, f"readiness probe: {status} {body}")

# Create
status, headers, created = call(
    "POST",
    "/api/v1/todos",
    {"title": "  Smoke test  ", "description": "created by scripts/smoke-test.sh"},
)
expect(status == 201, f"create status: {status} {created}")
expect(created["title"] == "Smoke test", f"title was not trimmed: {created}")
expect(created["completed"] is False, f"new todo must be incomplete: {created}")
expect(created["version"] == 1, f"new todo must start at version 1: {created}")
expect(headers.get("etag") == '"1"', f"create ETag: {headers.get('etag')}")
todo_id = created["id"]
etag1 = headers["etag"]
expect(
    headers.get("location") == f"/api/v1/todos/{todo_id}",
    f"Location header: {headers.get('location')}",
)
expect(bool(headers.get("x-request-id")), "missing x-request-id header")

# Read and list
status, _, fetched = call("GET", f"/api/v1/todos/{todo_id}")
expect(status == 200 and fetched == created, f"get after create: {status} {fetched}")
status, _, page = call("GET", "/api/v1/todos?limit=10&offset=0")
expect(
    status == 200 and page["total"] == 1 and page["items"][0]["id"] == todo_id,
    f"list: {status} {page}",
)

# Update (PATCH): requires If-Match; changes title/completed and clears description
status, headers, updated = call(
    "PATCH",
    f"/api/v1/todos/{todo_id}",
    {"title": "Smoke test updated", "completed": True, "description": ""},
    extra_headers={"If-Match": etag1},
)
expect(status == 200, f"update status: {status} {updated}")
expect(
    updated["title"] == "Smoke test updated" and updated["completed"] is True,
    f"update body: {updated}",
)
expect(updated["description"] is None, f"blank description must clear it: {updated}")
expect(updated["version"] == 2, f"update must bump version: {updated}")
expect(headers.get("etag") == '"2"', f"update ETag: {headers.get('etag')}")
etag2 = headers["etag"]

# Missing and stale If-Match preconditions
status, _, missing_if_match = call(
    "PATCH", f"/api/v1/todos/{todo_id}", {"completed": False}
)
expect(
    status == 428 and missing_if_match["error"]["code"] == "precondition_required",
    f"missing If-Match: {status} {missing_if_match}",
)
status, _, stale = call(
    "PATCH",
    f"/api/v1/todos/{todo_id}",
    {"completed": False},
    extra_headers={"If-Match": etag1},
)
expect(
    status == 412 and stale["error"]["code"] == "precondition_failed",
    f"stale If-Match: {status} {stale}",
)

# Validation error envelope
status, _, invalid = call(
    "PATCH",
    f"/api/v1/todos/{todo_id}",
    {"title": "   "},
    extra_headers={"If-Match": etag2},
)
expect(
    status == 400 and invalid["error"]["code"] == "validation_error",
    f"validation error: {status} {invalid}",
)

# Malformed JSON error envelope
status, _, malformed = call("POST", "/api/v1/todos", raw_body="{ not valid json")
expect(
    status == 400 and malformed["error"]["code"] == "invalid_json",
    f"malformed JSON: {status} {malformed}",
)

# Unknown id, unknown route and wrong method
status, _, missing = call("GET", "/api/v1/todos/6f1c9d6e-3a1f-4d1e-9a5e-2b6c1d0e7f11")
expect(
    status == 404 and missing["error"]["code"] == "not_found",
    f"unknown id: {status} {missing}",
)
status, _, unknown_route = call("GET", "/does-not-exist")
expect(
    status == 404 and unknown_route["error"]["code"] == "route_not_found",
    f"unknown route: {status} {unknown_route}",
)
status, _, wrong_method = call("PUT", "/api/v1/todos")
expect(
    status == 405 and wrong_method["error"]["code"] == "method_not_allowed",
    f"wrong method: {status} {wrong_method}",
)

# OpenAPI document and Swagger UI
status, _, spec = call("GET", "/api-docs/openapi.json")
expect(status == 200 and "/api/v1/todos" in spec.get("paths", {}), f"OpenAPI document: {status}")
todo_props = spec["components"]["schemas"]["TodoResponse"]["properties"]
expect(todo_props["id"].get("format") == "uuid", f"OpenAPI id format: {todo_props['id']}")
expect(todo_props["version"].get("type") == "integer", f"OpenAPI version: {todo_props['version']}")
expect(
    todo_props["created_at"].get("format") == "date-time",
    f"OpenAPI timestamp format: {todo_props['created_at']}",
)
expect(
    "412" in spec["paths"]["/api/v1/todos/{id}"]["patch"]["responses"],
    "OpenAPI must document 412 preconditions",
)
status, _, _ = call("GET", "/swagger-ui/")
expect(status == 200, f"Swagger UI: {status}")

# Delete requires the current ETag; stale version is rejected, current succeeds
status, _, stale_delete = call(
    "DELETE", f"/api/v1/todos/{todo_id}", extra_headers={"If-Match": etag1}
)
expect(
    status == 412 and stale_delete["error"]["code"] == "precondition_failed",
    f"stale delete: {status} {stale_delete}",
)
status, _, deleted = call(
    "DELETE", f"/api/v1/todos/{todo_id}", extra_headers={"If-Match": etag2}
)
expect(status == 204 and deleted is None, f"delete: {status} {deleted}")
status, _, gone = call("GET", f"/api/v1/todos/{todo_id}")
expect(
    status == 404 and gone["error"]["code"] == "not_found",
    f"get after delete: {status} {gone}",
)

print("smoke test passed: health, readiness, CRUD, errors, OpenAPI and Swagger UI verified")
PY
