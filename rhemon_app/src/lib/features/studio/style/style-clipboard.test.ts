// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { applyTransaction } from '#lib/features/documents/operations.ts';
import type { ArticleDocument, DocumentNode } from '#lib/features/documents/types.ts';
import { copyStyle, pasteStyle } from './style-clipboard.ts';

function paste(source: DocumentNode, target: DocumentNode): DocumentNode {
	const document: ArticleDocument = {
		schema: 1,
		root: 'article',
		nodes: { article: { type: 'article', children: ['target'] }, target },
		sources: {}
	};
	const copied = copyStyle(source);
	if (!copied) throw new Error('Nothing copied');
	return applyTransaction(document, pasteStyle(document, ['target'], copied)).document.nodes.target;
}

describe('pasteStyle', () => {
	it('replaces the style and leaves unknown fields where they were', () => {
		const source: DocumentNode = {
			type: 'text',
			blocks: [],
			style: { typography: { size: 30, sourceOnly: true }, padding: 0, shadows: [] }
		};
		const target: DocumentNode = {
			type: 'text',
			blocks: [],
			style: { typography: { weight: 700, targetOnly: true }, padding: 12, glow: 1 }
		};

		expect(paste(source, target).style).toEqual({
			typography: { size: 30, targetOnly: true },
			glow: 1
		});
	});

	it('only applies what the target type accepts', () => {
		const source: DocumentNode = {
			type: 'text',
			blocks: [],
			style: {
				background: { color: '#ffffff', image: { media: 'a', fit: 'cover' } },
				padding: 10,
				radius: 6
			}
		};
		const star: DocumentNode = { type: 'shape', shape: 'star', fill: '#123456' };

		expect(paste(source, star)).toEqual({
			...star,
			style: { background: { image: { media: 'a', fit: 'cover' } } }
		});
	});

	it('carries the fill between shapes', () => {
		const source: DocumentNode = { type: 'shape', shape: 'ellipse', fill: '#abcdef' };
		const target: DocumentNode = { type: 'shape', shape: 'star', fill: '#123456' };

		expect(paste(source, target)).toEqual({ ...target, fill: '#abcdef' });
	});

	it('cannot copy from nodes without styles', () => {
		expect(copyStyle({ type: 'section', children: [] })).toBeUndefined();
	});
});
