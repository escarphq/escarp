// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { MAX_STYLE_PRESETS } from '#lib/features/documents/limits.ts';
import { applyTransaction, type Transaction } from '#lib/features/documents/operations.ts';
import type {
	ArticleDocument,
	DocumentNode,
	NodeStyle,
	StylePreset
} from '#lib/features/documents/types.ts';
import {
	applyStylePreset,
	canCreateStylePreset,
	countStylePresetUses,
	createStylePreset,
	deleteStylePreset,
	detachStylePresets,
	readStyleLink,
	readStylePresets,
	renameStylePreset,
	resetToStylePresets,
	suggestStylePresetName,
	updateStylePreset
} from './style-presets.ts';

const CARD_STYLE: NodeStyle = {
	typography: { size: 20 },
	background: { color: '#ffeedd' },
	border: { color: '#112233', width: 2 },
	padding: 12
};

const CARD: StylePreset = { id: 'card', name: 'Card', style: CARD_STYLE, note: 'kept' };

function createDocument(
	nodes: Record<string, DocumentNode>,
	presets: StylePreset[] = [CARD]
): ArticleDocument {
	return {
		schema: 1,
		root: 'article',
		nodes: {
			article: {
				type: 'article',
				children: Object.keys(nodes),
				...(presets.length > 0 ? { stylePresets: presets } : {})
			},
			...nodes
		},
		sources: {}
	};
}

function text(style?: NodeStyle, stylePreset?: string): DocumentNode {
	return {
		type: 'text',
		blocks: [],
		...(style ? { style } : {}),
		...(stylePreset ? { stylePreset } : {})
	};
}

function apply(document: ArticleDocument, transaction: Transaction): ArticleDocument {
	return applyTransaction(document, transaction).document;
}

describe('style links', () => {
	it('compare only the parts of a style that the element accepts', () => {
		const document = createDocument({
			intro: text({ ...CARD_STYLE, extra: true }, 'card'),
			box: {
				type: 'shape',
				shape: 'ellipse',
				fill: '#000000',
				style: { border: { color: '#112233', width: 2 } },
				stylePreset: 'card'
			},
			tweaked: text({ ...CARD_STYLE, padding: 4 }, 'card'),
			plain: text(CARD_STYLE)
		});

		expect(readStyleLink(document, document.nodes.intro)).toEqual({
			preset: CARD,
			modified: false
		});
		expect(readStyleLink(document, document.nodes.box)?.modified).toBe(false);
		expect(readStyleLink(document, document.nodes.tweaked)?.modified).toBe(true);
		expect(readStyleLink(document, document.nodes.plain)).toBeUndefined();
		expect(countStylePresetUses(document)).toEqual(new Map([['card', 3]]));
	});

	it('ignore background images, which only elements own', () => {
		const image = { media: 'media', fit: 'cover' } as const;
		const document = createDocument({
			intro: text({ ...CARD_STYLE, background: { color: '#ffeedd', image } }, 'card')
		});

		expect(readStyleLink(document, document.nodes.intro)?.modified).toBe(false);
	});
});

describe('creating a style', () => {
	it('stores the style of the element, links it and is undone in one step', () => {
		const image = { media: 'media', fit: 'cover' } as const;
		const document = createDocument(
			{ intro: text({ ...CARD_STYLE, background: { color: '#ffeedd', image } }) },
			[]
		);
		const transaction = createStylePreset(document, 'intro', '  Pull\u2066 quote ', () => 'new');
		const { document: created, inverse } = applyTransaction(document, transaction);

		expect(readStylePresets(created)).toEqual([
			{ id: 'new', name: 'Pull quote', style: CARD_STYLE }
		]);
		expect(created.nodes.intro.stylePreset).toBe('new');
		expect(created.nodes.intro.style).toEqual(document.nodes.intro.style);
		expect(apply(created, inverse)).toEqual(document);
	});

	it('refuses invalid names and documents that are full', () => {
		const full = createDocument(
			{ intro: text() },
			Array.from({ length: MAX_STYLE_PRESETS }, (_, index) => ({
				id: `preset-${index}`,
				name: `Style ${index + 1}`,
				style: {}
			}))
		);
		const empty = createDocument({ intro: text() }, []);

		expect(canCreateStylePreset(full)).toBe(false);
		expect(createStylePreset(full, 'intro', 'Card', () => 'new').operations).toEqual([]);
		expect(createStylePreset(empty, 'intro', '\u200b ', () => 'new').operations).toEqual([]);
		expect(suggestStylePresetName(full)).toBe(`Style ${MAX_STYLE_PRESETS + 1}`);
	});
});

describe('applying a style', () => {
	it('sets the accepted parts and the link on every selected element at once', () => {
		const image = { media: 'media', fit: 'tile' } as const;
		const document = createDocument({
			intro: text({ radius: 4, glow: 1 }),
			box: {
				type: 'shape',
				shape: 'rectangle',
				fill: '#000000',
				style: { background: { image } }
			},
			section: { type: 'section', children: [] }
		});
		const transaction = applyStylePreset(document, ['intro', 'box', 'section'], 'card');
		const applied = apply(document, transaction);

		expect(applied.nodes.intro.style).toEqual({ ...CARD_STYLE, glow: 1 });
		expect(applied.nodes.box.style).toEqual({
			background: { image },
			border: CARD_STYLE.border
		});
		expect(applied.nodes.intro.stylePreset).toBe('card');
		expect(applied.nodes.box.stylePreset).toBe('card');
		expect(applied.nodes.section).toEqual(document.nodes.section);
	});

	it('resets modified elements to their own style', () => {
		const document = createDocument({
			tweaked: text({ ...CARD_STYLE, padding: 4 }, 'card'),
			plain: text({ padding: 4 })
		});
		const reset = apply(document, resetToStylePresets(document, ['tweaked', 'plain']));

		expect(reset.nodes.tweaked.style).toEqual(CARD_STYLE);
		expect(reset.nodes.plain).toEqual(document.nodes.plain);
	});

	it('detaches elements and keeps their style', () => {
		const document = createDocument({ intro: text(CARD_STYLE, 'card') });
		const detached = apply(document, detachStylePresets(document, ['intro']));

		expect(detached.nodes.intro).toEqual(text(CARD_STYLE));
	});
});

describe('updating a style', () => {
	it('carries the change to linked elements that still follow the style', () => {
		const changed = { ...CARD_STYLE, padding: 24, border: { color: '#445566', width: 2 } };
		const document = createDocument({
			source: text(changed, 'card'),
			follower: {
				type: 'shape',
				shape: 'rectangle',
				fill: '#000000',
				style: { border: CARD_STYLE.border, glow: 1 },
				stylePreset: 'card'
			},
			tweaked: text({ ...CARD_STYLE, radius: 8 }, 'card'),
			unlinked: text(CARD_STYLE)
		});
		const transaction = updateStylePreset(document, 'source');
		const { document: updated, inverse } = applyTransaction(document, transaction);

		expect(readStylePresets(updated)).toEqual([{ ...CARD, style: changed }]);
		expect(updated.nodes.follower.style).toEqual({ border: changed.border, glow: 1 });
		expect(updated.nodes.tweaked).toEqual(document.nodes.tweaked);
		expect(readStyleLink(updated, updated.nodes.tweaked)?.modified).toBe(true);
		expect(updated.nodes.unlinked).toEqual(document.nodes.unlinked);
		expect(apply(updated, inverse)).toEqual(document);
	});

	it('keeps the parts of the style that the source element cannot carry', () => {
		const document = createDocument({
			source: {
				type: 'shape',
				shape: 'ellipse',
				fill: '#000000',
				style: { border: { color: '#445566', width: 6 } },
				stylePreset: 'card'
			}
		});
		const updated = apply(document, updateStylePreset(document, 'source'));

		expect(readStylePresets(updated)[0].style).toEqual({
			...CARD_STYLE,
			border: { color: '#445566', width: 6 }
		});
	});
});

describe('managing styles', () => {
	it('renames a style only to a valid new name', () => {
		const document = createDocument({});

		expect(apply(document, renameStylePreset(document, 'card', ' Quote ')).nodes.article).toEqual({
			type: 'article',
			children: [],
			stylePresets: [{ ...CARD, name: 'Quote' }]
		});
		expect(renameStylePreset(document, 'card', '   ').operations).toEqual([]);
		expect(renameStylePreset(document, 'card', 'Card').operations).toEqual([]);
	});

	it('deletes a style with every link to it and keeps the styles of elements', () => {
		const other: StylePreset = { id: 'other', name: 'Other', style: {} };
		const document = createDocument(
			{ intro: text(CARD_STYLE, 'card'), box: text(undefined, 'other') },
			[CARD, other]
		);
		const deleted = apply(document, deleteStylePreset(document, 'card'));

		expect(readStylePresets(deleted)).toEqual([other]);
		expect(deleted.nodes.intro).toEqual(text(CARD_STYLE));
		expect(deleted.nodes.box.stylePreset).toBe('other');

		const last = apply(deleted, deleteStylePreset(deleted, 'other'));
		expect(last.nodes.article).not.toHaveProperty('stylePresets');
	});
});
