// SPDX-License-Identifier: AGPL-3.0-only

import { render } from 'svelte/server';
import { describe, expect, it } from 'vitest';
import type { ArticleListEntry } from './api.ts';
import ArticleList from './ArticleList.svelte';

const ENTRY: ArticleListEntry = {
	id: '01a28e00-0000-7000-8000-000000000001',
	slug: 'granite',
	language: 'en',
	title: 'Granite',
	createdAt: '2026-12-18T10:00:00Z',
	updatedAt: '2026-12-18T10:00:00Z',
	revision: {
		id: '01a28e00-0000-7000-8000-000000000002',
		parentId: null,
		author: { id: '01a28e00-0000-7000-8000-000000000003', username: 'ada', kind: 'user' },
		summary: '',
		createdAt: '2026-12-18T10:00:00Z'
	}
};

function renderEntry(entry: ArticleListEntry): string {
	return render(ArticleList, { props: { articles: [entry] } }).body;
}

describe('ArticleList', () => {
	it('links the author to the public profile', () => {
		expect(renderEntry(ENTRY)).toMatch(/<a href="[^"]*\/@ada"[^>]*>ada<\/a>/);
	});

	it('shows only the date when the author is unknown', () => {
		const html = renderEntry({ ...ENTRY, revision: { ...ENTRY.revision, author: null } });

		expect(html).toContain('December 18, 2026');
		expect(html).not.toContain('/@');
	});

	it.each([
		['en', '/articles/en/granite'],
		['', '/articles/granite']
	])('links to the address in the language %j', (language, path) => {
		expect(renderEntry({ ...ENTRY, language })).toContain(`href="${path}"`);
	});

	it('marks titles and summaries with the language of their article', () => {
		const revision = { ...ENTRY.revision, summary: 'Summary' };
		const german = { ...ENTRY, id: 'german', language: 'de', title: 'Granit', revision };
		const arabic = { ...ENTRY, id: 'arabic', language: 'ar', title: 'غرانيت', revision };
		const { body } = render(ArticleList, { props: { articles: [german, arabic] } });

		expect(body).toMatch(/<a [^>]*lang="de" dir="ltr"[^>]*>\s*Granit\s*</);
		expect(body).toMatch(/<a [^>]*lang="ar" dir="rtl"[^>]*>\s*غرانيت\s*</);
		expect(body.match(/<p class="summary[^"]*" lang="(de" dir="ltr|ar" dir="rtl)">/g)).toHaveLength(
			2
		);
	});

	it('claims no language when it is not determined', () => {
		const revision = { ...ENTRY.revision, summary: 'Summary' };
		const html = renderEntry({ ...ENTRY, language: '', revision });

		expect(html.match(/lang=""/g)).toHaveLength(2);
		expect(html).not.toContain('lang="en"');
		expect(html).not.toContain('dir=');
	});
});
