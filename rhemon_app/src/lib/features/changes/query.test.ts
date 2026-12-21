// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import {
	appendSearch,
	buildApiSearch,
	hasFilter,
	isCanonicalChangeQuery,
	readChangeQuery
} from './query.ts';

function read(search: string) {
	return readChangeQuery(new URLSearchParams(search));
}

describe('readChangeQuery', () => {
	it('reads a valid filter and cursor', () => {
		expect(read('language=de&kind=restored&cursor=abc')).toEqual({
			kind: 'restored',
			language: 'de',
			cursor: 'abc'
		});
	});

	it('reads no filter from an empty address', () => {
		expect(read('')).toEqual({ kind: null, language: null, cursor: null });
	});

	it.each([
		'kind=other',
		'kind=edited,created',
		'kind=',
		'language=xx',
		'language=und',
		'language='
	])('ignores %s', (search) => {
		expect(read(search)).toEqual({ kind: null, language: null, cursor: null });
	});

	it.each(['cursor=', `cursor=${'a'.repeat(513)}`, 'cursor=a%00b'])(
		'drops the cursor in %#',
		(search) => {
			expect(read(search).cursor).toBeNull();
		}
	);
});

describe('isCanonicalChangeQuery', () => {
	it.each(['', 'kind=edited', 'language=de&kind=edited&cursor=abc', 'other=1'])(
		'accepts %j',
		(search) => {
			const params = new URLSearchParams(search);

			expect(isCanonicalChangeQuery(params, readChangeQuery(params))).toBe(true);
		}
	);

	it.each(['kind=', 'kind=other', 'language=xx', 'cursor=', 'kind=edited&kind=created'])(
		'rejects %j',
		(search) => {
			const params = new URLSearchParams(search);

			expect(isCanonicalChangeQuery(params, readChangeQuery(params))).toBe(false);
		}
	);
});

describe('building addresses', () => {
	const query = { kind: 'edited', language: 'de', cursor: 'a b' } as const;

	it('keeps the filter and the cursor in the page address', () => {
		expect(appendSearch('/changes', query)).toBe('/changes?language=de&kind=edited&cursor=a+b');
	});

	it('leaves the path alone without parameters', () => {
		expect(appendSearch('/changes', { kind: null, language: null, cursor: null })).toBe('/changes');
	});

	it('adds the page size to the API request', () => {
		expect(buildApiSearch(query, 50)).toBe('language=de&kind=edited&cursor=a+b&limit=50');
	});

	it('knows whether a filter is set', () => {
		expect(hasFilter(query)).toBe(true);
		expect(hasFilter({ kind: null, language: null })).toBe(false);
	});
});
