// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { remintElementIds } from './element-ids.ts';
import type { DocumentNode } from './types.ts';

function collectIds(value: unknown, ids: string[] = []): string[] {
	if (Array.isArray(value)) value.forEach((entry) => collectIds(entry, ids));
	else if (typeof value === 'object' && value !== null) {
		for (const [key, entry] of Object.entries(value)) {
			if (key === 'id' && typeof entry === 'string') ids.push(entry);
			else collectIds(entry, ids);
		}
	}
	return ids;
}

const CITATION = { type: 'citation', id: 'citation', sources: ['source'] };

const NODES: DocumentNode[] = [
	{ type: 'heading', content: [CITATION] },
	{ type: 'figure', media: 'media', alt: '', caption: [{ ...CITATION, id: 'caption' }] },
	{
		type: 'text',
		blocks: [
			{ id: 'paragraph', type: 'paragraph', content: [{ ...CITATION, id: 'inline' }] },
			{
				id: 'list',
				type: 'list',
				ordered: true,
				items: [{ id: 'item', content: [{ ...CITATION, id: 'item-citation' }] }]
			}
		]
	},
	{
		type: 'facts',
		entries: [
			{ id: 'entry', label: [{ ...CITATION, id: 'label' }], value: [{ ...CITATION, id: 'value' }] }
		]
	},
	{
		type: 'table',
		caption: [{ ...CITATION, id: 'table-caption' }],
		columns: [{}],
		rows: [{ cells: [{ id: 'cell', content: [{ ...CITATION, id: 'cell-citation' }] }] }]
	}
];

describe('element identifiers', () => {
	it('replaces every element id and keeps sources and media', () => {
		let next = 0;
		for (const node of NODES) {
			const original = collectIds(node);
			const copy = remintElementIds(node, () => `fresh-${(next += 1)}`);
			const fresh = collectIds(copy);
			expect(fresh).toHaveLength(original.length);
			expect(fresh.filter((id) => original.includes(id))).toEqual([]);
			expect(JSON.stringify(copy).replace(/"id":"[^"]*"/g, '')).toBe(
				JSON.stringify(node).replace(/"id":"[^"]*"/g, '')
			);
		}
	});
});
