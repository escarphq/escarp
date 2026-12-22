// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { MAX_PALETTE_SWATCHES } from '#lib/features/documents/limits.ts';
import { applyTransaction, type Operation } from '#lib/features/documents/operations.ts';
import type { ArticleDocument, Swatch } from '#lib/features/documents/types.ts';
import {
	canSaveSwatch,
	findSavedSwatch,
	readPalette,
	recolorSwatch,
	removeSwatch,
	renameSwatch,
	saveSwatch
} from './swatches.ts';

function createDocument(palette?: Swatch[]): ArticleDocument {
	return {
		schema: 1,
		root: 'article',
		nodes: {
			article: { type: 'article', children: ['box'], ...(palette ? { palette } : {}) },
			box: {
				type: 'shape',
				shape: 'rectangle',
				fill: '#C2410C',
				style: { border: { color: '#0f766e', width: 1 } }
			}
		},
		sources: {}
	};
}

function apply(document: ArticleDocument, operations: Operation[]): ArticleDocument {
	return applyTransaction(document, { label: 'test', operations }).document;
}

const SAVED: Swatch[] = [
	{ id: 'accent', color: '#c2410c', name: 'Accent', note: 'kept' },
	{ id: 'teal', color: '#0f766e' }
];

describe('document palette', () => {
	it('saves a color once and finds it regardless of case', () => {
		const empty = createDocument();
		const saved = apply(
			empty,
			saveSwatch(empty, '#C2410C', () => 'new')
		);
		expect(readPalette(saved)).toEqual([{ id: 'new', color: '#C2410C' }]);
		expect(findSavedSwatch(saved, '#c2410c')?.id).toBe('new');
		expect(saveSwatch(saved, '#c2410c', () => 'again')).toEqual([]);
	});

	it('refuses to save beyond the limit', () => {
		const full = createDocument(
			Array.from({ length: MAX_PALETTE_SWATCHES }, (_, index) => ({
				id: `s${index}`,
				color: `#0000${index.toString(16).padStart(2, '0')}`
			}))
		);
		expect(canSaveSwatch(full)).toBe(false);
		expect(saveSwatch(full, '#ffffff', () => 'new')).toEqual([]);
	});

	it('renames, clears names and keeps unknown fields', () => {
		const document = createDocument(SAVED);
		const renamed = apply(document, renameSwatch(document, 'accent', '  Brand\u2066 orange  '));
		expect(readPalette(renamed)[0]).toEqual({
			id: 'accent',
			color: '#c2410c',
			name: 'Brand orange',
			note: 'kept'
		});
		const cleared = apply(renamed, renameSwatch(renamed, 'accent', '   '));
		expect(readPalette(cleared)[0]).toEqual({ id: 'accent', color: '#c2410c', note: 'kept' });
	});

	it('removes the palette field with the last swatch', () => {
		const document = createDocument([SAVED[1]]);
		const removed = apply(document, removeSwatch(document, 'teal'));
		expect('palette' in removed.nodes.article).toBe(false);
		expect(removed.nodes.box).toEqual(document.nodes.box);
	});

	it('recolors a swatch and every use of its color in one transaction', () => {
		const document = createDocument([...SAVED, { id: 'twin', color: '#C2410C' }]);
		const recolored = apply(document, recolorSwatch(document, 'accent', '#1d4ed8'));
		expect(recolored.nodes.box).toMatchObject({ fill: '#1d4ed8' });
		expect(readPalette(recolored).map(({ id, color }) => [id, color])).toEqual([
			['accent', '#1d4ed8'],
			['teal', '#0f766e'],
			['twin', '#C2410C']
		]);
		expect(recolorSwatch(document, 'accent', '#C2410C')).toEqual([]);
	});
});
