// SPDX-License-Identifier: AGPL-3.0-only

import {
	FormulaRenderer,
	reportFailure,
	type RenderingLimits,
	type WorkerConnection,
	type WorkerListeners
} from './formula-renderer.ts';

export const BROWSER_LIMITS: RenderingLimits = {
	startupMs: 30_000,
	formulaMs: 1000,
	documentMs: 2000,
	sourceMs: 10_000,
	waitingMs: 5000
};

export function connectWebWorker(
	worker: Worker,
	{ receive, end }: WorkerListeners
): WorkerConnection {
	worker.addEventListener('message', ({ data }) => receive(data));
	worker.addEventListener('error', (event) => {
		event.preventDefault();
		reportFailure(event.message);
		worker.terminate();
		end();
	});
	return {
		send: (request) => worker.postMessage(request),
		close: () => worker.terminate()
	};
}

export const formulaRenderer = new FormulaRenderer(
	(listeners) =>
		connectWebWorker(
			new Worker(new URL('./browser-worker.ts', import.meta.url), { type: 'module' }),
			listeners
		),
	BROWSER_LIMITS
);
