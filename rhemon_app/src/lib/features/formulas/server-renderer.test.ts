// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, describe, expect, it, vi } from 'vitest';
import workerSource from 'virtual:formula-worker';
import { FormulaRenderer } from './formula-renderer.ts';
import { renderFormula } from './render-formula.ts';
import { connectThread } from './server-renderer.ts';

const GENEROUS_LIMITS = {
	startupMs: 60_000,
	formulaMs: 60_000,
	documentMs: 60_000,
	sourceMs: 60_000,
	waitingMs: 60_000
};
const FAKE_WORKER = `
	const { parentPort } = require('node:worker_threads');
	parentPort.on('message', ({ tex, display }) => {
		if (tex === 'endless') for (;;);
		if (tex === 'huge') for (const memory = []; ; ) memory.push(new Array(100000).fill(memory.length));
		if (tex === 'exit') process.exit();
		parentPort.postMessage({ formula: { display, children: [tex] } });
	});
	parentPort.postMessage('ready');
`;
const TOO_COMPLEX = { problem: { code: 'tooComplex' } };
const WORKER_REPLACEMENT_TIMEOUT_MS = 30_000;

function createRenderer(source: string, formulaMs = GENEROUS_LIMITS.formulaMs): FormulaRenderer {
	return new FormulaRenderer(connectThread(source), { ...GENEROUS_LIMITS, formulaMs });
}

describe('the renderer of the server', () => {
	afterEach(() => void vi.restoreAllMocks());

	it('renders like the main thread', async () => {
		const renderer = createRenderer(workerSource);

		for (const tex of ['\\frac{a}{b}', '\\ce{H2O}', '\\frac{a']) {
			expect(await renderer.render(tex, 'block', renderer.createBudget())).toEqual(
				renderFormula(tex, 'block')
			);
		}
	});

	it.each([
		['endless', 1000],
		['huge', undefined],
		['exit', undefined]
	])(
		'replaces the worker after %s work',
		async (tex, formulaMs) => {
			vi.spyOn(console, 'error').mockReturnValue();
			const renderer = createRenderer(FAKE_WORKER, formulaMs);

			const [failed, next] = await Promise.all([
				renderer.render(tex, 'block', renderer.createBudget()),
				renderer.render('x', 'block', renderer.createBudget())
			]);

			expect(failed).toEqual(TOO_COMPLEX);
			expect(next?.formula?.children).toEqual(['x']);
		},
		WORKER_REPLACEMENT_TIMEOUT_MS
	);

	it('goes without formulas when the worker does not start', async () => {
		const report = vi.spyOn(console, 'error').mockReturnValue();
		const renderer = createRenderer('throw new Error("broken")');

		expect(await renderer.prepare()).toBe(false);
		expect(await renderer.render('x', 'block', renderer.createBudget())).toBeUndefined();
		expect(report).toHaveBeenCalledTimes(2);
	});
});
