// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { nestContents } from './contents.ts';

const entry = (id: string, level: number) => ({ id, title: id, level });

describe('nestContents', () => {
	it('places deeper headings below the preceding main heading', () => {
		expect(
			nestContents([entry('form', 2), entry('size', 3), entry('surface', 3), entry('use', 2)])
		).toEqual([
			{
				id: 'form',
				title: 'form',
				subentries: [
					{ id: 'size', title: 'size' },
					{ id: 'surface', title: 'surface' }
				]
			},
			{ id: 'use', title: 'use' }
		]);
	});

	it('keeps a list without main headings flat', () => {
		expect(nestContents([entry('size', 3), entry('surface', 3)])).toEqual([
			{ id: 'size', title: 'size' },
			{ id: 'surface', title: 'surface' }
		]);
	});

	it('accepts an empty list', () => {
		expect(nestContents([])).toEqual([]);
	});
});
