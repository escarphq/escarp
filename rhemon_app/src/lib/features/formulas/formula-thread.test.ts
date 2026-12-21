// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, describe, expect, it, vi } from 'vitest';
import workerSource from 'virtual:formula-worker';
import { FormulaThread } from './formula-thread.ts';
import { renderFormula } from './render-formula.ts';

const MAX_WAITING_REQUESTS = 64;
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

function inOneMinute(): number {
	return performance.now() + 60_000;
}

describe('FormulaThread', () => {
	afterEach(() => void vi.restoreAllMocks());

	it('renders like the main thread', async () => {
		const thread = new FormulaThread(workerSource);

		for (const tex of ['\\frac{a}{b}', '\\ce{H2O}', '\\frac{a']) {
			expect(await thread.render(tex, 'block', inOneMinute())).toEqual(renderFormula(tex, 'block'));
		}
	});

	it.each(['endless', 'huge', 'exit'])('replaces the worker after %s work', async (tex) => {
		vi.spyOn(console, 'error').mockReturnValue();
		const thread = new FormulaThread(FAKE_WORKER);

		const [failed, next] = await Promise.all([
			thread.render(tex, 'block', inOneMinute()),
			thread.render('x', 'block', inOneMinute())
		]);

		expect(failed).toEqual(TOO_COMPLEX);
		expect(next?.formula?.children).toEqual(['x']);
		expect(thread.render(tex, 'block', inOneMinute())).toEqual(TOO_COMPLEX);
	});

	it('does not wait longer than the deadline', async () => {
		const thread = new FormulaThread(FAKE_WORKER);
		const endless = thread.render('endless', 'block', inOneMinute());

		expect(await thread.render('x', 'block', performance.now() + 10)).toBeUndefined();
		expect(await endless).toEqual(TOO_COMPLEX);
	});

	it('refuses requests while its queue is full', async () => {
		const thread = new FormulaThread(FAKE_WORKER);
		const accepted = Array.from({ length: MAX_WAITING_REQUESTS + 1 }, (_, index) =>
			Promise.resolve(thread.render(`${index}`, 'inline', inOneMinute()))
		);

		expect(thread.render('x', 'inline', inOneMinute())).toBeUndefined();
		expect((await Promise.all(accepted)).every((result) => result?.formula)).toBe(true);
	});

	it('goes without formulas when the worker does not start', async () => {
		const report = vi.spyOn(console, 'error').mockReturnValue();
		const thread = new FormulaThread('throw new Error("broken")');

		expect(await thread.render('x', 'block', inOneMinute())).toBeUndefined();
		expect(report).toHaveBeenCalledOnce();
	});
});
