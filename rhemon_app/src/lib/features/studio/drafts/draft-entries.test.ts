// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, describe, expect, it, vi } from 'vitest';
import type { DraftMetadata, DraftTarget } from '#lib/features/drafts/api.ts';
import { loadOwnDrafts, mergeDraftEntries } from './draft-entries.ts';
import { ADA, failWith, FakeDraftServer, FakeLocalDrafts } from './fake-services.ts';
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
		translationSource: null,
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
		pending: { target, draft: null, title: key, document, redactionGeneration: 0, attempt: null }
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

describe('translations', () => {
	const translationSource = { articleId: 'original', revisionId: 'original-revision' };

	it('describes the source and language of a saved translation', () => {
		const saved: DraftMetadata = {
			...serverDraft('one', null, '2026-12-18T10:00:00Z'),
			language: 'de',
			translationSource
		};
		expect(mergeDraftEntries([saved], [])).toEqual([
			expect.objectContaining({ translation: { source: translationSource, language: 'de' } })
		]);
	});

	it('describes no translation for ordinary drafts', () => {
		const [entry] = mergeDraftEntries([serverDraft('one', null, '2026-12-18T10:00:00Z')], []);
		expect(entry).not.toHaveProperty('translation');
	});

	it('describes the source and language of changes that only exist in this browser', () => {
		const entries = mergeDraftEntries(
			[],
			[
				localDraft(newArticleKey('n'), {
					kind: 'new',
					slug: null,
					language: 'fr',
					translationSource
				})
			]
		);
		expect(entries).toEqual([
			expect.objectContaining({
				location: { kind: 'new', id: 'n' },
				unsaved: true,
				translation: { source: translationSource, language: 'fr' }
			})
		]);
	});

	it('keeps the translation of a saved draft that has unsaved changes', () => {
		const saved: DraftMetadata = {
			...serverDraft('one', null, '2026-12-18T10:00:00Z'),
			language: 'de',
			translationSource
		};
		const unsaved = localDraft('draft:one', {
			kind: 'new',
			slug: null,
			language: 'de',
			translationSource
		});
		expect(mergeDraftEntries([saved], [unsaved])).toEqual([
			expect.objectContaining({
				unsaved: true,
				translation: { source: translationSource, language: 'de' }
			})
		]);
	});
});

describe('loadOwnDrafts', () => {
	afterEach(() => vi.restoreAllMocks());

	function createServices() {
		vi.spyOn(console, 'warn').mockImplementation(() => undefined);
		return { server: new FakeDraftServer(), local: new FakeLocalDrafts() };
	}

	it('reports that nobody is signed in', async () => {
		const { server, local } = createServices();
		server.account = null;
		expect(await loadOwnDrafts(server, local)).toEqual({ kind: 'signed-out' });
	});

	it('reports a failed account lookup', async () => {
		const { server, local } = createServices();
		server.online = false;
		expect(await loadOwnDrafts(server, local)).toEqual({
			kind: 'failed',
			failure: { kind: 'unreachable' }
		});
	});

	it('reports a failed draft list', async () => {
		const { server, local } = createServices();
		const failure = failWith(500, 'internal_error');
		server.interrupt('list', failure);
		expect(await loadOwnDrafts(server, local)).toEqual({ kind: 'failed', failure });
	});

	it('lists saved drafts together with changes stored in this browser', async () => {
		const { server, local } = createServices();
		await server.create(
			`csrf-${ADA.id}`,
			{ kind: 'new', slug: null, language: 'de' },
			{ schema: 1, root: 'a', nodes: {}, sources: {} },
			0
		);
		local.records.set(`${ADA.id} ${newArticleKey('n')}`, {
			...localDraft(newArticleKey('n'), { kind: 'new', slug: null, language: 'fr' }),
			accountId: ADA.id
		});
		const listing = await loadOwnDrafts(server, local);
		expect(listing).toMatchObject({ kind: 'ready' });
		expect(listing.kind === 'ready' && listing.entries.map(({ location }) => location)).toEqual(
			expect.arrayContaining([
				{ kind: 'draft', draftId: 'draft-1' },
				{ kind: 'new', id: 'n' }
			])
		);
	});

	it('still lists saved drafts when this browser cannot store changes', async () => {
		const { server, local } = createServices();
		await server.create(
			`csrf-${ADA.id}`,
			{ kind: 'new', slug: null, language: 'de' },
			{ schema: 1, root: 'a', nodes: {}, sources: {} },
			0
		);
		local.available = false;
		const listing = await loadOwnDrafts(server, local);
		expect(listing).toMatchObject({
			kind: 'ready',
			entries: [{ location: { kind: 'draft', draftId: 'draft-1' }, unsaved: false }]
		});
		expect(console.warn).toHaveBeenCalled();
	});
});
