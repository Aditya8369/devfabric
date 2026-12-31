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


def test_explain_typescript_constructs_and_generics():
    code = '''
import type { User } from "./models";

export interface Repository<T extends { id: string }> {
  findById(id: string): Promise<T | null>;
}

export type Result<T, E = Error> = { ok: true; value: T } | { ok: false; error: E };

export enum Role {
  Admin = "ADMIN",
  User = "USER",
}

export class UserService<T extends User> {
  async findById(id: string): Promise<T | null> {
    return null;
  }
}

export const formatUser = <T extends User>(user: T): string => {
  return user.id;
};

export function createTask<T>(title: string, meta?: T): { title: string; meta?: T } {
  return { title, meta };
}
'''
    response = client.post(
        "/api/ai/explain",
        json={"code": code, "query": "explain", "language": "typescript"},
    )
    assert response.status_code == 200
    data = response.json()
    analysis = data["analysis"]
    assert "Local TypeScript AST Analyzer" in analysis
    assert "Interfaces: 1" in analysis
    assert "Type aliases: 1" in analysis
    assert "Enums: 1" in analysis
    assert "Classes: 1" in analysis
    assert "Functions: 2" in analysis
    assert "interface Repository<T extends { id: string }>" in analysis
    assert "type Result<T, E = Error>" in analysis
    assert "class UserService<T extends User>" in analysis
    assert "formatUser<T extends User>(user)" in analysis
    assert "createTask<T>(title, meta)" in analysis
    assert "Asynchronous code (`async`/`await`) detected." in analysis


def test_generate_tests_for_typescript_ignores_type_only_declarations():
    code = '''
export interface Config {
  retries: number;
}

export type Handler<T> = (input: T) => Promise<void>;

export const fetchItem = async <T>(id: string): Promise<T | null> => {
  return null;
};

export class Queue<T> {
  push(item: T): void {}
}
'''
    response = client.post(
        "/api/ai/generate-tests",
        json={"code": code, "language": "typescript", "framework": "jest"},
    )
    assert response.status_code == 200
    data = response.json()
    joined = "\n".join(data["tests"])
    assert "describe('fetchItem'" in joined
    assert "async () =>" in joined
    assert "describe('Queue'" in joined
    assert "describe('Config'" not in joined
    assert "describe('Handler'" not in joined


def test_debug_typescript_ignores_comments_and_strings_and_flags_real_issues():
    code = '''
// if (x == 1) { eval("noop"); console.log("comment"); }
const hint = "x == 1 and eval('bad') and console.log('str')";

export function check(value: any): boolean {
  try {
    if (value == null) {
      console.log("missing");
      return false;
    }
  } catch (err) {}
  return true;
}
'''
    response = client.post(
        "/api/ai/debug",
        json={"code": code, "query": "debug", "language": "typescript"},
    )
    assert response.status_code == 200
    data = response.json()
    messages = " ".join(data["issues"])
    assert "Explicit `any` type" in messages
    assert "Loose equality `==`" in messages
    assert "Found `console.log()` statement." in messages
    assert "Empty `catch` block" in messages
    assert "eval()" not in messages


def test_typescript_reports_parser_errors_for_invalid_programs():
    invalid_code = '''
export interface User {
  name: ;
}

export function broken<T extends >(x: T): T {
  return x
'''
    explain_resp = client.post(
        "/api/ai/explain",
        json={"code": invalid_code, "query": "explain", "language": "typescript"},
    )
    assert explain_resp.status_code == 200
    assert "Syntax Error Detected" in explain_resp.json()["analysis"]

    debug_resp = client.post(
        "/api/ai/debug",
        json={"code": invalid_code, "query": "debug", "language": "typescript"},
    )
    assert debug_resp.status_code == 200
    debug_data = debug_resp.json()
    assert debug_data["count"] >= 1
    assert any(item["severity"] == "error" and item["line"] is not None for item in debug_data["details"])

    tests_resp = client.post(
        "/api/ai/generate-tests",
        json={"code": invalid_code, "language": "typescript", "framework": "jest"},
    )
    assert tests_resp.status_code == 200
    assert "Cannot parse TypeScript code due to syntax error" in tests_resp.json()["tests"][0]
