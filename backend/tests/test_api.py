"""Focused automated tests for the DevFabric FastAPI backend.

All tests run deterministically without external credentials or network access.
"""

import httpx
from fastapi.testclient import TestClient

from app import app
from unittest.mock import patch

client = TestClient(app)


def test_explain_returns_complete_provider_revision():
    report = "Summary of the change.\n\n```python\ndef f():\n    return 2\n```"
    with patch("app._call_llm_provider", return_value=(report, None)):
        response = client.post("/api/ai/explain", json={"code": "def f():\n    return 1"})
    assert response.status_code == 200
    assert response.json()["revised_code"] == "def f():\n    return 2"
    assert "```" not in response.json()["analysis"]


def test_local_explanation_has_no_invented_revision():
    with patch("app._call_llm_provider", return_value=(None, None)):
        response = client.post("/api/ai/explain", json={"code": "x = 1"})
    assert response.status_code == 200
    assert response.json()["revised_code"] is None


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


def test_explain_java_code_locally():
    code = (
        'import java.util.List;\n'
        'public class Greeter {\n'
        '    public static String greet(String name) {\n'
        '        if (name == "admin") {\n'
        '            System.out.println("hi");\n'
        '        }\n'
        '        return name;\n'
        '    }\n'
        '}\n'
    )
    response = client.post(
        "/api/ai/explain",
        json={"code": code, "query": "explain", "language": "java"},
    )
    assert response.status_code == 200
    data = response.json()
    assert "Local Java Analyzer" in data["analysis"]
    assert "Greeter" in data["analysis"]
    assert "greet()" in data["analysis"]


def test_generate_tests_and_debug_java():
    code = (
        'public class Calculator {\n'
        '    public int add(int a, int b) { return a + b; }\n'
        '}\n'
    )
    gen_res = client.post(
        "/api/ai/generate-tests",
        json={"code": code, "language": "java", "framework": "junit"},
    )
    assert gen_res.status_code == 200
    gen_data = gen_res.json()
    assert gen_data["count"] == 1
    assert "@Test" in gen_data["tests"][0]
    assert "add_happyPath" in gen_data["tests"][0]

    dbg_res = client.post(
        "/api/ai/debug",
        json={
            "code": 'if (name == "admin") { System.out.println(name); }',
            "query": "debug",
            "language": "java",
        },
    )
    assert dbg_res.status_code == 200
    dbg_data = dbg_res.json()
    assert dbg_data["count"] >= 2


def test_explain_generate_tests_and_debug_cpp():
    code = (
        "#include <iostream>\n"
        "using namespace std;\n"
        "int* makeBuffer(const char* src) {\n"
        "    char dst[16];\n"
        "    strcpy(dst, src);\n"
        "    return new int[4];\n"
        "}\n"
    )
    exp_res = client.post(
        "/api/ai/explain",
        json={"code": code, "query": "explain", "language": "cpp"},
    )
    assert exp_res.status_code == 200
    assert "Local C++ Analyzer" in exp_res.json()["analysis"]
    assert "makeBuffer()" in exp_res.json()["analysis"]

    gen_res = client.post(
        "/api/ai/generate-tests",
        json={"code": code, "language": "cpp", "framework": "googletest"},
    )
    assert gen_res.status_code == 200
    assert "TEST(MakeBufferTest, HappyPath)" in gen_res.json()["tests"][0]

    dbg_res = client.post(
        "/api/ai/debug",
        json={"code": code, "query": "debug", "language": "cpp"},
    )
    assert dbg_res.status_code == 200
    assert dbg_res.json()["count"] >= 3


def test_explain_generate_tests_and_debug_go():
    code = (
        'package main\n'
        'import "fmt"\n'
        'type Server struct { Port int }\n'
        'func startServer(raw string) int {\n'
        '    n, _ := fmt.Println(raw)\n'
        '    if n == 0 { panic("failed") }\n'
        '    return n\n'
        '}\n'
    )
    exp_res = client.post(
        "/api/ai/explain",
        json={"code": code, "query": "explain", "language": "go"},
    )
    assert exp_res.status_code == 200
    exp_data = exp_res.json()
    assert "Local Go Analyzer" in exp_data["analysis"]
    assert "Server" in exp_data["analysis"]
    assert "startServer()" in exp_data["analysis"]

    gen_res = client.post(
        "/api/ai/generate-tests",
        json={"code": code, "language": "go", "framework": "testing"},
    )
    assert gen_res.status_code == 200
    assert "func TestStartServer(t *testing.T)" in gen_res.json()["tests"][0]

    dbg_res = client.post(
        "/api/ai/debug",
        json={"code": code, "query": "debug", "language": "go"},
    )
    assert dbg_res.status_code == 200
    assert dbg_res.json()["count"] >= 3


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
    assert data["metadata"]["provider_error"] == "Provider rejected the credentials. (HTTP 401)"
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
    assert data["metadata"]["provider_error"] == "Provider returned an invalid response."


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
    assert data["metadata"]["provider_error"] == "Provider returned an unsuccessful response. (HTTP 502)"
    assert "Leaky" not in data["metadata"]["provider_error"]
    assert "internal.local" not in data["metadata"]["provider_error"]
def test_debug_can_disable_selected_python_rules():
    code = (
        "def bad(items=[]):\n"
        "    print(items)\n"
        "    if items == None:\n"
        "        return 1\n"
        "    return 0\n"
    )
    response = client.post(
        "/api/ai/debug",
        json={
            "code": code,
            "query": "debug",
            "language": "python",
            "disabled_rules": [" Print-Call ", "print-call", "none-comparison"],
        },
    )
    assert response.status_code == 200
    data = response.json()
    rules = {item["rule"] for item in data["details"]}
    assert "mutable-default" in rules
    assert "print-call" not in rules
    assert "none-comparison" not in rules
    assert data["metadata"]["disabled_rules"] == ["print-call", "none-comparison"]


def test_debug_can_disable_selected_javascript_rules():
    code = "if (x == 1) { console.log('hi'); eval('1+1'); }"
    response = client.post(
        "/api/ai/debug",
        json={
            "code": code,
            "query": "debug",
            "language": "javascript",
            "disabled_rules": ["console-log", "loose-equality"],
        },
    )
    assert response.status_code == 200
    data = response.json()
    rules = [item["rule"] for item in data["details"]]
    assert rules == ["eval-exec"]


def test_explain_can_disable_selected_suggestion_rules():
    code = "def greet(name):\n    print(name)\n"
    response = client.post(
        "/api/ai/explain",
        json={
            "code": code,
            "query": "explain",
            "language": "python",
            "disabled_rules": [
                "missing-type-hints",
                "missing-docstrings",
                "missing-error-handling",
                "print-call",
            ],
        },
    )
    assert response.status_code == 200
    data = response.json()
    assert data["suggestions"] == [
        "Structure looks clean! Consider adding unit tests covering edge cases."
    ]
    assert data["metadata"]["disabled_rules"] == [
        "missing-type-hints",
        "missing-docstrings",
        "missing-error-handling",
        "print-call",
    ]


def test_rejects_unknown_local_analysis_rule():
    response = client.post(
        "/api/ai/debug",
        json={
            "code": "x = 1",
            "query": "debug",
            "language": "python",
            "disabled_rules": ["non-existent-rule"],
        },
    )
    assert response.status_code == 422
    detail_text = str(response.json()["detail"])
    assert "non-existent-rule" in detail_text
    assert "Supported rules:" in detail_text


def test_rejects_empty_local_analysis_rule():
    response = client.post(
        "/api/ai/explain",
        json={
            "code": "x = 1",
            "query": "explain",
            "language": "python",
            "disabled_rules": ["   "],
        },
    )
    assert response.status_code == 422


def test_generate_tests_for_javascript_exported_arrow_functions():
    code = """
export const syncAdd = (a, b) => a + b;
export const asyncFetch = async (id) => await getItem(id);
export let doubleValue = x => x * 2;
exports.cjsSync = (x) => x + 1;
module.exports.cjsAsync = async id => await load(id);
export function declaredFn(name) { return name; }
"""
    response = client.post(
        "/api/ai/generate-tests",
        json={"code": code, "language": "javascript", "framework": "jest"},
    )
    assert response.status_code == 200
    data = response.json()
    joined = "\n".join(data["tests"])
    assert data["count"] == 6
    for target in ("syncAdd", "asyncFetch", "doubleValue", "cjsSync", "cjsAsync", "declaredFn"):
        assert f"describe('{target}'" in joined


def test_generate_tests_for_typescript_exported_arrow_functions():
    code = """
export const formatPrice = (amount: number, currency = 'USD'): string => `${currency} ${amount}`;
export const fetchUser = async <T>(id: string): Promise<T> => {
    return await client.get<T>(id);
};
export const typedFn: (x: number) => number = (x) => x * 3;
"""
    response = client.post(
        "/api/ai/generate-tests",
        json={"code": code, "language": "typescript", "framework": "vitest"},
    )
    assert response.status_code == 200
    data = response.json()
    joined = "\n".join(data["tests"])
    assert data["count"] == 3
    for target in ("formatPrice", "fetchUser", "typedFn"):
        assert f"describe('{target}'" in joined


def test_generate_tests_ignores_unrelated_js_identifiers():
    code = """
// export const commentedOut = () => 1;
const fakeInString = "export const fakeFn = () => 2;";
const total = (1 + 2) * 3;
const doubled = items.map(x => x * 2);
export const CONFIG = { timeout: 1000 };
export const { a, b } = CONFIG;
export { total };
export const validTarget = (x) => x + 1;
"""
    response = client.post(
        "/api/ai/generate-tests",
        json={"code": code, "language": "javascript", "framework": "jest"},
    )
    assert response.status_code == 200
    data = response.json()
    assert data["count"] == 1
    assert "describe('validTarget'" in data["tests"][0]
    for non_target in ("commentedOut", "fakeInString", "fakeFn", "total", "doubled", "CONFIG", "items", "x"):
        assert f"describe('{non_target}'" not in data["tests"][0]


def test_capabilities_endpoint_matches_validation_and_routes():
    response = client.get("/api/ai/capabilities")
    assert response.status_code == 200
    data = response.json()

    assert data["languages"] == ["python", "javascript", "typescript", "java", "cpp", "go"]
    assert set(data["test_frameworks"].keys()) == set(data["languages"])
    assert data["max_code_length"] > 0

    operation_ids = {op["id"] for op in data["operations"]}
    assert operation_ids == {"explain", "generate-tests", "debug", "analyze-project"}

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


def test_generate_tests_handles_multiline_ts_unicode_class_boundary_and_newlines():
    import time

    code = """
class EmptyClass {}
export const afterClass = () => 1;
export const multilineReturn = (x: number):
number => x;
const multilineVarType:
(x: number) => number = x => x;
export function 加(a, b) { return a + b; }
export const π = (x) => x;
"""
    response = client.post(
        "/api/ai/generate-tests",
        json={"code": code, "language": "typescript", "framework": "vitest"},
    )
    assert response.status_code == 200
    joined = "\n".join(response.json()["tests"])
    for target in ("afterClass", "multilineReturn", "multilineVarType", "加", "π"):
        assert f"describe('{target}'" in joined

    newline_heavy = "/*" + "\n" * 8000 + "*/\nconsole.log(1);"
    start = time.monotonic()
    perf_res = client.post(
        "/api/ai/generate-tests",
        json={"code": newline_heavy, "language": "javascript", "framework": "jest"},
    )
    elapsed = time.monotonic() - start
    assert perf_res.status_code == 200
    assert elapsed < 1.0


def test_generate_tests_handles_grouped_arrows_regex_quotes_and_unfinished_annotations():
    import time

    code = """
export const grouped = ((x) => x);
export const
splitDecl = () => 1;
const quote = /'/;
function afterRegex() { return 1; }
"""
    response = client.post(
        "/api/ai/generate-tests",
        json={"code": code, "language": "javascript", "framework": "jest"},
    )
    assert response.status_code == 200
    joined = "\n".join(response.json()["tests"])
    for target in ("grouped", "splitDecl", "afterRegex"):
        assert f"describe('{target}'" in joined

    for bad_input in ("const a:\n" * 1000, "const a = (): T\n" * 1000):
        start = time.monotonic()
        res = client.post(
            "/api/ai/generate-tests",
            json={"code": bad_input, "language": "typescript", "framework": "vitest"},
        )
        assert res.status_code == 200
        assert (time.monotonic() - start) < 1.0


def test_generate_tests_handles_nested_parens_constraints_nested_decls_and_division():
    import time

    code = """
export const result = ((x) => x)(1);
export const comma = ((x) => x, 123);
export const withConstraint = <T extends (a: number) => void>(x: T) => x;
export const withNestedDefault = (x = (() => { const y = 1; return y; })()) => x;
const of = 10; const ratio = of / 2; const objRatio = {} / 2; export const real = () => 1;
"""
    response = client.post(
        "/api/ai/generate-tests",
        json={"code": code, "language": "typescript", "framework": "vitest"},
    )
    assert response.status_code == 200
    joined = "\n".join(response.json()["tests"])
    for target in ("withConstraint", "withNestedDefault", "real"):
        assert f"describe('{target}'" in joined
    for non_target in ("result", "comma", "ratio", "objRatio"):
        assert f"describe('{non_target}'" not in joined

    nested_parens = "const f = " + "(" * 8000 + "x" + ")" * 8000 + ";"
    start = time.monotonic()
    perf_res = client.post(
        "/api/ai/generate-tests",
        json={"code": nested_parens, "language": "javascript", "framework": "jest"},
    )
    assert perf_res.status_code == 200
    assert (time.monotonic() - start) < 1.0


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
