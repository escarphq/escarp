// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { ArticleDocument, DocumentNode } from '#lib/features/documents/types.ts';
import {
	createFormulaResolver,
	examineDocumentFormulas,
	listFormulaUses,
	renderDocumentFormulas
} from './document-formulas.ts';

function createDocument(nodes: DocumentNode[]): ArticleDocument {
	return {
		schema: 1,
		root: 'root',
		nodes: {
			root: { type: 'article', children: nodes.map((_, index) => `node-${index}`) },
			...Object.fromEntries(nodes.map((node, index) => [`node-${index}`, node]))
		},
		sources: {}
	};
}

function createText(formulas: string[]): DocumentNode {
	const content = formulas.map((tex) => ({ type: 'math' as const, tex }));
	return { type: 'text', blocks: [{ id: 'paragraph', type: 'paragraph', content }] };
}

describe('document formulas', () => {
	beforeEach(() => void vi.spyOn(performance, 'now').mockReturnValue(0));
	afterEach(() => void vi.restoreAllMocks());

	it('collects every distinct formula with its uses', () => {
		const document = createDocument([
			{ type: 'heading', content: [{ type: 'math', tex: 'x' }] },
			{ type: 'formula', tex: 'x', caption: [{ type: 'math', tex: 'y' }] },
			{ type: 'formula', tex: ' ' },
			createText(['x', 'z'])
		]);

		expect(listFormulaUses(document)).toEqual([
			{ tex: 'x', display: 'inline', count: 2 },
			{ tex: 'x', display: 'block', count: 1 },
			{ tex: 'y', display: 'inline', count: 1 },
			{ tex: 'z', display: 'inline', count: 1 }
		]);
	});

	it('leaves out formulas that cannot be rendered', async () => {
		const document = createDocument([createText(['x', '\\foo'])]);

		const resolve = createFormulaResolver(await renderDocumentFormulas(document));

		expect(resolve('x', 'inline')?.children).toHaveLength(1);
		expect(resolve('x', 'block')).toBeUndefined();
		expect(resolve('\\foo', 'inline')).toBeUndefined();
	});

	it('stops rendering once the sources of a document exceed its budget', async () => {
		const formulas = Array.from(
			{ length: 40 },
			(_, index) => `\\text{${`${index}`.padEnd(1993, 'x')}}`
		);

		const rendered = await renderDocumentFormulas(createDocument([createText(formulas)]));

		expect(rendered.size).toBe(30);
	});

	it('leaves out a formula whose repetitions exceed the budget', async () => {
		const large = 'y'.repeat(1000);
		const repeated = Array.from({ length: 200 }, () => large);

		const rendered = await renderDocumentFormulas(
			createDocument([createText(repeated), createText(['z'])])
		);

		expect([...rendered.keys()]).toEqual(['inline:z']);
	});

	it('stops once the elements of a document are used up', async () => {
		const grids = Array.from({ length: 8 }, (_, index) => ({
			type: 'formula' as const,
			tex: `\\begin{matrix}${'&'.repeat(180)}${'\\\\1'.repeat(99)}\\end{matrix}%${index}`
		}));

		const examined = await examineDocumentFormulas(createDocument([...grids, createText(['z'])]));

		expect(examined.size).toBe(9);
		expect([...examined.values()].filter((result) => result?.formula)).toHaveLength(2);
		expect(examined.get('inline:z')).toBeUndefined();
	});

	it('stops when it is cancelled', async () => {
		const document = createDocument([createText(['a', 'b'])]);

		const examined = await examineDocumentFormulas(document, AbortSignal.abort());

		expect([...examined.values()]).toEqual([undefined, undefined]);
	});
});
