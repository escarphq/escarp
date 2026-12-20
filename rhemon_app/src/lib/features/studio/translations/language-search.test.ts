// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { listLanguageEntries, readMainLanguage, searchLanguages } from './language-search.ts';

function findCodes(search: string): string[] {
	return searchLanguages(search).map(({ code }) => code);
}

describe('searchLanguages', () => {
	it('lists every language for an empty search', () => {
		expect(searchLanguages('  ')).toEqual(listLanguageEntries());
	});

	it('finds a language by its English name', () => {
		expect(findCodes('German')[0]).toBe('de');
		expect(findCodes('german')).toEqual(expect.arrayContaining(['de', 'de-AT', 'de-CH']));
	});

	it('finds a language by its native name', () => {
		expect(findCodes('Deutsch')[0]).toBe('de');
		expect(findCodes('Français')[0]).toBe('fr');
	});

	it('finds a language by its code', () => {
		expect(findCodes('de')[0]).toBe('de');
		expect(findCodes('pt-br')[0]).toBe('pt-BR');
	});

	it('ignores diacritics and case in both the search and the names', () => {
		expect(findCodes('francais')[0]).toBe('fr');
		expect(findCodes('ESPAÑOL')[0]).toBe('es');
		expect(findCodes('espanol')).toEqual(findCodes('Español'));
	});

	it('ranks exact matches before prefixes and substrings', () => {
		const codes = findCodes('german');
		expect(codes.indexOf('de')).toBeLessThan(codes.indexOf('de-AT'));
		const [first] = searchLanguages('german');
		expect(first.name).toBe('German');
	});

	it('returns nothing when no language matches', () => {
		expect(searchLanguages('no such language')).toEqual([]);
	});
});

describe('listLanguageEntries', () => {
	it('lists the main language before its variants', () => {
		const codes = listLanguageEntries().map(({ code }) => code);
		for (const main of ['de', 'en', 'es', 'pt']) {
			const group = codes.filter((code) => readMainLanguage(code) === main);
			expect(group[0]).toBe(main);
			expect(codes.indexOf(group.at(-1) as string) - codes.indexOf(main)).toBe(group.length - 1);
		}
	});

	it('gives every entry an English name and a native name where one exists', () => {
		const german = listLanguageEntries().find(({ code }) => code === 'de');
		expect(german).toEqual({ code: 'de', name: 'German', nativeName: 'Deutsch' });
		expect(listLanguageEntries().every(({ name }) => name !== '')).toBe(true);
	});
});

describe('readMainLanguage', () => {
	it.each([
		['de', 'de'],
		['de-AT', 'de'],
		['zh-Hans', 'zh']
	])('reads the main language of %s', (code, main) => {
		expect(readMainLanguage(code)).toBe(main);
	});
});
