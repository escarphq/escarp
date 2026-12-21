// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { applyTransaction } from '#lib/features/documents/operations.ts';
import { buildDocumentTree, listReadingOrder } from '#lib/features/documents/tree.ts';
import type { ArticleDocument } from '#lib/features/documents/types.ts';
import { countSourceCitations, planSourceRemoval } from './source-removal.ts';
import { listSourceUsage } from './source-usage.ts';

const text = (value: string) => ({ type: 'text', text: value });
const cite = (id: string, ...sources: string[]) => ({ type: 'citation', id, sources });

function createDocument(): ArticleDocument {
	return {
		schema: 1,
		root: 'article',
		nodes: {
			article: {
				type: 'article',
				children: ['title', 'body', 'table', 'chart', 'facts']
			},
			title: { type: 'heading', content: [text('Granite'), cite('c0', 'book')] },
			body: {
				type: 'text',
				blocks: [
					{ id: 'p', type: 'paragraph', content: [text('One.'), cite('c1', 'book', 'web')] },
					{
						id: 'q',
						type: 'quote',
						content: [text('Hard.')],
						attribution: [cite('c2', 'book')]
					},
					{ id: 'l', type: 'list', items: [{ id: 'i', content: [cite('c3', 'book')] }] },
					{ id: 'u', type: 'widget', content: [cite('c9', 'book')] }
				]
			},
			table: {
				type: 'table',
				caption: [cite('c4', 'book')],
				columns: [{}],
				rows: [{ cells: [{ id: 'cell', content: [text('Quartz'), cite('c5', 'book')] }] }]
			},
			chart: { type: 'chart', chart: 'bar', caption: [text('Sizes'), cite('c6', 'web')] },
			facts: {
				type: 'facts',
				entries: [{ id: 'f', label: [text('Kind')], value: [cite('c7', 'book')] }]
			}
		},
		sources: {
			book: { csl: { type: 'book', title: 'Rocks' } },
			web: { csl: { type: 'webpage', title: 'Stones' } },
			gone: { redacted: true }
		}
	};
}

describe('removing a source', () => {
	it('removes its citations from every content that can carry them', () => {
		const document = createDocument();
		expect(countSourceCitations(document, 'book')).toBe(7);

		const operations = planSourceRemoval(document, 'book') ?? [];
		const { document: next, inverse } = applyTransaction(document, { label: '', operations });

		expect(Object.keys(next.sources)).toEqual(['web', 'gone']);
		expect(countSourceCitations(next, 'book')).toBe(0);
		expect(next.nodes.title.content).toEqual([text('Granite')]);
		expect(next.nodes.body.blocks).toEqual([
			{ id: 'p', type: 'paragraph', content: [text('One.'), cite('c1', 'web')] },
			{ id: 'q', type: 'quote', content: [text('Hard.')] },
			{ id: 'l', type: 'list', items: [{ id: 'i', content: [] }] },
			{ id: 'u', type: 'widget', content: [cite('c9', 'book')] }
		]);
		expect(next.nodes.table.caption).toBeUndefined();
		expect(next.nodes.table.rows).toEqual([{ cells: [{ id: 'cell', content: [text('Quartz')] }] }]);
		expect(next.nodes.facts.entries).toEqual([{ id: 'f', label: [text('Kind')], value: [] }]);
		expect(next.nodes.chart).toBe(document.nodes.chart);
		expect(applyTransaction(next, inverse).document).toEqual(document);
	});

	it('removes an uncited source alone', () => {
		const document = createDocument();
		document.sources.spare = { csl: { type: 'book', title: 'Spare' } };

		expect(planSourceRemoval(document, 'spare')).toEqual([
			{ type: 'setSource', sourceId: 'spare', source: undefined }
		]);
	});

	it('refuses removed and missing sources', () => {
		const document = createDocument();
		expect(planSourceRemoval(document, 'gone')).toBeUndefined();
		expect(planSourceRemoval(document, 'unknown')).toBeUndefined();
	});
});

describe('source usage', () => {
	it('counts citations and lists the citing elements in reading order', () => {
		const document = createDocument();
		const usage = listSourceUsage(
			document,
			listReadingOrder(document, buildDocumentTree(document))
		);

		expect(usage.get('book')).toEqual({
			count: 7,
			nodeIds: ['title', 'body', 'table', 'facts']
		});
		expect(usage.get('web')).toEqual({ count: 2, nodeIds: ['body', 'chart'] });
		expect(usage.has('gone')).toBe(false);
	});
});
