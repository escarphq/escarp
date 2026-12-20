// SPDX-License-Identifier: AGPL-3.0-only

import { render } from 'svelte/server';
import { describe, expect, it } from 'vitest';
import type { ArticleSearchResult } from './api.ts';
import SearchResultList from './SearchResultList.svelte';

const RESULT: ArticleSearchResult = {
	id: '01a28e00-0000-7000-8000-000000000001',
	slug: 'granite',
	language: 'en',
	title: '<i>Granite</i>',
	updatedAt: '2026-12-18T10:00:00Z',
	excerpt: [
		{ text: '… a coarse ', match: false },
		{ text: '<img src=x onerror=alert(1)>', match: true },
		{ text: 'ic rock', match: false }
	]
};

function renderResults(results: ArticleSearchResult[]): string {
	return render(SearchResultList, { props: { results } }).body;
}

describe('SearchResultList', () => {
	it('escapes titles and excerpts and marks matches without adding whitespace', () => {
		const html = renderResults([RESULT]);

		expect(html).toContain('&lt;i>Granite&lt;/i>');
		expect(html).toMatch(/<mark[^>]*>&lt;img src=x onerror=alert\(1\)><\/mark>/);
		expect(html.split(/<\/mark>|ic rock/)[1]).not.toMatch(/\s/);
		expect(html).not.toContain('<img');
	});

	it('shows the date of the last change and omits an empty excerpt', () => {
		const html = renderResults([{ ...RESULT, excerpt: [] }]);

		expect(html).toContain('December 18, 2026');
		expect(html).not.toContain('excerpt');
	});

	it.each([
		['de', 'lang="de" dir="ltr"'],
		['ar', 'lang="ar" dir="rtl"'],
		['', 'lang=""']
	])('marks title and excerpt with the language %j', (language, attributes) => {
		const html = renderResults([{ ...RESULT, language }]);

		expect(html).toMatch(new RegExp(`<h3 ${attributes}[^>]*>`));
		expect(html).toMatch(new RegExp(`<p class="excerpt[^"]*" ${attributes}>`));
	});
});
