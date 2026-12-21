// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { buildDocumentTree } from '#lib/features/documents/tree.ts';
import type { ArticleDocument, NodeStyle } from '#lib/features/documents/types.ts';
import { checkStyles } from './style-diagnostics.ts';

interface Styles {
	article?: NodeStyle;
	group?: NodeStyle;
	text?: NodeStyle;
}

function check({ article, group, text }: Styles): string[] {
	const document: ArticleDocument = {
		schema: 1,
		root: 'article',
		nodes: {
			article: { type: 'article', children: ['group'], style: article },
			group: { type: 'group', children: ['text'], style: group },
			text: { type: 'text', blocks: [], style: text }
		},
		sources: {}
	};
	return checkStyles(document, buildDocumentTree(document)).map(
		({ id, severity }) => `${severity} ${id}`
	);
}

const GRAY_TEXT: NodeStyle = { typography: { color: '#949494' } };

describe('checkStyles', () => {
	it('warns about weak contrast to the nearest background', () => {
		expect(check({ article: { background: { color: '#ffffff' } }, text: GRAY_TEXT })).toEqual([
			'warning text-contrast:text'
		]);
		expect(
			check({
				article: { background: { color: '#ffffff' } },
				group: { background: { color: '#000000' } },
				text: GRAY_TEXT
			})
		).toEqual([]);
	});

	it('accepts a lower contrast for large text', () => {
		const text = { typography: { color: '#949494', size: 24 } };
		expect(check({ article: { background: { color: '#ffffff' } }, text })).toEqual([]);
	});

	it('looks through translucent layers and at the worst gradient stop', () => {
		const gradient = {
			type: 'linear' as const,
			angle: 0,
			stops: [
				{ color: '#ffffff', position: 0 },
				{ color: '#333333', position: 1 }
			]
		};
		const text = { typography: { color: '#111111' } };
		expect(check({ article: { background: { gradient } }, text })).toEqual([
			'warning text-contrast:text'
		]);
		expect(
			check({
				article: { background: { color: '#ffffff' } },
				group: { background: { color: '#00000010' } },
				text
			})
		).toEqual([]);
	});

	it('notes text colors without an opaque background', () => {
		expect(check({ text: GRAY_TEXT })).toEqual(['info text-without-background:text']);
	});

	it('does not judge text on images', () => {
		const background = { color: '#ffffff', image: { media: 'a', fit: 'cover' as const } };
		expect(check({ group: { background }, text: GRAY_TEXT })).toEqual([]);
	});

	it('warns about small text', () => {
		expect(check({ text: { typography: { size: 11 } } })).toEqual(['warning small-text:text']);
		expect(check({ text: { typography: { size: 12 } } })).toEqual([]);
	});
});
