"""Focused automated tests for the DevFabric FastAPI backend.

All tests run deterministically without external credentials or network access.
"""

import httpx
from fastapi.testclient import TestClient

from app import app

client = TestClient(app)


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


def test_explain_provider_http_error_fallback_omits_sensitive_url(monkeypatch):
    monkeypatch.setenv("OPENAI_API_KEY", "sk-secret-test-key")
    monkeypatch.setenv("OPENAI_BASE_URL", "https://private.example.com/v1?token=leak")

    def fake_post(*args, **kwargs):
        request = httpx.Request("POST", "https://private.example.com/v1/chat/completions?token=leak")
        response = httpx.Response(401, request=request)
        raise httpx.HTTPStatusError("Client error", request=request, response=response)

    monkeypatch.setattr(httpx, "post", fake_post)

    response = client.post(
        "/api/ai/explain",
        json={"code": "def f():\n    return 1\n", "query": "explain", "language": "python"},
    )
    assert response.status_code == 200
    data = response.json()
    assert data["metadata"]["provider"] == "local-analyzer"
    assert data["metadata"]["fallback"] is True
    assert data["metadata"]["provider_error"] == "Provider returned HTTP 401 (Unauthorized)."
    assert "private.example.com" not in data["metadata"]["provider_error"]
    assert "leak" not in data["metadata"]["provider_error"]


def test_generate_tests_provider_timeout_fallback(monkeypatch):
    monkeypatch.setenv("OPENAI_API_KEY", "sk-secret-test-key")

    def fake_post(*args, **kwargs):
        raise httpx.ReadTimeout("timed out")

    monkeypatch.setattr(httpx, "post", fake_post)

    response = client.post(
        "/api/ai/generate-tests",
        json={"code": "def add(a, b):\n    return a + b\n", "language": "python", "framework": "pytest"},
    )
    assert response.status_code == 200
    data = response.json()
    assert data["metadata"]["provider"] == "local-analyzer"
    assert data["metadata"]["fallback"] is True
    assert data["metadata"]["provider_error"] == "Provider request timed out."


def test_explain_without_provider_has_no_fallback_metadata(monkeypatch):
    monkeypatch.delenv("OPENAI_API_KEY", raising=False)
    response = client.post(
        "/api/ai/explain",
        json={"code": "def f():\n    return 1\n", "query": "explain", "language": "python"},
    )
    assert response.status_code == 200
    data = response.json()
    assert data["metadata"]["provider"] == "local-analyzer"
    assert "fallback" not in data["metadata"]
    assert "provider_error" not in data["metadata"]


def test_explain_provider_empty_content_sets_fallback_metadata(monkeypatch):
    monkeypatch.setenv("OPENAI_API_KEY", "sk-secret-test-key")

    def fake_post(*args, **kwargs):
        request = httpx.Request("POST", "https://api.openai.com/v1/chat/completions")
        return httpx.Response(
            200,
            request=request,
            json={"choices": [{"message": {"content": "   "}}]},
        )

    monkeypatch.setattr(httpx, "post", fake_post)

    response = client.post(
        "/api/ai/explain",
        json={"code": "def f():\n    return 1\n", "query": "explain", "language": "python"},
    )
    assert response.status_code == 200
    data = response.json()
    assert data["metadata"]["provider"] == "local-analyzer"
    assert data["metadata"]["fallback"] is True
    assert data["metadata"]["provider_error"] == "Provider returned an empty response."


def test_explain_provider_http_error_ignores_custom_reason_phrase(monkeypatch):
    monkeypatch.setenv("OPENAI_API_KEY", "sk-secret-test-key")

    def fake_post(*args, **kwargs):
        request = httpx.Request("POST", "https://private.example.com/v1/chat/completions")
        response = httpx.Response(
            502,
            request=request,
            extensions={"reason_phrase": b"Leaky upstream detail https://internal.local"},
        )
        raise httpx.HTTPStatusError("Server error", request=request, response=response)

    monkeypatch.setattr(httpx, "post", fake_post)

    response = client.post(
        "/api/ai/explain",
        json={"code": "def f():\n    return 1\n", "query": "explain", "language": "python"},
    )
    assert response.status_code == 200
    data = response.json()
    assert data["metadata"]["provider"] == "local-analyzer"
    assert data["metadata"]["fallback"] is True
    assert data["metadata"]["provider_error"] == "Provider returned HTTP 502 (Bad Gateway)."
    assert "Leaky" not in data["metadata"]["provider_error"]
    assert "internal.local" not in data["metadata"]["provider_error"]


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
