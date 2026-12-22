// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { WORKER_READY, type FormulaRequest } from './formula-protocol.ts';
import { FormulaRenderer, type RenderingLimits, type WorkerListeners } from './formula-renderer.ts';

const LIMITS: RenderingLimits = {
	startupMs: 1000,
	formulaMs: 100,
	documentMs: 150,
	sourceMs: 300,
	waitingMs: 10_000
};
const STARTUP_MS = 5;
const TOO_COMPLEX = { problem: { code: 'tooComplex' } };

class FakeWorker {
	readonly received: string[] = [];
	closed = false;
	readonly #listeners: WorkerListeners;
	readonly #delays: Readonly<Record<string, number>>;

	constructor(listeners: WorkerListeners, delays: Readonly<Record<string, number>>) {
		this.#listeners = listeners;
		this.#delays = delays;
		setTimeout(() => listeners.receive(WORKER_READY), STARTUP_MS);
	}

	send({ tex, display }: FormulaRequest) {
		this.received.push(tex);
		const answer = () => this.#listeners.receive({ formula: { display, children: [tex] } });
		setTimeout(answer, this.#delays[tex] ?? 1);
	}

	close() {
		this.closed = true;
	}
}

function createRenderer(delays: Readonly<Record<string, number>> = {}) {
	const workers: FakeWorker[] = [];
	const renderer = new FormulaRenderer((listeners) => {
		const worker = new FakeWorker(listeners, delays);
		workers.push(worker);
		return worker;
	}, LIMITS);
	return { renderer, workers };
}

async function renderDocument(
	renderer: FormulaRenderer,
	formulas: string[],
	source?: string
): Promise<number> {
	const budget = renderer.createBudget(undefined, source);
	let rendered = 0;
	for (const tex of formulas) {
		const result = await renderer.render(tex, 'block', budget);
		if (!result) break;
		if (result.formula) rendered += 1;
	}
	return rendered;
}

describe('FormulaRenderer', () => {
	beforeEach(() => void vi.useFakeTimers());
	afterEach(() => void vi.useRealTimers());

	it('starts one worker for everyone who needs it', async () => {
		const { renderer, workers } = createRenderer();
		const prepared = Promise.all([renderer.prepare(), renderer.prepare()]);
		await vi.runAllTimersAsync();

		expect(await prepared).toEqual([true, true]);
		expect(workers).toHaveLength(1);
	});

	it('replaces a worker that does not answer and ignores its late answer', async () => {
		const { renderer, workers } = createRenderer({ slow: 150 });
		const slow = renderer.render('slow', 'block', renderer.createBudget());
		const next = renderer.render('x', 'block', renderer.createBudget());
		await vi.runAllTimersAsync();

		expect(await slow).toEqual(TOO_COMPLEX);
		expect((await next)?.formula?.children).toEqual(['x']);
		expect(workers.map(({ closed }) => closed)).toEqual([true, false]);
	});

	it('tries a formula that took too long again', async () => {
		const delays: Record<string, number> = { slow: 150 };
		const { renderer } = createRenderer(delays);
		const first = renderer.render('slow', 'block', renderer.createBudget());
		await vi.advanceTimersByTimeAsync(200);
		expect(await first).toEqual(TOO_COMPLEX);
		expect(renderer.render('slow', 'block', renderer.createBudget())).toEqual(TOO_COMPLEX);

		delays.slow = 1;
		await vi.advanceTimersByTimeAsync(5_000);
		const second = renderer.render('slow', 'block', renderer.createBudget());
		await vi.runAllTimersAsync();

		expect((await second)?.formula?.children).toEqual(['slow']);
	});

	it('ends the work for a document once its time is used up', async () => {
		const { renderer, workers } = createRenderer({ a: 80, b: 80, c: 80 });
		const rendered = renderDocument(renderer, ['a', 'b', 'c']);
		await vi.runAllTimersAsync();

		expect(await rendered).toBe(2);
		expect(workers[0].received).toEqual(['a', 'b']);
	});

	it('prefers documents that used the worker less', async () => {
		const { renderer, workers } = createRenderer({ s1: 70, s2: 70, t1: 70, t2: 70 });
		const costly = [renderDocument(renderer, ['s1', 's2']), renderDocument(renderer, ['t1', 't2'])];
		await vi.advanceTimersByTimeAsync(STARTUP_MS + 5);
		const harmless = renderDocument(renderer, ['x', 'y', 'z']);
		await vi.runAllTimersAsync();

		expect(await harmless).toBe(3);
		expect(await Promise.all(costly)).toEqual([2, 2]);
		expect(workers[0].received).toEqual(['s1', 't1', 'x', 'y', 'z', 's2', 't2']);
	});

	it('prefers documents whose earlier loads used the worker less', async () => {
		const { renderer, workers } = createRenderer({ s1: 70, s2: 70, busy: 70 });
		const first = renderDocument(renderer, ['s1'], 'costly');
		await vi.runAllTimersAsync();
		await first;
		const busy = renderDocument(renderer, ['busy']);
		const again = renderDocument(renderer, ['s2'], 'costly');
		const fresh = renderDocument(renderer, ['x'], 'fresh');
		await vi.runAllTimersAsync();

		expect(await Promise.all([busy, again, fresh])).toEqual([1, 1, 1]);
		expect(workers[0].received).toEqual(['s1', 'busy', 'x', 's2']);
	});

	it('stops rendering for a document that used up its share', async () => {
		const delays = Object.fromEntries(
			['a', 'b', 'c', 'd', 'e', 'f', 'g', 'h'].map((tex) => [tex, 70])
		);
		const { renderer } = createRenderer(delays);
		const loads = [
			['a', 'b'],
			['c', 'd'],
			['e', 'f'],
			['g', 'h']
		];
		const rendered: number[] = [];
		for (const formulas of loads) {
			const load = renderDocument(renderer, formulas, 'heavy');
			await vi.runAllTimersAsync();
			rendered.push(await load);
		}
		const other = renderDocument(renderer, ['x'], 'other');
		await vi.runAllTimersAsync();

		expect(rendered).toEqual([2, 2, 1, 0]);
		expect(await other).toBe(1);
	});

	it('serves many documents at once', async () => {
		const { renderer } = createRenderer();
		const documents = Array.from({ length: 200 }, (_, index) =>
			renderDocument(renderer, [`a${index}`, `b${index}`, `c${index}`])
		);
		await vi.runAllTimersAsync();

		expect(new Set(await Promise.all(documents))).toEqual(new Set([3]));
	});

	it('stops waiting at the deadline and when it is cancelled', async () => {
		const { renderer, workers } = createRenderer();
		const cancelled = new AbortController();
		const deadline = performance.now() + STARTUP_MS - 1;
		const late = renderer.render('late', 'block', { ...renderer.createBudget(), deadline });
		const pending = renderer.render('x', 'block', renderer.createBudget(cancelled.signal));
		cancelled.abort();
		await vi.runAllTimersAsync();

		expect(await late).toBeUndefined();
		expect(await pending).toBeUndefined();
		expect(workers[0].received).toEqual([]);
	});
});
