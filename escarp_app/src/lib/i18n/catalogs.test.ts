// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { baseLocale, locales } from '#lib/paraglide/runtime.js';
import { findCatalogProblems } from './catalog-problems.ts';

const CATALOG_FILES = import.meta.glob<Record<string, unknown>>('/messages/*.json', {
	eager: true,
	import: 'default'
});

const catalogs = new Map(
	Object.entries(CATALOG_FILES).map(([path, catalog]) => [
		path.slice('/messages/'.length, -'.json'.length),
		catalog
	])
);

function readCatalog(locale: string): Record<string, unknown> {
	const catalog = catalogs.get(locale);
	if (catalog === undefined) throw new Error(`messages/${locale}.json is missing`);
	return catalog;
}

describe('message catalogs', () => {
	it.each(locales)('has a catalog for the enabled locale %s', (locale) => {
		expect(Object.keys(readCatalog(locale))).not.toHaveLength(0);
	});

	it.each([...catalogs.keys()])('%s is complete and valid', (locale) => {
		expect(findCatalogProblems(locale, readCatalog(locale), readCatalog(baseLocale))).toEqual([]);
	});
});

describe('findCatalogProblems', () => {
	const BASE = { search_results: '{count, plural, one {# result} other {# results}} for {query}' };
	const GERMAN = '{count, plural, one {# Ergebnis} other {# Ergebnisse}} für {query}';

	it('accepts a complete translation', () => {
		expect(findCatalogProblems('de', { search_results: GERMAN }, BASE)).toEqual([]);
	});

	it('accepts a language with other plural categories', () => {
		const message = '{count, plural, few {# wyniki} many {# wyników} other {# wyniku}} {query}';

		expect(findCatalogProblems('pl', { search_results: message }, BASE)).toEqual([]);
	});

	it('reports missing and unknown keys', () => {
		expect(findCatalogProblems('de', { search_hits: 'Treffer' }, BASE)).toEqual([
			'search_results: missing',
			'search_hits: not in the base catalog'
		]);
	});

	it.each([
		['{count, plural, one {#} other {#} für {query}', 'invalid ICU message'],
		['{count, plural, few {#} other {#}} für {query}', 'invalid ICU message'],
		['{count, plural, one {#}} für {query}', '"count" has no "other" case'],
		['{count, spellout} für {query}', 'unsupported format "spellout"'],
		['{count} Ergebnisse', 'expected parameters [count, query], found [count]'],
		['{count} für {suche}', 'expected parameters [count, query], found [count, suche]'],
		[' ', 'empty'],
		[{ other: 'Ergebnisse' }, 'not a string']
	])('rejects %j', (message, problem) => {
		expect(findCatalogProblems('de', { search_results: message }, BASE)).toEqual([
			expect.stringContaining(problem)
		]);
	});

	it('rejects keys that do not name an area and a text', () => {
		const catalog = { 'search.results': 'Results' };

		expect(findCatalogProblems('en', catalog, catalog)).toEqual(['search.results: invalid key']);
	});
});
