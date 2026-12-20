// SPDX-License-Identifier: AGPL-3.0-only

import { render } from 'svelte/server';
import { describe, expect, it } from 'vitest';
import RevisionHistory from './RevisionHistory.svelte';

const REVISION_ID = '01a28e00-0000-7000-8000-000000000002';

function renderHistory(language: string): string {
	const revision = {
		id: REVISION_ID,
		parentId: null,
		author: null,
		summary: 'Summary',
		createdAt: '2026-12-18T10:00:00Z'
	};
	const page = {
		headRevisionId: REVISION_ID,
		language,
		title: 'Granite',
		revisions: [revision],
		nextCursor: null
	};
	return render(RevisionHistory, {
		props: { slug: 'granite', currentRevisionId: REVISION_ID, page, isFirstPage: true }
	}).body;
}

describe('RevisionHistory', () => {
	it.each([
		['de', 'lang="de" dir="ltr"'],
		['ar', 'lang="ar" dir="rtl"'],
		['', 'lang=""']
	])('marks summaries with the language %j of the article', (language, attributes) => {
		expect(renderHistory(language)).toMatch(
			new RegExp(`<p class="summary[^"]*" ${attributes}>Summary</p>`)
		);
	});
});
