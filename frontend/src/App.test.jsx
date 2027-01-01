import React from 'react';
import { render, screen, fireEvent, waitFor, act } from '@testing-library/react';
import '@testing-library/jest-dom';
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

describe('DevFabric request cancellation', () => {
  beforeEach(() => {
    global.fetch = jest.fn();
  });

  afterEach(() => {
    jest.resetAllMocks();
  });

  test('cancels an in-flight analysis when Cancel is clicked and resets loading and errors', async () => {
    const firstRequest = createDeferred();
    let capturedSignal;

    global.fetch.mockImplementationOnce((_url, options) => {
      capturedSignal = options.signal;
      return firstRequest.promise;
    });

    render(<App />);

    fireEvent.click(screen.getByRole('button', { name: /run explain code/i }));

    expect(screen.getByRole('status')).toHaveTextContent('Analyzing...');
    const cancelButton = screen.getByRole('button', { name: /cancel/i });
    expect(capturedSignal.aborted).toBe(false);

    fireEvent.click(cancelButton);

    expect(capturedSignal.aborted).toBe(true);
    expect(screen.queryByRole('status')).not.toBeInTheDocument();
    expect(screen.queryByRole('button', { name: /cancel/i })).not.toBeInTheDocument();
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();

    const abortError = new Error('The user aborted a request.');
    abortError.name = 'AbortError';

    await act(async () => {
      firstRequest.reject(abortError);
      await Promise.resolve();
    });

    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
    expect(screen.queryByRole('status')).not.toBeInTheDocument();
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

    render(<App />);

    // Start first request (Explain Code)
    fireEvent.click(screen.getByRole('button', { name: /run explain code/i }));
    expect(screen.getByRole('status')).toHaveTextContent('Analyzing...');
    expect(signals[0].aborted).toBe(false);

    // Switch operation and start replacement request (Find Bugs) while first is still pending
    fireEvent.click(screen.getByRole('button', { name: /find bugs/i }));
    fireEvent.click(screen.getByRole('button', { name: /run find bugs/i }));

    expect(signals[0].aborted).toBe(true);
    expect(signals[1].aborted).toBe(false);
    expect(screen.getByRole('status')).toHaveTextContent('Analyzing...');

    // Stale first request resolves late - should be ignored and NOT clear loading
    await act(async () => {
      firstRequest.resolve({
        ok: true,
        status: 200,
        json: async () => ({ analysis: 'Stale explanation result' }),
      });
      await Promise.resolve();
    });

    expect(screen.queryByText('Stale explanation result')).not.toBeInTheDocument();
    expect(screen.getByRole('status')).toHaveTextContent('Analyzing...');

    // Latest second request resolves - should update dashboard and clear loading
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

    await waitFor(() => {
      expect(screen.queryByRole('status')).not.toBeInTheDocument();
    });
    expect(screen.getByText('Avoid eval() on untrusted input.')).toBeInTheDocument();
    expect(screen.queryByText('Stale explanation result')).not.toBeInTheDocument();
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
  });

  test('cancels in-flight request when language changes', async () => {
    const firstRequest = createDeferred();
    let capturedSignal;

    global.fetch.mockImplementationOnce((_url, options) => {
      capturedSignal = options.signal;
      return firstRequest.promise;
    });

    render(<App />);

    fireEvent.click(screen.getByRole('button', { name: /run explain code/i }));
    expect(screen.getByRole('status')).toHaveTextContent('Analyzing...');

    fireEvent.change(screen.getByLabelText('Programming language'), {
      target: { value: 'javascript' },
    });

    expect(capturedSignal.aborted).toBe(true);
    expect(screen.queryByRole('status')).not.toBeInTheDocument();
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
  });
});
