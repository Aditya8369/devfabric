"""Focused automated tests for the DevFabric FastAPI backend.

All tests run deterministically without external credentials or network access.
"""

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


def test_explain_rejects_unsupported_language():
    response = client.post(
        "/api/ai/explain",
        json={"code": "def x(): pass", "language": "ruby"},
    )
    assert response.status_code == 422
    data = response.json()
    assert "Unsupported language" in str(data["detail"])
    assert "ruby" in str(data["detail"]).lower()


def test_debug_rejects_unsupported_language():
    response = client.post(
        "/api/ai/debug",
        json={"code": "def x(): pass", "query": "debug", "language": "go"},
    )
    assert response.status_code == 422
    data = response.json()
    assert "Unsupported language" in str(data["detail"])


def test_generate_tests_rejects_unsupported_language():
    response = client.post(
        "/api/ai/generate-tests",
        json={"code": "def x(): pass", "language": "rust", "framework": "pytest"},
    )
    assert response.status_code == 422
    data = response.json()
    assert "Unsupported language" in str(data["detail"])


def test_generate_tests_rejects_unsupported_framework_for_python():
    response = client.post(
        "/api/ai/generate-tests",
        json={"code": "def x(): pass", "language": "python", "framework": "jest"},
    )
    assert response.status_code == 422
    data = response.json()
    assert "Unsupported framework" in str(data["detail"])
    assert "pytest" in str(data["detail"])


def test_generate_tests_rejects_unsupported_framework_for_javascript():
    response = client.post(
        "/api/ai/generate-tests",
        json={"code": "function x() {}", "language": "javascript", "framework": "pytest"},
    )
    assert response.status_code == 422
    data = response.json()
    assert "Unsupported framework" in str(data["detail"])
    assert "jest" in str(data["detail"])


def test_generate_tests_accepts_valid_combinations():
    # Python + pytest
    response = client.post(
        "/api/ai/generate-tests",
        json={"code": "def x(): pass", "language": "python", "framework": "pytest"},
    )
    assert response.status_code == 200

    # JavaScript + jest
    response = client.post(
        "/api/ai/generate-tests",
        json={"code": "function x() {}", "language": "javascript", "framework": "jest"},
    )
    assert response.status_code == 200

    # TypeScript + jest
    response = client.post(
        "/api/ai/generate-tests",
        json={"code": "function x() {}", "language": "typescript", "framework": "jest"},
    )
    assert response.status_code == 200


def test_explain_accepts_all_supported_languages():
    for lang in ["python", "javascript", "typescript"]:
        response = client.post(
            "/api/ai/explain",
            json={"code": "x = 1", "language": lang},
        )
        assert response.status_code == 200, f"Failed for language: {lang}"


def test_debug_accepts_all_supported_languages():
    for lang in ["python", "javascript", "typescript"]:
        response = client.post(
            "/api/ai/debug",
            json={"code": "x = 1", "query": "debug", "language": lang},
        )
        assert response.status_code == 200, f"Failed for language: {lang}"
