// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { resolveLayout } from '#lib/features/documents/layout.ts';
import { applyTransaction } from '#lib/features/documents/operations.ts';
import { buildDocumentTree } from '#lib/features/documents/tree.ts';
import type { ArticleDocument } from '#lib/features/documents/types.ts';
import { listStackingOrder, placeLayers, restackLayers, shiftLayers } from './layers.ts';

const WIDE_LAYOUT = { mode: 'free', width: 1200, height: 1000 };

function frame(z: number) {
	return { wide: { x: 0, y: 0, width: 10, height: 10, z } };
}

function createDocument(): ArticleDocument {
	return {
		schema: 1,
		root: 'article',
		nodes: {
			article: {
				type: 'article',
				children: ['title', 'backdrop', 'body', 'timeline'],
				layouts: { wide: WIDE_LAYOUT }
			},
			title: { type: 'heading', content: [], frames: frame(2) },
			backdrop: { type: 'shape', shape: 'rectangle', fill: '#000000', frames: frame(0) },
			body: { type: 'section', children: ['body-heading', 'body-text'] },
			'body-heading': { type: 'heading', content: [], frames: frame(2) },
			'body-text': { type: 'text', blocks: [], frames: frame(1) },
			timeline: { type: 'timeline', frames: frame(5) }
		},
		sources: {}
	};
}

const layout = resolveLayout(createDocument().nodes.article, 'wide')!;
const ALL: ReadonlySet<string> = new Set(Object.keys(createDocument().nodes));

describe('listStackingOrder', () => {
	it('orders placeable nodes by z and then by reading order', () => {
		const document = createDocument();

		expect(listStackingOrder(document, buildDocumentTree(document), layout, ALL)).toEqual([
			'backdrop',
			'body-text',
			'title',
			'body-heading',
			'timeline'
		]);
	});

	it('only stacks the members of one layout container', () => {
		const document = createDocument();
		const members = new Set(['title', 'backdrop']);

		expect(listStackingOrder(document, buildDocumentTree(document), layout, members)).toEqual([
			'backdrop',
			'title'
		]);
	});
});

describe('shiftLayers', () => {
	const order = ['a', 'b', 'c', 'd'];

	it('moves a selection one step forward or backward as a group', () => {
		expect(shiftLayers(order, new Set(['a', 'b']), 'forward')).toEqual(['c', 'a', 'b', 'd']);
		expect(shiftLayers(order, new Set(['c', 'd']), 'backward')).toEqual(['a', 'c', 'd', 'b']);
		expect(shiftLayers(order, new Set(['d']), 'forward')).toEqual(order);
	});

	it('moves a selection to the front or back and keeps its relative order', () => {
		expect(shiftLayers(order, new Set(['a', 'c']), 'front')).toEqual(['b', 'd', 'a', 'c']);
		expect(shiftLayers(order, new Set(['b', 'd']), 'back')).toEqual(['b', 'd', 'a', 'c']);
	});
});

describe('placeLayers', () => {
	it('places the selection next to an anchor', () => {
		const order = ['a', 'b', 'c', 'd'];

		expect(placeLayers(order, new Set(['a']), 'c', 'above')).toEqual(['b', 'c', 'a', 'd']);
		expect(placeLayers(order, new Set(['d']), 'b', 'below')).toEqual(['a', 'd', 'b', 'c']);
		expect(placeLayers(order, new Set(['d']), 'd', 'below')).toEqual(order);
	});
});

describe('restackLayers', () => {
	it('rewrites z values to the stacking position and keeps the rest of each frame', () => {
		const document = createDocument();
		const tree = buildDocumentTree(document);
		const order = shiftLayers(
			listStackingOrder(document, tree, layout, ALL),
			new Set(['backdrop']),
			'front'
		);
		const operations = restackLayers(document, order, layout);
		const { document: next, inverse } = applyTransaction(document, {
			label: 'Bring to front',
			operations
		});

		expect(operations.map((operation) => operation.nodeId)).toEqual([
			'body-text',
			'title',
			'timeline',
			'backdrop'
		]);
		expect(listStackingOrder(next, buildDocumentTree(next), layout, ALL)).toEqual(order);
		expect(next.nodes.backdrop.frames).toEqual({
			wide: { x: 0, y: 0, width: 10, height: 10, z: 4 }
		});
		expect(applyTransaction(next, inverse).document).toEqual(document);
	});
});
