// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { applyTransaction } from '#lib/features/documents/operations.ts';
import type { ArticleDocument, DocumentNode } from '#lib/features/documents/types.ts';
import { PLACEMENT_GAP, placeInsertion, type Insertion } from './placement.ts';

function createDocument(article: Partial<DocumentNode> = {}): ArticleDocument {
	return {
		schema: 1,
		root: 'article',
		nodes: {
			article: {
				type: 'article',
				children: ['title', 'body', 'badge'],
				layouts: {
					wide: { mode: 'free', width: 1200, height: 900 },
					compact: { mode: 'free', width: 360, height: 1400 }
				},
				...article
			},
			title: {
				type: 'heading',
				content: [{ type: 'text', text: 'Granite' }],
				frames: {
					wide: { x: 64, y: 96, width: 600, height: 72, z: 2 },
					compact: { x: 16, y: 16, width: 328, height: 72, z: 0 }
				}
			},
			body: {
				type: 'text',
				blocks: [{ id: 'paragraph', type: 'paragraph', content: [] }],
				frames: {
					wide: { x: 64, y: 184, width: 600, height: 600, z: 2 },
					compact: { x: 16, y: 100, width: 328, height: 1200, z: 1 }
				}
			},
			badge: {
				type: 'shape',
				shape: 'rectangle',
				fill: '#000000',
				frames: {
					wide: { x: 800, y: 700, width: 200, height: 100, rotation: 90, z: 5 },
					compact: { x: 16, y: 1300, width: 100, height: 20, z: 2 }
				}
			}
		},
		sources: {}
	};
}

const TEXT_INSERTION: Insertion = {
	label: 'Insert text',
	nodeId: 'new-text',
	nodes: {
		'new-text': {
			type: 'text',
			blocks: [{ id: 'new-paragraph', type: 'paragraph', content: [] }]
		}
	},
	placed: [{ id: 'new-text', measure: ({ width }) => ({ width, height: 96 }) }]
};

const SECTION_INSERTION: Insertion = {
	label: 'Insert section',
	nodeId: 'new-section',
	nodes: {
		'new-section': { type: 'section', children: ['new-heading'] },
		'new-heading': { type: 'heading', content: [{ type: 'text', text: 'New section' }] }
	},
	placed: [{ id: 'new-heading', measure: ({ width }) => ({ width, height: 48 }) }]
};

describe('placeInsertion', () => {
	it('appends the node to the article and places it below every frame in the content column', () => {
		const document = createDocument();
		const transaction = placeInsertion(document, TEXT_INSERTION);
		const { document: next } = applyTransaction(document, transaction);

		expect(transaction.label).toBe('Insert text');
		expect(next.nodes.article.children).toEqual(['title', 'body', 'badge', 'new-text']);
		expect(next.nodes['new-text'].frames).toEqual({
			wide: { x: 64, y: 850 + PLACEMENT_GAP, width: 600, height: 96, z: 6 },
			compact: { x: 16, y: 1320 + PLACEMENT_GAP, width: 328, height: 96, z: 3 }
		});
	});

	it('extends the canvas height while keeping the bottom margin', () => {
		const document = createDocument();
		const { document: next } = applyTransaction(document, placeInsertion(document, TEXT_INSERTION));

		expect(next.nodes.article.layouts).toEqual({
			wide: { mode: 'free', width: 1200, height: 874 + 96 + 50 },
			compact: { mode: 'free', width: 360, height: 1344 + 96 + 80 }
		});
	});

	it('never moves nodes that are already placed', () => {
		const document = createDocument();
		const { document: next } = applyTransaction(
			document,
			placeInsertion(document, SECTION_INSERTION)
		);

		for (const id of ['title', 'body', 'badge']) {
			expect(next.nodes[id]).toEqual(document.nodes[id]);
		}
	});

	it('frames only the placeable nodes of a nested insertion', () => {
		const document = createDocument();
		const { document: next } = applyTransaction(
			document,
			placeInsertion(document, SECTION_INSERTION)
		);

		expect(next.nodes['new-section']).toEqual({ type: 'section', children: ['new-heading'] });
		expect(next.nodes['new-heading'].frames).toMatchObject({
			wide: { x: 64, width: 600, height: 48 },
			compact: { x: 16, width: 328, height: 48 }
		});
	});

	it('adds no frames for inherited layouts or documents without free layouts', () => {
		const inherited = createDocument({
			layouts: { wide: { mode: 'free', width: 1200, height: 900 } }
		});
		const placed = applyTransaction(inherited, placeInsertion(inherited, TEXT_INSERTION));
		expect(Object.keys(placed.document.nodes['new-text'].frames as object)).toEqual(['wide']);

		const flow = createDocument({ layouts: undefined });
		const transaction = placeInsertion(flow, TEXT_INSERTION);
		const { document: next } = applyTransaction(flow, transaction);
		expect(transaction.operations).toHaveLength(1);
		expect(next.nodes['new-text']).toEqual(TEXT_INSERTION.nodes['new-text']);
	});

	it('keeps the canvas height when the new node already fits', () => {
		const document = createDocument({
			layouts: { wide: { mode: 'free', width: 1200, height: 4000 } }
		});
		const transaction = placeInsertion(document, TEXT_INSERTION);

		expect(transaction.operations.map((operation) => operation.type)).toEqual(['insertNode']);
	});

	it('preserves unknown layout fields when it grows the canvas', () => {
		const document = createDocument({
			layouts: { wide: { mode: 'free', width: 1200, height: 900, future: true }, extra: 1 }
		});
		const { document: next } = applyTransaction(document, placeInsertion(document, TEXT_INSERTION));

		expect(next.nodes.article.layouts).toEqual({
			wide: { mode: 'free', width: 1200, height: 1020, future: true },
			extra: 1
		});
	});

	it('undoes the whole insertion as one transaction', () => {
		const document = createDocument();
		const { document: next, inverse } = applyTransaction(
			document,
			placeInsertion(document, SECTION_INSERTION)
		);

		expect(applyTransaction(next, inverse).document).toEqual(document);
	});
});
