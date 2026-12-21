// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { readArticle } from './api.ts';

const ARTICLE_ID = '0193f1a0-0000-7000-8000-000000000001';

function createArticleBody(revisionFields: Record<string, unknown>) {
	return {
		id: ARTICLE_ID,
		slug: 'granite',
		language: 'en',
		title: 'Granite',
		revision: {
			id: '0193f1a0-0000-7000-8000-000000000002',
			parent_id: null,
			author: null,
			summary: '',
			created_at: '2026-12-18T10:00:00Z',
			...revisionFields
		},
		document: { schema: 1, root: ARTICLE_ID, nodes: {}, sources: {} }
	};
}

describe('revision licence parsing', () => {
	it('reads the licence recorded for a revision', () => {
		const article = readArticle(
			createArticleBody({ licence: { key: 'CC-BY-SA-4.0', terms_version: '1' } })
		);

		expect(article?.revision.licence).toEqual({ key: 'CC-BY-SA-4.0', termsVersion: '1' });
	});

	it.each([
		['null', { licence: null }],
		['missing', {}],
		['malformed', { licence: { key: 'CC-BY-SA-4.0' } }]
	])('reads a revision with a %s licence as not recorded', (_name, fields) => {
		const article = readArticle(createArticleBody(fields));

		expect(article).not.toBeNull();
		expect(article?.revision.licence).toBeUndefined();
	});
});
