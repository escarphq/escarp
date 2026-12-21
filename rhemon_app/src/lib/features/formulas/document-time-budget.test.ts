// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, describe, expect, it, vi } from 'vitest';
import type { ArticleDocument } from '#lib/features/documents/types.ts';
import { renderDocumentFormulas } from './document-formulas.ts';

const renderInThread = vi.hoisted(() => vi.fn());

vi.mock('./formula-thread.ts', () => ({ renderInThread }));

const document: ArticleDocument = {
	schema: 1,
	root: 'root',
	nodes: {
		root: { type: 'article', children: ['a', 'b', 'c', 'd', 'e'] },
		...Object.fromEntries(['a', 'b', 'c', 'd', 'e'].map((tex) => [tex, { type: 'formula', tex }]))
	},
	sources: {}
};

describe('the time budget of a document', () => {
	afterEach(() => void vi.restoreAllMocks());

	it('ends the rendering, whether formulas succeed or fail', async () => {
		let now = 0;
		vi.spyOn(performance, 'now').mockImplementation(() => now);
		renderInThread.mockImplementation((tex: string) => {
			now += 1000;
			return tex === 'b'
				? { problem: { code: 'tooComplex' } }
				: { formula: { display: 'block', children: [tex] } };
		});

		const rendered = await renderDocumentFormulas(document);

		expect([...rendered.keys()]).toEqual(['block:a', 'block:c']);
		expect(renderInThread).toHaveBeenCalledTimes(3);
	});

	it('ends the rendering when no renderer is available', async () => {
		renderInThread.mockReset().mockReturnValue(undefined);

		expect((await renderDocumentFormulas(document)).size).toBe(0);
		expect(renderInThread).toHaveBeenCalledTimes(1);
	});
});
