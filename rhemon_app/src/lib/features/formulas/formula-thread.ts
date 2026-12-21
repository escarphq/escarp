// SPDX-License-Identifier: AGPL-3.0-only

import { Worker } from 'node:worker_threads';
import workerSource from 'virtual:formula-worker';
import { FormulaCache } from './formula-cache.ts';
import type { FormulaRequest } from './formula-worker.ts';
import type { FormulaDisplay } from './math-tree.ts';
import type { FormulaResult } from './render-formula.ts';

const MAX_STARTUP_MS = 5000;
const MAX_RENDER_MS = 1000;
const MAX_WAITING_REQUESTS = 64;
const FAILURE_LIFETIME_MS = 10 * 60 * 1000;
const RESOURCE_LIMITS = { maxOldGenerationSizeMb: 128, maxYoungGenerationSizeMb: 32 };

interface WaitingRequest extends FormulaRequest {
	deadline: number;
	resolve: (result: FormulaResult | undefined) => void;
}

function receiveMessage(worker: Worker, timeout: number): Promise<unknown> {
	return new Promise((resolve) => {
		const finish = (message?: unknown) => {
			clearTimeout(timer);
			worker.off('message', finish);
			worker.off('exit', giveUp);
			resolve(message);
		};
		const giveUp = () => finish();
		const timer = setTimeout(() => setImmediate(giveUp), timeout);
		worker.on('message', finish);
		worker.on('exit', giveUp);
	});
}

function reportFailure(error: unknown): undefined {
	console.error('The formula worker failed.', error);
}

async function startWorker(source: string): Promise<Worker | undefined> {
	const worker = new Worker(source, {
		eval: true,
		env: {},
		execArgv: [],
		resourceLimits: RESOURCE_LIMITS
	});
	worker.on('error', reportFailure);
	if ((await receiveMessage(worker, MAX_STARTUP_MS)) !== undefined) return worker;
	await worker.terminate();
	return undefined;
}

export class FormulaThread {
	readonly #source: string;
	readonly #cache = new FormulaCache();
	readonly #waiting: WaitingRequest[] = [];
	#worker: Worker | undefined;
	#working = false;

	constructor(source: string) {
		this.#source = source;
	}

	render(
		tex: string,
		display: FormulaDisplay,
		deadline: number
	): FormulaResult | undefined | Promise<FormulaResult | undefined> {
		const cached = this.#cache.find(tex, display);
		if (cached) return cached;
		if (this.#waiting.length >= MAX_WAITING_REQUESTS) return undefined;
		return new Promise((resolve) => {
			const timer = setTimeout(() => resolve(undefined), deadline - performance.now());
			this.#waiting.push({
				tex,
				display,
				deadline,
				resolve: (result) => {
					clearTimeout(timer);
					resolve(result);
				}
			});
			if (!this.#working) void this.#work();
		});
	}

	async #work() {
		this.#working = true;
		this.#worker?.ref();
		for (let next = this.#waiting.shift(); next; next = this.#waiting.shift()) {
			next.resolve(await this.#answer(next).catch(reportFailure));
		}
		this.#worker?.unref();
		this.#working = false;
	}

	async #replaceWorker(): Promise<Worker | undefined> {
		const worker = await startWorker(this.#source);
		worker?.once('exit', () => {
			if (this.#worker === worker) this.#worker = undefined;
		});
		this.#worker = worker;
		return worker;
	}

	async #answer({ tex, display, deadline }: WaitingRequest): Promise<FormulaResult | undefined> {
		const cached = this.#cache.find(tex, display);
		if (cached || deadline <= performance.now()) return cached;
		const worker = this.#worker ?? (await this.#replaceWorker());
		if (!worker) return undefined;
		worker.postMessage({ tex, display } satisfies FormulaRequest);
		const result = (await receiveMessage(worker, MAX_RENDER_MS)) as FormulaResult | undefined;
		if (result) {
			this.#cache.store(tex, display, result);
			return result;
		}
		await worker.terminate();
		const failure: FormulaResult = { problem: { code: 'tooComplex' } };
		this.#cache.store(tex, display, failure, FAILURE_LIFETIME_MS);
		return failure;
	}
}

const thread = new FormulaThread(workerSource);

export function renderInThread(tex: string, display: FormulaDisplay, deadline: number) {
	return thread.render(tex, display, deadline);
}
