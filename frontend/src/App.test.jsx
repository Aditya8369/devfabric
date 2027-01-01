import React from 'react';
import { fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import '@testing-library/jest-dom';
import App from './App';

describe('App debug line highlighting', () => {
  const originalFetch = global.fetch;

  beforeEach(() => {
    global.fetch = jest.fn();
  });

  afterEach(() => {
    global.fetch = originalFetch;
    jest.restoreAllMocks();
  });

  const runDebugAnalysis = async (codeText, details) => {
    global.fetch.mockResolvedValueOnce({
      ok: true,
      json: async () => ({
        issues: details.map((d) => d.message),
        details,
        count: details.length,
        metadata: { provider: 'local-analyzer' },
      }),
    });

    render(<App />);

    fireEvent.click(screen.getByRole('button', { name: /Find Bugs/i }));
    const textarea = screen.getByLabelText('Code to analyze');
    fireEvent.change(textarea, { target: { value: codeText } });
    fireEvent.click(screen.getByRole('button', { name: /Run Find Bugs/i }));

    await waitFor(() => {
      expect(screen.getByRole('region', { name: 'Submitted source code' })).toBeInTheDocument();
    });
  };

  test('highlights matching 1-based line on pointer click and deselects on second click', async () => {
    const scrollIntoViewMock = jest.fn();
    Element.prototype.scrollIntoView = scrollIntoViewMock;

    await runDebugAnalysis('line one\nline two\nline three', [
      {
        severity: 'warning',
        message: 'Avoid bare except',
        line: 2,
        suggestion: 'Catch specific exceptions',
      },
    ]);

    const findingButton = screen.getByRole('button', { name: /Avoid bare except/i });
    fireEvent.click(findingButton);

    expect(findingButton).toHaveAttribute('aria-pressed', 'true');
    expect(screen.getByText('Highlighting Line 2')).toBeInTheDocument();

    const sourceRegion = screen.getByRole('region', { name: 'Submitted source code' });
    const highlightedRows = sourceRegion.querySelectorAll('[data-highlighted="true"]');
    expect(highlightedRows).toHaveLength(1);
    expect(highlightedRows[0]).toHaveAttribute('data-line-number', '2');
    expect(highlightedRows[0]).toHaveAttribute('aria-current', 'true');
    expect(within(highlightedRows[0]).getByText('line two')).toBeInTheDocument();
    expect(scrollIntoViewMock).toHaveBeenCalled();

    fireEvent.click(findingButton);
    expect(findingButton).toHaveAttribute('aria-pressed', 'false');
    expect(sourceRegion.querySelectorAll('[data-highlighted="true"]')).toHaveLength(0);
  });

  test('supports keyboard ArrowDown/ArrowUp navigation between findings', async () => {
    await runDebugAnalysis('alpha\nbeta\ngamma', [
      { severity: 'error', message: 'First issue', line: 1, suggestion: '' },
      { severity: 'info', message: 'Second issue', line: 3, suggestion: '' },
    ]);

    const firstButton = screen.getByRole('button', { name: /First issue/i });
    const secondButton = screen.getByRole('button', { name: /Second issue/i });

    firstButton.focus();
    expect(firstButton).toHaveFocus();

    fireEvent.keyDown(firstButton, { key: 'ArrowDown' });
    expect(secondButton).toHaveFocus();

    fireEvent.keyDown(secondButton, { key: 'ArrowUp' });
    expect(firstButton).toHaveFocus();
  });

  test('handles missing and out-of-range line values safely without altering reported line numbers', async () => {
    await runDebugAnalysis('only one line\nsecond line', [
      { severity: 'warning', message: 'Out of range issue', line: 99, suggestion: '' },
      { severity: 'info', message: 'Missing line issue', line: null, suggestion: '' },
    ]);

    const outOfRangeBtn = screen.getByRole('button', { name: /Out of range issue/i });
    expect(within(outOfRangeBtn).getByText('Line 99')).toBeInTheDocument();

    fireEvent.click(outOfRangeBtn);
    expect(outOfRangeBtn).toHaveAttribute('aria-pressed', 'true');
    expect(screen.getByText('Line unavailable in source')).toBeInTheDocument();
    expect(screen.getByText('No matching line in submitted source')).toBeInTheDocument();

    const sourceRegion = screen.getByRole('region', { name: 'Submitted source code' });
    expect(sourceRegion.querySelectorAll('[data-highlighted="true"]')).toHaveLength(0);

    const missingLineBtn = screen.getByRole('button', { name: /Missing line issue/i });
    fireEvent.click(missingLineBtn);
    expect(missingLineBtn).toHaveAttribute('aria-pressed', 'true');
    expect(sourceRegion.querySelectorAll('[data-highlighted="true"]')).toHaveLength(0);
  });

  test('keeps submitted source snapshot intact when editor code changes after analysis', async () => {
    await runDebugAnalysis('first line\nsecond line', [
      { severity: 'warning', message: 'Check line 2', line: 2, suggestion: '' },
    ]);

    const textarea = screen.getByLabelText('Code to analyze');
    fireEvent.change(textarea, { target: { value: 'completely different' } });

    const findingButton = screen.getByRole('button', { name: /Check line 2/i });
    fireEvent.click(findingButton);

    const sourceRegion = screen.getByRole('region', { name: 'Submitted source code' });
    const highlightedRow = sourceRegion.querySelector('[data-highlighted="true"]');
    expect(highlightedRow).toHaveAttribute('data-line-number', '2');
    expect(within(highlightedRow).getByText('second line')).toBeInTheDocument();
import React, { act } from 'react';
import { createRoot } from 'react-dom/client';
import App from './App';

function createDeferred() {
  let resolve;
  let reject;
  const promise = new Promise((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

let host;
let root;
const originalFetch = global.fetch;

function findButton(pattern) {
  return Array.from(host.querySelectorAll('button')).find((btn) =>
    pattern.test(btn.textContent || '')
  );
}

describe('DevFabric request cancellation', () => {
  beforeEach(() => {
    global.IS_REACT_ACT_ENVIRONMENT = true;
    global.fetch = jest.fn();
    host = document.createElement('div');
    document.body.appendChild(host);
    root = createRoot(host);
    act(() => root.render(<App />));
  });

  afterEach(() => {
    act(() => root.unmount());
    host.remove();
    global.fetch = originalFetch;
    delete global.IS_REACT_ACT_ENVIRONMENT;
  });

  test('cancels an in-flight analysis when Cancel is clicked and resets loading and errors', async () => {
    const firstRequest = createDeferred();
    let capturedSignal;

    global.fetch.mockImplementationOnce((_url, options) => {
      capturedSignal = options.signal;
      return firstRequest.promise;
    });

    act(() => findButton(/run explain code/i).click());

    expect(host.querySelector('[role="status"]').textContent).toContain('Analyzing...');
    const cancelButton = findButton(/cancel/i);
    expect(cancelButton).toBeTruthy();
    expect(capturedSignal.aborted).toBe(false);

    act(() => cancelButton.click());

    expect(capturedSignal.aborted).toBe(true);
    expect(host.querySelector('[role="status"]')).toBeNull();
    expect(findButton(/cancel/i)).toBeUndefined();
    expect(host.querySelector('[role="alert"]')).toBeNull();

    const abortError = new Error('The user aborted a request.');
    abortError.name = 'AbortError';

    await act(async () => {
      firstRequest.reject(abortError);
      await Promise.resolve();
    });

    expect(host.querySelector('[role="alert"]')).toBeNull();
    expect(host.querySelector('[role="status"]')).toBeNull();
  });

  test('cancels in-flight request when a replacement analysis is started and only applies the latest response', async () => {
    const firstRequest = createDeferred();
    const secondRequest = createDeferred();
    const signals = [];

    global.fetch
      .mockImplementationOnce((_url, options) => {
        signals.push(options.signal);
        return firstRequest.promise;
      })
      .mockImplementationOnce((_url, options) => {
        signals.push(options.signal);
        return secondRequest.promise;
      });

    act(() => findButton(/run explain code/i).click());
    expect(host.querySelector('[role="status"]').textContent).toContain('Analyzing...');
    expect(signals[0].aborted).toBe(false);

    act(() => findButton(/find bugs/i).click());
    act(() => findButton(/run find bugs/i).click());

    expect(signals[0].aborted).toBe(true);
    expect(signals[1].aborted).toBe(false);
    expect(host.querySelector('[role="status"]').textContent).toContain('Analyzing...');

    await act(async () => {
      firstRequest.resolve({
        ok: true,
        status: 200,
        json: async () => ({ analysis: 'Stale explanation result' }),
      });
      await Promise.resolve();
    });

    expect(host.textContent).not.toContain('Stale explanation result');
    expect(host.querySelector('[role="status"]').textContent).toContain('Analyzing...');

    await act(async () => {
      secondRequest.resolve({
        ok: true,
        status: 200,
        json: async () => ({
          count: 1,
          details: [
            {
              severity: 'high',
              line: 6,
              message: 'Avoid eval() on untrusted input.',
              suggestion: 'Use ast.literal_eval instead.',
            },
          ],
        }),
      });
      await Promise.resolve();
    });

    expect(host.querySelector('[role="status"]')).toBeNull();
    expect(host.textContent).toContain('Avoid eval() on untrusted input.');
    expect(host.textContent).not.toContain('Stale explanation result');
    expect(host.querySelector('[role="alert"]')).toBeNull();
  });

  test('cancels in-flight request when language changes', async () => {
    const firstRequest = createDeferred();
    let capturedSignal;

    global.fetch.mockImplementationOnce((_url, options) => {
      capturedSignal = options.signal;
      return firstRequest.promise;
    });

    act(() => findButton(/run explain code/i).click());
    expect(host.querySelector('[role="status"]').textContent).toContain('Analyzing...');

    const select = host.querySelector('select[aria-label="Programming language"]');
    const setter = Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value').set;
    act(() => {
      setter.call(select, 'javascript');
      select.dispatchEvent(new Event('change', { bubbles: true }));
    });

    expect(capturedSignal.aborted).toBe(true);
    expect(host.querySelector('[role="status"]')).toBeNull();
    expect(host.querySelector('[role="alert"]')).toBeNull();
  });
});
