// SPDX-License-Identifier: AGPL-3.0-only

import { FormulaCache } from './formula-cache.ts';
import { WORKER_READY, type FormulaRequest } from './formula-protocol.ts';
import type { FormulaDisplay } from './math-tree.ts';
import type { FormulaResult } from './render-formula.ts';

export interface WorkerListeners {
	receive: (message: unknown) => void;
	end: () => void;
}

export interface WorkerConnection {
	send: (request: FormulaRequest) => void;
	close: () => unknown;
}

export type WorkerConnector = (listeners: WorkerListeners) => WorkerConnection;

export interface RenderingLimits {
	startupMs: number;
	formulaMs: number;
	documentMs: number;
	waitingMs: number;
}

export interface RenderingBudget {
	readonly deadline: number;
	readonly signal: AbortSignal | undefined;
	usedMs: number;
}

interface WaitingRequest extends FormulaRequest {
	budget: RenderingBudget;
	resolve: (result: FormulaResult | undefined) => void;
}

const MAX_WAITING_REQUESTS = 1000;
const TIMED_OUT: FormulaResult = { problem: { code: 'tooComplex' } };

export function reportFailure(error: unknown): undefined {
	console.error('The formula worker failed.', error);
}

export class FormulaRenderer {
	readonly #connect: WorkerConnector;
	readonly #limits: RenderingLimits;
	readonly #cache = new FormulaCache();
	readonly #waiting: WaitingRequest[] = [];
	#connection: WorkerConnection | undefined;
	#opening: Promise<WorkerConnection | undefined> | undefined;
	#answer: ((message?: unknown) => void) | undefined;
	#working = false;

	constructor(connect: WorkerConnector, limits: RenderingLimits) {
		this.#connect = connect;
		this.#limits = limits;
	}

	async prepare(): Promise<boolean> {
		return (await this.#open()) !== undefined;
	}

	createBudget(signal?: AbortSignal): RenderingBudget {
		return { deadline: performance.now() + this.#limits.waitingMs, signal, usedMs: 0 };
	}

	render(
		tex: string,
		display: FormulaDisplay,
		budget: RenderingBudget
	): FormulaResult | undefined | Promise<FormulaResult | undefined> {
		const cached = this.#cache.find(tex, display);
		if (cached) return cached;
		if (this.#waiting.length >= MAX_WAITING_REQUESTS || this.#isSpent(budget)) return undefined;
		return new Promise((resolve) => {
			const giveUp = () => {
				const position = this.#waiting.indexOf(request);
				if (position !== -1) this.#waiting.splice(position, 1);
				resolve(undefined);
			};
			const timer = setTimeout(giveUp, budget.deadline - performance.now());
			const request: WaitingRequest = {
				tex,
				display,
				budget,
				resolve: (result) => {
					clearTimeout(timer);
					resolve(result);
				}
			};
			this.#waiting.push(request);
			void this.#work();
		});
	}

	#isSpent({ deadline, signal, usedMs }: RenderingBudget): boolean {
		return (
			(signal?.aborted ?? false) ||
			usedMs >= this.#limits.documentMs ||
			performance.now() >= deadline
		);
	}

	async #work() {
		if (this.#working) return;
		this.#working = true;
		for (let next = this.#takeNext(); next; next = this.#takeNext()) {
			next.resolve(await this.#process(next).catch(reportFailure));
			await Promise.resolve();
		}
		this.#working = false;
	}

	#takeNext(): WaitingRequest | undefined {
		let position = 0;
		this.#waiting.forEach(({ budget }, index) => {
			if (budget.usedMs < this.#waiting[position].budget.usedMs) position = index;
		});
		return this.#waiting.splice(position, 1)[0];
	}

	async #process({ tex, display, budget }: WaitingRequest): Promise<FormulaResult | undefined> {
		const cached = this.#cache.find(tex, display);
		if (cached) return cached;
		const connection = await this.#open();
		if (!connection || this.#isSpent(budget)) return undefined;
		const start = performance.now();
		const answer = this.#receive(this.#limits.formulaMs);
		connection.send({ tex, display });
		const result = (await answer) as FormulaResult | undefined;
		budget.usedMs += performance.now() - start;
		if (result) {
			this.#cache.store(tex, display, result);
			return result;
		}
		this.#cache.storeFailure(tex, display, TIMED_OUT);
		await this.#close(connection);
		return TIMED_OUT;
	}

	async #open(): Promise<WorkerConnection | undefined> {
		if (this.#opening) return this.#opening;
		if (this.#connection) return this.#connection;
		this.#opening = this.#start()
			.catch(reportFailure)
			.finally(() => (this.#opening = undefined));
		return this.#opening;
	}

	async #start(): Promise<WorkerConnection | undefined> {
		const ready = this.#receive(this.#limits.startupMs);
		const connection = this.#connect({
			receive: (message) => {
				if (this.#connection === connection) this.#answer?.(message);
			},
			end: () => {
				if (this.#connection !== connection) return;
				this.#connection = undefined;
				this.#answer?.();
			}
		});
		this.#connection = connection;
		if ((await ready) === WORKER_READY) return connection;
		await this.#close(connection);
		return undefined;
	}

	async #close(connection: WorkerConnection) {
		if (this.#connection === connection) this.#connection = undefined;
		await connection.close();
	}

	#receive(timeout: number): Promise<unknown> {
		return new Promise((resolve) => {
			const finish = (message?: unknown) => {
				if (this.#answer !== finish) return;
				clearTimeout(timer);
				this.#answer = undefined;
				resolve(message);
			};
			const timer = setTimeout(() => setTimeout(finish), timeout);
			this.#answer = finish;
		});
	}
}
