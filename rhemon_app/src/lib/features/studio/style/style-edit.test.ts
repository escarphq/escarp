// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { applyTransaction } from '#lib/features/documents/operations.ts';
import type { ArticleDocument, DocumentNode, NodeStyle } from '#lib/features/documents/types.ts';
import {
	changeStyleGroup,
	CLEARED_TYPOGRAPHY,
	clearStyleGroups,
	patchBackgroundImage,
	patchShadow,
	patchTypography,
	replaceBackgroundMedia,
	shareValue
} from './style-edit.ts';

function createDocument(style?: NodeStyle, other: DocumentNode[] = []): ArticleDocument {
	return {
		schema: 1,
		root: 'article',
		nodes: {
			article: {
				type: 'article',
				children: ['text', ...other.map((_, index) => `other-${index}`)]
			},
			text: { type: 'text', blocks: [], ...(style ? { style } : {}) },
			...Object.fromEntries(other.map((node, index) => [`other-${index}`, node]))
		},
		sources: {}
	};
}

describe('changeStyleGroup', () => {
	it('keeps unknown fields at every level', () => {
		const document = createDocument({ typography: { size: 20, future: 1 }, glow: true });
		const transaction = changeStyleGroup(document, ['text'], 'typography', (current) =>
			patchTypography(current, { size: 24 })
		);

		expect(applyTransaction(document, transaction).document.nodes.text.style).toEqual({
			typography: { size: 24, future: 1 },
			glow: true
		});
	});

	it('removes the style with its last group', () => {
		const document = createDocument({ typography: { size: 20 } });
		const transaction = changeStyleGroup(document, ['text'], 'typography', (current) =>
			patchTypography(current, CLEARED_TYPOGRAPHY)
		);

		expect(applyTransaction(document, transaction).document.nodes.text).not.toHaveProperty('style');
	});

	it('omits default values', () => {
		const document = createDocument({ padding: 8, radius: 4 });
		const transaction = changeStyleGroup(document, ['text'], 'padding', () => 0);

		expect(applyTransaction(document, transaction).document.nodes.text.style).toEqual({
			radius: 4
		});
		expect(patchShadow({ x: 0, y: 0, blur: 4, color: '#000000' }, { spread: 0 })).toEqual({
			x: 0,
			y: 0,
			blur: 4,
			color: '#000000'
		});
		expect(
			patchBackgroundImage({ media: 'a', fit: 'cover', x: 0.2 }, { x: 0.5, opacity: 1 })
		).toEqual({ media: 'a', fit: 'cover' });
	});

	it('skips unchanged, missing and unsuitable nodes', () => {
		const document = createDocument({ padding: 8 }, [{ type: 'figure', media: 'a', alt: '' }]);
		const ids = ['text', 'other-0', 'gone'];

		expect(changeStyleGroup(document, ids, 'padding', () => 8).operations).toEqual([]);
	});
});

describe('clearStyleGroups', () => {
	it('clears several groups in one operation', () => {
		const document = createDocument({
			padding: 8,
			radius: 4,
			border: { color: '#000000', width: 1 }
		});
		const { operations } = clearStyleGroups(document, ['text'], ['radius', 'padding']);

		expect(operations).toHaveLength(1);
		expect(applyTransaction(document, { label: '', operations }).document.nodes.text.style).toEqual(
			{ border: { color: '#000000', width: 1 } }
		);
	});
});

describe('replaceBackgroundMedia', () => {
	it('starts with a covering image and keeps settings except the focus', () => {
		expect(replaceBackgroundMedia(undefined, 'new')).toEqual({
			image: { media: 'new', fit: 'cover' }
		});
		expect(
			replaceBackgroundMedia(
				{ color: '#ffffff', image: { media: 'old', fit: 'tile', scale: 0.5, x: 0.1 } },
				'new'
			)
		).toEqual({ color: '#ffffff', image: { media: 'new', fit: 'tile', scale: 0.5 } });
	});
});

describe('shareValue', () => {
	it('tells shared, unset and mixed values apart', () => {
		expect(shareValue([4, 4])).toEqual({ value: 4, mixed: false });
		expect(shareValue([undefined, undefined])).toEqual({ value: undefined, mixed: false });
		expect(shareValue([4, undefined])).toEqual({ value: undefined, mixed: true });
		expect(shareValue([{ a: 1 }, { a: 1 }])).toEqual({ value: { a: 1 }, mixed: false });
	});
});
