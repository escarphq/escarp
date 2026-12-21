// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { describeTextKind, readTextKind, TEXT_KINDS } from './text-kind.ts';

describe('readTextKind', () => {
	it.each(TEXT_KINDS)('accepts %s', (kind) => {
		expect(readTextKind(kind)).toBe(kind);
	});

	it.each(['Essay', 'poem', '', 7, null, undefined, {}])('ignores %j', (value) => {
		expect(readTextKind(value)).toBeUndefined();
	});
});

describe('describeTextKind', () => {
	it('names every kind in English', () => {
		expect(TEXT_KINDS.map(describeTextKind)).toEqual([
			'Article',
			'Essay',
			'Curatorial text',
			'Interpretation',
			'Fiction'
		]);
	});
});
