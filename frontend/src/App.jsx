import React, { useState } from 'react';
import './App.css';

const SAMPLE_SNIPPETS = {
  python: `def fetch_user_scores(users=[]):
    """Calculate average score for each user."""
    results = {}
    for user in users:
        try:
            score = eval(user["score_expr"])
            if score == None:
                continue
            print("Processing", user["name"])
            results[user["name"]] = score
        except:
            pass
    return results`,
  javascript: `function filterActiveUsers(users) {
  if (users == null) {
    console.log("No users provided");
    return [];
  }
  return users.filter((u) => u.active == true);
}`,
  typescript: `interface Task {
  id: number;
  title: string;
  done: boolean;
}

export function getPendingTasks(tasks: Task[]): Task[] {
  console.log("Filtering pending tasks:", tasks.length);
  return tasks.filter((task) => !task.done);
}`,
};

const OPERATIONS = [
  {
    id: 'explain',
    label: 'Explain Code',
    description: 'Walk through how it works and get cleanup ideas',
    endpoint: '/api/ai/explain',
  },
  {
    id: 'generate-tests',
    label: 'Generate Tests',
    description: 'Draft unit tests and edge cases for your functions',
    endpoint: '/api/ai/generate-tests',
  },
  {
    id: 'debug',
    label: 'Find Bugs',
    description: 'Spot syntax errors, common mistakes, and risky patterns',
    endpoint: '/api/ai/debug',
  },
];

function App() {
  const [code, setCode] = useState(SAMPLE_SNIPPETS.python);
  const [language, setLanguage] = useState('python');
  const [operation, setOperation] = useState('explain');
  const [context, setContext] = useState('');
  const [response, setResponse] = useState(null);
  const [resultType, setResultType] = useState(null);
  const [error, setError] = useState('');
  const [loading, setLoading] = useState(false);
  const [copied, setCopied] = useState(false);

  const selectedOp = OPERATIONS.find((op) => op.id === operation) || OPERATIONS[0];

  const handleLanguageChange = (e) => {
    const nextLang = e.target.value;
    setLanguage(nextLang);
    setResponse(null);
    setError('');
  };

  const handleLoadSample = () => {
    setCode(SAMPLE_SNIPPETS[language] || SAMPLE_SNIPPETS.python);
    setError('');
  };

  const handleAnalyze = async () => {
    if (!code.trim()) {
      setError('Paste some code or load a sample first.');
      return;
    }

    setLoading(true);
    setError('');
    setResponse(null);
    setCopied(false);

    const payload =
      operation === 'generate-tests'
        ? {
            code,
            language,
            framework: language === 'python' ? 'pytest' : 'jest',
          }
        : {
            code,
            query: operation,
            context,
            language,
          };

    try {
      const res = await fetch(selectedOp.endpoint, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(payload),
      });

      const data = await res.json().catch(() => ({}));

      if (!res.ok) {
        const detail =
          typeof data.detail === 'string'
            ? data.detail
            : Array.isArray(data.detail)
              ? data.detail.map((d) => d.msg).join('; ')
              : `Something went wrong (status ${res.status}).`;
        throw new Error(detail);
      }

      setResultType(operation);
      setResponse(data);
    } catch (err) {
      setError(
        err.message ||
          "Couldn't reach the DevFabric server. Check that the backend is running."
      );
    } finally {
      setLoading(false);
    }
  };

  const getCopyText = () => {
    if (!response) return '';
    if (resultType === 'explain') {
      return response.analysis || '';
    }
    if (resultType === 'generate-tests') {
      return (response.tests || []).join('\n\n');
    }
    return (response.issues || []).join('\n');
  };

  const handleCopy = async () => {
    const text = getCopyText();
    if (!text) return;
    try {
      await navigator.clipboard.writeText(text);
      setCopied(true);
      setTimeout(() => setCopied(false), 2000);
    } catch {
      setError("Couldn't copy to your clipboard. Try selecting the text manually.");
    }
  };

  const providerLabel =
    response?.metadata?.provider === 'openai-compatible'
      ? `Model: ${response.metadata.model || 'OpenAI-compatible'}`
      : 'Local analyzer';

  return (
    <div className="app">
      <header className="hero" id="top">
        <h1>DevFabric</h1>
        <p className="subtitle">
          Paste a snippet to see how it works, catch bugs early, or draft unit tests.
        </p>
      </header>

      <main className="container">
        <section className="card" id="operations">
          <div className="card-header">
            <h2>1. What do you want to do?</h2>
          </div>
          <div className="op-grid" role="radiogroup" aria-label="Analysis operation">
            {OPERATIONS.map((op) => (
              <button
                key={op.id}
                type="button"
                className={`op-card ${operation === op.id ? 'active' : ''}`}
                onClick={() => setOperation(op.id)}
                aria-pressed={operation === op.id}
              >
                <span className="op-title">{op.label}</span>
                <span className="op-desc">{op.description}</span>
              </button>
            ))}
          </div>
        </section>

        <section className="card">
          <div className="card-header">
            <h2>2. Add your code</h2>
            <div className="controls">
              <select
                aria-label="Programming language"
                value={language}
                onChange={handleLanguageChange}
              >
                <option value="python">Python</option>
                <option value="javascript">JavaScript</option>
                <option value="typescript">TypeScript</option>
              </select>
              <button type="button" className="btn-secondary" onClick={handleLoadSample}>
                Load sample
              </button>
            </div>
          </div>

          <textarea
            aria-label="Code to analyze"
            value={code}
            onChange={(e) => setCode(e.target.value)}
            placeholder="Paste your code here..."
            rows={12}
            spellCheck={false}
          />

          {operation !== 'generate-tests' && (
            <div className="context-row">
              <label htmlFor="context-input">Extra context (optional)</label>
              <input
                id="context-input"
                type="text"
                value={context}
                onChange={(e) => setContext(e.target.value)}
                placeholder="e.g., FastAPI endpoint, looking for edge cases, or performance review..."
              />
            </div>
          )}

          <div className="action-row">
            <button
              type="button"
              className="btn-primary"
              onClick={handleAnalyze}
              disabled={loading}
            >
              {loading ? 'Working on it...' : selectedOp.label}
            </button>
          </div>
        </section>

        {error && (
          <div className="alert-error" role="alert">
            <strong>Error:</strong> {error}
          </div>
        )}

        {response && (
          <section className="card response" aria-live="polite">
            <div className="card-header">
              <div className="response-title">
                <h2>Result</h2>
                <span className="provider-badge">{providerLabel}</span>
              </div>
              <button type="button" className="btn-secondary" onClick={handleCopy}>
                {copied ? 'Copied!' : 'Copy'}
              </button>
            </div>

            {resultType === 'explain' && (
              <>
                <pre className="output-block">{response.analysis}</pre>
                {Array.isArray(response.suggestions) && response.suggestions.length > 0 && (
                  <div className="suggestions">
                    <h3>Ways to improve it</h3>
                    <ul>
                      {response.suggestions.map((suggestion, index) => (
                        <li key={index}>{suggestion}</li>
                      ))}
                    </ul>
                  </div>
                )}
              </>
            )}

            {resultType === 'generate-tests' && (
              <>
                <p className="result-meta">
                  Generated <strong>{response.count}</strong> {response.framework}{' '}
                  {response.count === 1 ? 'test' : 'tests'} for {response.language}.
                </p>
                {(response.tests || []).map((testCode, index) => (
                  <pre className="output-block" key={index}>
                    {testCode}
                  </pre>
                ))}
              </>
            )}

            {resultType === 'debug' && (
              <>
                {response.count === 0 ? (
                  <div className="alert-success">
                    Looks clean — no obvious bugs or issues found.
                  </div>
                ) : (
                  <div className="issue-list">
                    {(response.details || []).map((item, index) => (
                      <div className={`issue-item severity-${item.severity}`} key={index}>
                        <div className="issue-meta">
                          <span className="severity-pill">{item.severity.toUpperCase()}</span>
                          {item.line && <span className="line-pill">Line {item.line}</span>}
                        </div>
                        <p className="issue-message">{item.message}</p>
                        {item.suggestion && (
                          <p className="issue-suggestion">Fix: {item.suggestion}</p>
                        )}
                      </div>
                    ))}
                  </div>
                )}
              </>
            )}
          </section>
        )}
      </main>

      <footer className="footer">
        <div className="footer-inner">
          <div className="footer-brand">
            <a className="footer-logo" href="#top">
              DevFabric
            </a>
            <p>
              Open-source tools for understanding code, finding bugs, and generating tests.
            </p>
          </div>

          <nav className="footer-grid" aria-label="Footer">
            <div className="footer-column">
              <h2>Tools</h2>
              <ul>
                {OPERATIONS.map((op) => (
                  <li key={op.id}>
                    <a
                      href="#operations"
                      onClick={() => setOperation(op.id)}
                    >
                      {op.label}
                    </a>
                  </li>
                ))}
              </ul>
            </div>

            <div className="footer-column">
              <h2>Community</h2>
              <ul>
                <li>
                  <a
                    href="https://github.com/deepikagandla7456/devfabric"
                    target="_blank"
                    rel="noopener noreferrer"
                  >
                    GitHub
                  </a>
                </li>
                <li>
                  <a
                    href="https://github.com/deepikagandla7456/devfabric/blob/main/.github/CONTRIBUTING.md"
                    target="_blank"
                    rel="noopener noreferrer"
                  >
                    Contribute
                  </a>
                </li>
                <li>
                  <a
                    href="https://github.com/deepikagandla7456/devfabric/issues"
                    target="_blank"
                    rel="noopener noreferrer"
                  >
                    Report an issue
                  </a>
                </li>
              </ul>
            </div>

            <div className="footer-column">
              <h2>Resources</h2>
              <ul>
                <li>
                  <a href="/docs" target="_blank" rel="noopener noreferrer">
                    API docs
                  </a>
                </li>
                <li>
                  <a href="/api/health" target="_blank" rel="noopener noreferrer">
                    API status
                  </a>
                </li>
              </ul>
            </div>
          </nav>

          <div className="footer-bottom">
            <p>&copy; {new Date().getFullYear()} DevFabric &mdash; Open source.</p>
          </div>
        </div>
      </footer>
    </div>
  );
}

export default App;
