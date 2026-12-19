// SPDX-License-Identifier: AGPL-3.0-only

import { render } from 'svelte/server';
import { describe, expect, it } from 'vitest';
import type { ArticleListEntry } from './api.ts';
import ArticleList from './ArticleList.svelte';

const ENTRY: ArticleListEntry = {
	id: '01a28e00-0000-7000-8000-000000000001',
	slug: 'granite',
	title: 'Granite',
	createdAt: '2026-12-18T10:00:00Z',
	updatedAt: '2026-12-18T10:00:00Z',
	revision: {
		id: '01a28e00-0000-7000-8000-000000000002',
		parentId: null,
		author: { id: '01a28e00-0000-7000-8000-000000000003', username: 'ada' },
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
});
