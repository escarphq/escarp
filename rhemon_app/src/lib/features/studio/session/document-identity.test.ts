// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import type { DraftMetadata } from '#lib/features/drafts/api.ts';
import { listDocumentIdentities } from './document-identity.ts';

const DRAFT: DraftMetadata = {
	id: 'draft-1',
	kind: 'article',
	version: 3,
	articleId: 'article-1',
	baseRevisionId: 'revision-1',
	slug: null,
	language: 'en',
	translationSource: null,
	title: 'Granite',
	updatedAt: '2026-12-21T10:00:00Z'
};

describe('listDocumentIdentities', () => {
	it('names an article by its id however it was opened', () => {
		const fromArticle = listDocumentIdentities({
			accountId: 'ada',
			startKey: 'article:article-1',
			target: { kind: 'article', articleId: 'article-1', baseRevisionId: 'revision-1' },
			draft: null
		});
		const fromDraft = listDocumentIdentities({
			accountId: 'ada',
			startKey: 'draft:draft-1',
			target: { kind: 'article', articleId: 'article-1', baseRevisionId: 'revision-1' },
			draft: DRAFT
		});
		expect(fromArticle).toEqual(['ada/article:article-1']);
		expect(fromDraft).toEqual(['ada/draft:draft-1', 'ada/article:article-1']);
	});

	it('keeps the new-article key after the first save', () => {
		const identities = listDocumentIdentities({
			accountId: 'ada',
			startKey: 'new:new-1',
			target: { kind: 'new', slug: null, language: 'en' },
			draft: { ...DRAFT, articleId: null, baseRevisionId: null }
		});
		expect(identities).toEqual(['ada/new:new-1', 'ada/draft:draft-1']);
	});
});
