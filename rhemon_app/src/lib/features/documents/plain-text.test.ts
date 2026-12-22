// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';

import { cleanName, isValidName } from './plain-text.ts';

const MAX_CHARACTERS = 5;

describe('isValidName', () => {
	it.each([
		'',
		' \t\n',
		'\u00a0\u2003\u3000\u0085',
		'\u115f\u1160\u200b\u200c\u200d\u2060',
		'\u2800\u3164\ufeff\uffa0',
		'a\u0007',
		'a\u202ab',
		'a\u202eb',
		'a\u2066b',
		'a\u2069b',
		'a\u2028b',
		'a\u2029b',
		'a\ud800b',
		'a\udc00',
		'abcdef'
	])('rejects %j', (text) => {
		expect(isValidName(text, MAX_CHARACTERS)).toBe(false);
	});

	it.each(['a', ' Ch ', '\u200bx', '\u00e9', '😀😀😀😀😀', 'a\u200fb'])('accepts %j', (text) => {
		expect(isValidName(text, MAX_CHARACTERS)).toBe(true);
	});
});

describe('cleanName', () => {
	it.each([
		[' Hero ', 'Hero'],
		['a\u202eb\u2066c', 'abc'],
		['a\u2028b\u0007\ud800', 'ab'],
		['abcd efgh', 'abcd'],
		['\u202e \u200b', undefined],
		['', undefined]
	])('cleans %j', (input, expected) => {
		expect(cleanName(input, MAX_CHARACTERS)).toBe(expected);
	});
});
