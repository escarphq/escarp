// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import type { ArticleDocument } from '#lib/features/documents/types.ts';
import { describeDuplicateBlocker } from './duplicate.ts';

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

describe('describeDuplicateBlocker', () => {
	it('refuses to duplicate removed content', () => {
		expect(describeDuplicateBlocker(document, ['removed'])).toBeDefined();
		expect(describeDuplicateBlocker(document, ['removed', 'shape'])).toBeDefined();
		expect(describeDuplicateBlocker(document, ['shape'])).toBeUndefined();
	});
});
