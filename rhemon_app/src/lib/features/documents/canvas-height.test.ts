// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { listTooTallCanvases, measureCanvases } from './canvas-height.ts';
import { buildDocumentTree } from './tree.ts';
import type { ArticleDocument, DocumentNode, Frame, FreeLayout } from './types.ts';

function shape(frame: Partial<Frame>): DocumentNode {
	return {
		type: 'shape',
		shape: 'rectangle',
		fill: '#112233',
		frames: { wide: { x: 10, y: 0, width: 100, height: 20, z: 0, ...frame } }
	};
}

function createDocument(
	type: 'article' | 'profile',
	layout: Partial<FreeLayout>,
	element: DocumentNode
): ArticleDocument {
	return {
		schema: 1,
		root: 'root',
		nodes: {
			root: {
				type,
				children: ['element'],
				layouts: { wide: { mode: 'free', width: 1000, height: 100, ...layout } }
			},
			element
		},
		sources: {}
	};
}

function findExtent(element: DocumentNode) {
	const document = createDocument('article', {}, element);
	const canvases = measureCanvases(document, buildDocumentTree(document));
	return canvases.find(({ breakpoint }) => breakpoint === 'wide')!.extents[0];
}

function listTooTall(document: ArticleDocument) {
	return listTooTallCanvases(document, buildDocumentTree(document)).map(
		({ breakpoint, height }) => [breakpoint, height]
	);
}

describe('canvas heights', () => {
	it('reports how far an unturned box ends below its turned element', () => {
		expect(findExtent(shape({ y: 50, width: 20, height: 100, rotation: 90 }))).toMatchObject({
			bottom: 110,
			excess: 40
		});
		expect(findExtent(shape({ y: 50, width: 100, height: 20, rotation: 90 }))).toMatchObject({
			bottom: 110,
			excess: -40
		});
	});

	it('only treats unturned elements over the full width as spanning', () => {
		expect(findExtent(shape({ x: -1, width: 1001 })).spansCanvas).toBe(true);
		expect(findExtent(shape({ x: 0, width: 999 })).spansCanvas).toBe(false);
		expect(findExtent(shape({ x: 0, width: 1000, rotation: 1 })).spansCanvas).toBe(false);
	});

	it('limits articles and profiles differently', () => {
		expect(listTooTall(createDocument('article', { height: 50_000 }, shape({})))).toEqual([]);
		expect(listTooTall(createDocument('article', {}, shape({ y: 49_981 })))).toEqual([
			['medium', 50_001],
			['wide', 50_001]
		]);
		expect(listTooTall(createDocument('profile', { height: 20_000 }, shape({})))).toEqual([]);
		expect(listTooTall(createDocument('profile', { height: 20_001 }, shape({})))).toEqual([
			['medium', 20_001],
			['wide', 20_001]
		]);
	});

	it('counts narrow groups with the width they can take', () => {
		const column = { mode: 'free', width: 40, height: 1600 } as const;
		const row = { mode: 'auto', direction: 'row', gap: 0, padding: 0, align: 'start' } as const;
		const inRow = createDocument(
			'article',
			{},
			{
				type: 'group',
				children: ['column'],
				layouts: { wide: row },
				frames: { wide: { x: 0, y: 0, width: 40, height: 1600, z: 0 } }
			}
		);
		inRow.nodes.column = { type: 'group', children: [], layouts: { wide: column } };
		expect(listTooTall(inRow)).toEqual([]);

		const inFlow = createDocument('article', {}, { ...inRow.nodes.column });
		inFlow.nodes.root = { type: 'article', children: ['element'] };
		expect(listTooTall(inFlow)).toEqual([['wide', 1600]]);
	});
});
