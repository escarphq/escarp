// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import type { ArticleDocument, Inline } from '#lib/features/documents/types.ts';
import { describeDuplicateBlocker, duplicateNodes } from './duplicate.ts';

const wide = { x: 0, y: 0, width: 100, height: 40, z: 0 };

const document: ArticleDocument = {
	schema: 1,
	root: 'article',
	nodes: {
		article: {
			type: 'article',
			children: ['removed', 'shape'],
			layouts: { wide: { mode: 'free', width: 1200, height: 800 } }
		},
		removed: { type: 'redacted', frames: { wide } },
		shape: { type: 'shape', shape: 'rectangle', fill: '#000000', frames: { wide } }
	},
	sources: {}
};

function createFormula(caption: Inline[]) {
	return { type: 'formula', tex: 'x^2', alt: 'x squared', caption, frames: { wide } };
}

describe('describeDuplicateBlocker', () => {
	it('refuses to duplicate removed content', () => {
		expect(describeDuplicateBlocker(document, ['removed'])).toBeDefined();
		expect(describeDuplicateBlocker(document, ['removed', 'shape'])).toBeDefined();
		expect(describeDuplicateBlocker(document, ['shape'])).toBeUndefined();
	});

	it('copies formulas with fresh citation ids', () => {
		const formula = createFormula([
			{ type: 'text', text: 'Proof ', marks: [{ type: 'strong' }] },
			{ type: 'math', tex: 'x' },
			{ type: 'citation', id: 'citation', sources: ['source'] }
		]);
		const nodes = { ...document.nodes, shape: formula };

		const [operation] = duplicateNodes({ ...document, nodes }, ['shape'], () => 'fresh');

		expect(describeDuplicateBlocker({ ...document, nodes }, ['shape'])).toBeUndefined();
		expect(operation.nodes.fresh).toMatchObject({
			tex: 'x^2',
			alt: 'x squared',
			caption: [{ type: 'text' }, { type: 'math', tex: 'x' }, { id: 'fresh' }]
		});
	});

	it.each<Inline>([
		{ type: 'widget' },
		{ type: 'redaction' },
		{ type: 'math', tex: 'x', origin: 'imported' },
		{ type: 'text', text: 'a', marks: [{ type: 'glow' }] }
	])('refuses to copy a formula whose caption contains %j', (inline) => {
		const nodes = { ...document.nodes, shape: createFormula([inline]) };

		expect(describeDuplicateBlocker({ ...document, nodes }, ['shape'])).toBeDefined();
	});
});

describe('duplicateNodes', () => {
	it('copies a figure with its image settings and a caption with new citation ids', () => {
		const crop = { x: 0.1, y: 0.2, width: 0.5, height: 0.4 };
		const figure = {
			type: 'figure',
			media: 'media-1',
			alt: 'A ridge',
			caption: [
				{ type: 'text', text: 'Ridge ' },
				{ type: 'citation', id: 'citation-1', sources: ['source-1'] }
			],
			crop,
			fit: 'contain',
			frames: { wide }
		};
		const source: ArticleDocument = {
			...document,
			nodes: {
				...document.nodes,
				article: { ...document.nodes.article, children: ['figure'] },
				figure
			}
		};
		let counter = 0;

		const [operation] = duplicateNodes(source, ['figure'], () => `new-${(counter += 1)}`);

		const copy = operation.nodes[operation.nodeId];
		expect(copy).toMatchObject({
			type: 'figure',
			media: 'media-1',
			alt: 'A ridge',
			crop,
			fit: 'contain'
		});
		expect(copy.caption).toEqual([
			{ type: 'text', text: 'Ridge ' },
			{ type: 'citation', id: 'new-2', sources: ['source-1'] }
		]);
		expect(describeDuplicateBlocker(source, ['figure'])).toBeUndefined();
	});
});
