// SPDX-License-Identifier: AGPL-3.0-only

import { Worker } from 'node:worker_threads';
import workerSource from 'virtual:formula-worker';
import {
	FormulaRenderer,
	reportFailure,
	type RenderingLimits,
	type WorkerConnector
} from './formula-renderer.ts';

const RESOURCE_LIMITS = { maxOldGenerationSizeMb: 128, maxYoungGenerationSizeMb: 32 };

export const SERVER_LIMITS: RenderingLimits = {
	startupMs: 5000,
	formulaMs: 500,
	documentMs: 1500,
	sourceMs: 5000,
	waitingMs: 3000
};

export function connectThread(source: string): WorkerConnector {
	return ({ receive, end }) => {
		const worker = new Worker(source, {
			eval: true,
			env: {},
			execArgv: [],
			resourceLimits: RESOURCE_LIMITS
		});
		worker.once('online', () => worker.unref());
		worker.on('message', receive);
		worker.on('error', reportFailure);
		worker.on('exit', end);
		return {
			send: (request) => worker.postMessage(request),
			close: () => worker.terminate()
		};
	};
}

export const formulaRenderer = new FormulaRenderer(connectThread(workerSource), SERVER_LIMITS);
