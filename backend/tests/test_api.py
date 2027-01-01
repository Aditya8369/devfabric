"""Focused automated tests for the DevFabric FastAPI backend.

All tests run deterministically without external credentials or network access.
"""

import logging
from concurrent.futures import ThreadPoolExecutor
from threading import Barrier
from uuid import UUID

import pytest
from fastapi.testclient import TestClient

from app import app

client = TestClient(app)


@pytest.mark.parametrize(
    "method, path, body, status",
    [
        ("GET", "/api/health", None, 200),
        ("POST", "/api/ai/explain", {"code": " "}, 422),
        ("GET", "/missing", None, 404),
    ],
)
def test_request_id_on_api_responses(method, path, body, status):
    response = client.request(
        method, path, json=body,
        headers={"Origin": "https://example.org", "X-Request-ID": "client-value"},
    )
    assert response.status_code == status
    assert UUID(response.headers["X-Request-ID"]).version == 4
    assert "X-Request-ID" in response.headers["access-control-expose-headers"]


def test_handled_error_logs_response_id_without_source(monkeypatch, caplog):
    def fail_analysis(**kwargs):
        raise RuntimeError("test failure")

    monkeypatch.setattr("app.analyze_snippet", fail_analysis)
    with caplog.at_level(logging.INFO):
        response = client.post("/api/ai/explain?private=value", json={"code": "secret_code()"})

    assert response.status_code == 500
    assert response.json() == {"detail": "Analysis failed: test failure"}
    request_id = response.headers["X-Request-ID"]
    assert UUID(request_id).version == 4
    assert f"request_id={request_id} POST /api/ai/explain 500" in caplog.messages
    assert "secret_code" not in caplog.text


def test_uncaught_error_exposes_and_logs_request_id(monkeypatch, caplog):
    def fail_capabilities(**kwargs):
        raise RuntimeError("private error details")

    monkeypatch.setattr("app.CapabilitiesResponse", fail_capabilities)
    with TestClient(app, raise_server_exceptions=False) as browser, caplog.at_level(logging.INFO):
        response = browser.get("/api/ai/capabilities", headers={"Origin": "https://example.org"})

    assert response.status_code == 500
    assert response.text == "Internal Server Error"
    assert response.headers["content-type"].startswith("text/plain")
    request_id = response.headers["X-Request-ID"]
    assert UUID(request_id).version == 4
    assert response.headers["access-control-allow-origin"] in ("*", "https://example.org")
    assert "X-Request-ID" in response.headers["access-control-expose-headers"]
    assert f"request_id={request_id} GET /api/ai/capabilities 500 error=RuntimeError" in caplog.messages
    assert "private error details" not in caplog.text


def test_cors_preflight_keeps_request_id():
    response = client.options(
        "/api/ai/explain",
        headers={"Origin": "https://example.org", "Access-Control-Request-Method": "POST"},
    )
    assert response.status_code == 200
    assert UUID(response.headers["X-Request-ID"]).version == 4


def test_concurrent_requests_have_distinct_ids(monkeypatch):
    # Hold both requests inside the endpoint until their IDs have been assigned.
    barrier = Barrier(2, timeout=5)

    def analyze(**kwargs):
        barrier.wait()
        return "ok", [], {}

    monkeypatch.setattr("app.analyze_snippet", analyze)
    with ThreadPoolExecutor(max_workers=2) as pool:
        requests = [pool.submit(client.post, "/api/ai/explain", json={"code": "pass"}) for _ in range(2)]
        responses = [request.result() for request in requests]

    assert all(response.status_code == 200 for response in responses)
    assert len({response.headers["X-Request-ID"] for response in responses}) == 2


def test_root_endpoint():
    response = client.get("/")
    assert response.status_code == 200
    data = response.json()
    assert data["status"] == "running"
    assert "endpoints" in data
    assert "program" not in data


def test_health_endpoint():
    response = client.get("/api/health")
    assert response.status_code == 200
    data = response.json()
    assert data["status"] == "healthy"
    assert "timestamp" in data


def test_explain_python_code_locally():
    code = '''
def add(a, b):
    """Add two numbers."""
    return a + b
'''
    response = client.post(
        "/api/ai/explain",
        json={"code": code, "query": "explain", "context": "unit test", "language": "python"},
    )
    assert response.status_code == 200
    data = response.json()
    assert "add" in data["analysis"]
    assert data["metadata"]["provider"] == "local-analyzer"
    assert isinstance(data["suggestions"], list)
    assert len(data["suggestions"]) > 0


def test_explain_rejects_empty_code():
    response = client.post(
        "/api/ai/explain",
        json={"code": "   ", "query": "explain"},
    )
    assert response.status_code == 422


def test_generate_tests_for_python_function():
    code = "def multiply(x, y):\n    return x * y\n"
    response = client.post(
        "/api/ai/generate-tests",
        json={"code": code, "language": "python", "framework": "pytest"},
    )
    assert response.status_code == 200
    data = response.json()
    assert data["count"] == 1
    assert "test_multiply_happy_path" in data["tests"][0]
    assert "test_multiply_edge_case" in data["tests"][0]


def test_debug_detects_syntax_error():
    code = "def broken(:\n    return 1\n"
    response = client.post(
        "/api/ai/debug",
        json={"code": code, "query": "debug", "language": "python"},
    )
    assert response.status_code == 200
    data = response.json()
    assert data["count"] >= 1
    assert any(item["severity"] == "error" for item in data["details"])


def test_debug_detects_common_python_pitfalls():
    code = (
        "def bad(items=[]):\n"
        "    try:\n"
        "        return eval(items[0])\n"
        "    except:\n"
        "        pass\n"
    )
    response = client.post(
        "/api/ai/debug",
        json={"code": code, "query": "debug", "language": "python"},
    )
    assert response.status_code == 200
    data = response.json()
    messages = " ".join(data["issues"])
    assert "Mutable default" in messages
    assert "eval()" in messages
    assert "Bare `except:`" in messages


def test_debug_javascript_loose_equality():
    code = "if (x == 1) { console.log('hi'); }"
    response = client.post(
        "/api/ai/debug",
        json={"code": code, "query": "debug", "language": "javascript"},
    )
    assert response.status_code == 200
    data = response.json()
    assert data["count"] >= 2


def test_capabilities_endpoint_matches_validation_and_routes():
    response = client.get("/api/ai/capabilities")
    assert response.status_code == 200
    data = response.json()

    assert data["languages"] == ["python", "javascript", "typescript"]
    assert set(data["test_frameworks"].keys()) == set(data["languages"])
    assert data["max_code_length"] > 0

    operation_ids = {op["id"] for op in data["operations"]}
    assert operation_ids == {"explain", "generate-tests", "debug"}

    root_endpoints = client.get("/").json()["endpoints"]
    assert root_endpoints["capabilities"] == "/api/ai/capabilities"
    for op in data["operations"]:
        assert op["method"] == "POST"
        assert op["endpoint"] in root_endpoints.values()


def test_validation_accepts_all_reported_capabilities():
    caps = client.get("/api/ai/capabilities").json()
    sample_code = "def ok():\n    return 1\n"

    for lang in caps["languages"]:
        explain_res = client.post(
            "/api/ai/explain",
            json={"code": sample_code, "language": lang},
        )
        assert explain_res.status_code == 200

        for framework in caps["test_frameworks"][lang]:
            test_res = client.post(
                "/api/ai/generate-tests",
                json={"code": sample_code, "language": lang, "framework": framework},
            )
            assert test_res.status_code == 200
            assert test_res.json()["framework"] == framework


def test_validation_rejects_unsupported_language_and_framework():
    bad_lang = client.post(
        "/api/ai/explain",
        json={"code": "print(1)", "language": "ruby"},
    )
    assert bad_lang.status_code == 422

    bad_framework = client.post(
        "/api/ai/generate-tests",
        json={"code": "def f(): return 1", "language": "python", "framework": "jest"},
    )
    assert bad_framework.status_code == 422


def test_generate_tests_defaults_framework_by_language():
    res = client.post(
        "/api/ai/generate-tests",
        json={"code": "function add(a, b) { return a + b; }", "language": "javascript"},
    )
    assert res.status_code == 200
    assert res.json()["framework"] == "jest"


def test_generate_tests_unittest_emits_testcase_and_isolated_async():
    code = (
        "def sync_fn(x):\n"
        "    return x\n\n"
        "async def async_fn(y):\n"
        "    return y\n\n"
        "class WidgetBox:\n"
        "    pass\n\n"
        "def widget_box():\n"
        "    return None\n"
    )
    res = client.post(
        "/api/ai/generate-tests",
        json={"code": code, "language": "python", "framework": "unittest"},
    )
    assert res.status_code == 200
    data = res.json()
    assert data["count"] == 4
    sync_stub, async_stub, class_stub, fn_stub = data["tests"]

    assert "class TestSyncFn(unittest.TestCase):" in sync_stub
    assert "self.assertTrue(True)" in sync_stub
    assert "class TestAsyncFn(unittest.IsolatedAsyncioTestCase):" in async_stub
    assert "async def test_async_fn_happy_path(self):" in async_stub
    assert "class TestWidgetBox(unittest.TestCase):" in class_stub
    assert "class TestWidgetBox_2(unittest.TestCase):" in fn_stub


def test_generate_tests_mocha_uses_node_assert():
    res = client.post(
        "/api/ai/generate-tests",
        json={
            "code": (
                "export function sum(a, b) { return a + b; }\n"
                "export function diff(a, b) { return a - b; }\n"
            ),
            "language": "javascript",
            "framework": "mocha",
        },
    )
    assert res.status_code == 200
    tests = res.json()["tests"]
    assert len(tests) == 2
    assert tests[0].count("import assert from 'node:assert/strict';") == 1
    assert "import assert" not in tests[1]
    assert "assert.ok(true);" in tests[0]
    assert "assert.ok(true);" in tests[1]
    assert "expect(" not in "\n".join(tests)
