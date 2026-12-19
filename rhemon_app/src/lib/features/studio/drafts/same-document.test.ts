// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import type { ArticleDocument, DocumentNode } from '#lib/features/documents/types.ts';
import { isSameDocument } from './same-document.ts';

function documentWith(node: DocumentNode): ArticleDocument {
	return { schema: 1, root: 'a', nodes: { a: node }, sources: {} };
}

describe('isSameDocument', () => {
	it('ignores key order and defaults the server omits', () => {
		const sent = documentWith({
			type: 'text',
			frames: { wide: { x: 0, y: 0, width: 1, height: 1, z: 0, rotation: 0 } },
			blocks: [{ type: 'paragraph', id: 'p', content: [{ type: 'text', text: 'A', marks: [] }] }]
		});
		const stored = documentWith({
			blocks: [{ id: 'p', content: [{ text: 'A', type: 'text' }], type: 'paragraph' }],
			frames: { wide: { height: 1, width: 1, x: 0, y: 0, z: 0 } },
			type: 'text'
		});
		expect(isSameDocument(sent, stored)).toBe(true);
	});

	it('notices changed values, reordered children and unknown fields', () => {
		const base = documentWith({ type: 'article', children: ['b', 'c'] });
		expect(isSameDocument(base, documentWith({ type: 'article', children: ['c', 'b'] }))).toBe(
			false
		);
		const extended = documentWith({ type: 'article', children: ['b', 'c'], future: 0 });
		expect(isSameDocument(base, extended)).toBe(false);
	});
});
