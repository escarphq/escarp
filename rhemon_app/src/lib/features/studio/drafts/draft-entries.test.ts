// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import type { DraftMetadata, DraftTarget } from '#lib/features/drafts/api.ts';
import { mergeDraftEntries } from './draft-entries.ts';
import { articleKey, newArticleKey, PROFILE_KEY, type LocalDraft } from './local-drafts.ts';

function serverDraft(id: string, articleId: string | null, updatedAt: string): DraftMetadata {
	return {
		id,
		kind: 'article',
		version: 1,
		articleId,
		baseRevisionId: null,
		slug: null,
		language: 'und',
		title: id,
		updatedAt
	};
}

function localDraft(key: string, target: DraftTarget): LocalDraft {
	const document = { schema: 1, root: 'a', nodes: {}, sources: {} };
	return {
		accountId: 'account',
		key,
		writer: 'tab',
		updatedAt: Date.parse('2026-12-18T12:00:00Z'),
		pending: { target, draft: null, title: key, document, attempt: null }
	};
}

describe('mergeDraftEntries', () => {
	it('marks saved drafts that have unsaved changes in this browser', () => {
		const target = { kind: 'article', articleId: 'a', baseRevisionId: 'r' } as const;
		const entries = mergeDraftEntries(
			[serverDraft('one', 'a', '2026-12-18T10:00:00Z')],
			[localDraft(articleKey('a'), target)]
		);
		expect(entries).toEqual([
			expect.objectContaining({
				title: articleKey('a'),
				location: { kind: 'article', articleId: 'a' },
				unsaved: true
			})
		]);
	});

	it('lists new articles that only exist in this browser, newest first', () => {
		const entries = mergeDraftEntries(
			[serverDraft('one', null, '2026-12-18T10:00:00Z')],
			[localDraft(newArticleKey('n'), { kind: 'new', slug: null, language: 'und' })]
		);
		expect(entries.map(({ location }) => location)).toEqual([
			{ kind: 'new', id: 'n' },
			{ kind: 'draft', draftId: 'one' }
		]);
	});

	it('lists the profile page once and never as an article', () => {
		const saved: DraftMetadata = {
			...serverDraft('one', null, '2026-12-18T10:00:00Z'),
			kind: 'profile',
			language: 'en'
		};
		const unsaved = localDraft(PROFILE_KEY, {
			kind: 'profile',
			baseRevisionId: null,
			language: 'en'
		});
		const unsavedEntry = { location: { kind: 'profile' }, unsaved: true };

		expect(mergeDraftEntries([saved], [])).toMatchObject([{ location: { kind: 'profile' } }]);
		expect(mergeDraftEntries([saved], [unsaved])).toMatchObject([unsavedEntry]);
		expect(mergeDraftEntries([], [unsaved])).toMatchObject([unsavedEntry]);
	});

	it('leaves out local records without unsaved changes', () => {
		const saved = {
			...localDraft(newArticleKey('n'), { kind: 'new', slug: null, language: 'und' }),
			pending: null
		};
		expect(mergeDraftEntries([], [saved])).toEqual([]);
	});
});
