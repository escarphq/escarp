// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import granite from '#lib/fixtures/documents/granite.json';
import type { PublishedArticle } from '#lib/features/articles/api.ts';
import type { ArticleDocument } from '#lib/features/documents/types.ts';
import type { DraftTarget } from '#lib/features/drafts/api.ts';
import type { DraftEntry } from '../drafts/draft-entries.ts';
import { ADA, FakeDraftServer, FakeLocalDrafts, failWith } from '../drafts/fake-services.ts';
import { newArticleKey, type LocalDraft } from '../drafts/local-drafts.ts';
import {
	describeRelatedLanguages,
	describeTranslatedLanguages,
	describeUnavailableLanguages,
	listDraftsInLanguage,
	loadTranslationStart,
	type TranslationStart
} from './translation-start.ts';

const GRANITE = granite as unknown as ArticleDocument;
const ARTICLE_ID = '01a28861-2eb4-7eae-969b-b9d355036e99';
const REVISION_ID = '01a28861-2eb4-7eae-969b-b9d355036e98';
const SOURCE = { articleId: ARTICLE_ID, revisionId: REVISION_ID };
const OTHER_SOURCE = { articleId: 'other-article', revisionId: 'other-revision' };

function describeArticle(language: string) {
	return {
		id: ARTICLE_ID,
		slug: 'granite',
		language,
		title: 'Granite',
		revision: {
			id: REVISION_ID,
			parent_id: null,
			author: null,
			summary: '',
			created_at: '2026-12-18T10:00:00Z'
		},
		document: granite
	};
}

function describeVersion(articleId: string, language: string) {
	return { article_id: articleId, language, slug: `granit-${language}`, title: 'Granit' };
}

function respond(routes: { article?: Response; translations?: Response }) {
	return vi.fn<typeof fetch>((input) => {
		const url = typeof input === 'string' ? input : '';
		const response = url.endsWith('/translations') ? routes.translations : routes.article;
		return Promise.resolve(response?.clone() ?? new Response(null, { status: 500 }));
	});
}

function describeTranslations(versions: ReturnType<typeof describeVersion>[]) {
	return Response.json({ group_id: 'group', translations: versions });
}

let server: FakeDraftServer;
let local: FakeLocalDrafts;

function createDraft(target: DraftTarget) {
	return server.create(`csrf-${ADA.id}`, target, GRANITE, 0);
}

function loadStart(fetch: typeof globalThis.fetch) {
	return loadTranslationStart(ARTICLE_ID, { fetch, api: server, local });
}

function describeLocalChanges(key: string, target: DraftTarget): LocalDraft {
	return {
		accountId: ADA.id,
		key,
		writer: 'tab',
		updatedAt: Date.parse('2026-12-18T12:00:00Z'),
		pending: {
			target,
			draft: null,
			title: 'Granit',
			document: GRANITE,
			redactionGeneration: 0,
			attempt: null
		}
	};
}

beforeEach(() => {
	vi.spyOn(console, 'warn').mockImplementation(() => undefined);
	server = new FakeDraftServer();
	local = new FakeLocalDrafts();
});

afterEach(() => vi.restoreAllMocks());

describe('loadTranslationStart', () => {
	it('lists the languages of other versions and leaves out the article itself', async () => {
		const fetch = respond({
			article: Response.json(describeArticle('en')),
			translations: describeTranslations([
				describeVersion(ARTICLE_ID, 'en'),
				describeVersion('article-de', 'de'),
				describeVersion('article-fr', 'fr')
			])
		});
		const load = await loadStart(fetch);
		expect(load).toMatchObject({
			kind: 'ready',
			start: {
				original: { id: ARTICLE_ID, language: 'en' },
				translatedLanguages: ['de', 'fr'],
				drafts: [],
				hasUnpublishedChanges: false
			}
		});
	});

	it('reads the current article and the translations without caching', async () => {
		const fetch = respond({
			article: Response.json(describeArticle('en')),
			translations: describeTranslations([])
		});
		await loadStart(fetch);
		expect(fetch.mock.calls.map(([url]) => url as string).sort()).toEqual([
			`/api/v1/articles/${ARTICLE_ID}`,
			`/api/v1/articles/${ARTICLE_ID}/translations`
		]);
		expect(fetch.mock.calls.map(([, init]) => init?.cache)).toContain('no-cache');
	});

	it('only offers drafts that translate this article', async () => {
		await createDraft({ kind: 'new', slug: null, language: 'de', translationSource: SOURCE });
		await createDraft({ kind: 'new', slug: null, language: 'fr', translationSource: OTHER_SOURCE });
		await createDraft({ kind: 'new', slug: null, language: 'es' });
		local.records.set(
			`${ADA.id} ${newArticleKey('n1')}`,
			describeLocalChanges(newArticleKey('n1'), {
				kind: 'new',
				slug: null,
				language: 'it',
				translationSource: SOURCE
			})
		);
		const fetch = respond({
			article: Response.json(describeArticle('en')),
			translations: describeTranslations([])
		});
		const load = await loadStart(fetch);
		expect(load.kind === 'ready' && load.start.drafts).toEqual([
			expect.objectContaining({ translation: { source: SOURCE, language: 'it' }, unsaved: true }),
			expect.objectContaining({ translation: { source: SOURCE, language: 'de' }, unsaved: false })
		]);
	});

	it('reports unpublished changes of the article itself, but not of other articles', async () => {
		const fetch = respond({
			article: Response.json(describeArticle('en')),
			translations: describeTranslations([])
		});
		await createDraft({ kind: 'article', articleId: 'other-article', baseRevisionId: 'revision' });
		expect(await loadStart(fetch)).toMatchObject({
			start: { hasUnpublishedChanges: false }
		});
		await createDraft({ kind: 'article', articleId: ARTICLE_ID, baseRevisionId: REVISION_ID });
		expect(await loadStart(fetch)).toMatchObject({ start: { hasUnpublishedChanges: true } });
	});

	it('requires a language before the article can be translated', async () => {
		const fetch = respond({
			article: Response.json(describeArticle('und')),
			translations: describeTranslations([])
		});
		expect(await loadStart(fetch)).toEqual({ kind: 'language-required', title: 'Granite' });
	});

	it('reports that nobody is signed in', async () => {
		server.account = null;
		const fetch = respond({
			article: Response.json(describeArticle('en')),
			translations: describeTranslations([])
		});
		expect(await loadStart(fetch)).toEqual({ kind: 'signed-out' });
	});

	it.each([
		['the article is missing', { article: new Response(null, { status: 404 }) }],
		['the article is unreadable', { article: Response.json({ id: 1 }) }],
		['the translations fail', { translations: new Response(null, { status: 503 }) }]
	])('fails when %s', async (_, failing) => {
		const fetch = respond({
			article: Response.json(describeArticle('en')),
			translations: describeTranslations([]),
			...failing
		});
		expect(await loadStart(fetch)).toEqual({ kind: 'failed' });
	});

	it('fails when the drafts cannot be listed', async () => {
		server.interrupt('list', failWith(500, 'internal_error'));
		const fetch = respond({
			article: Response.json(describeArticle('en')),
			translations: describeTranslations([])
		});
		expect(await loadStart(fetch)).toEqual({ kind: 'failed' });
	});

	it('fails when the account cannot be checked', async () => {
		server.online = false;
		const fetch = respond({
			article: Response.json(describeArticle('en')),
			translations: describeTranslations([])
		});
		expect(await loadStart(fetch)).toEqual({ kind: 'failed' });
	});

	it('still starts when this browser cannot list its changes', async () => {
		local.available = false;
		const fetch = respond({
			article: Response.json(describeArticle('en')),
			translations: describeTranslations([])
		});
		expect(await loadStart(fetch)).toMatchObject({ kind: 'ready' });
	});
});

function describeStart(
	original: string,
	translatedLanguages: string[],
	drafts: DraftEntry[] = []
): TranslationStart {
	const article = { ...describeArticle(original), parentId: null } as unknown as PublishedArticle;
	return { original: article, translatedLanguages, drafts, hasUnpublishedChanges: false };
}

describe('describeUnavailableLanguages', () => {
	it('marks the original and the existing translations', () => {
		const unavailable = describeUnavailableLanguages(describeStart('en', ['de', 'fr']));
		expect(Object.fromEntries(unavailable)).toEqual({
			en: 'Original',
			de: 'Already available',
			fr: 'Already available'
		});
	});

	it('keeps the original marked when it is also listed as a translation', () => {
		const unavailable = describeUnavailableLanguages(describeStart('en', ['en']));
		expect(unavailable.get('en')).toBe('Original');
	});
});

describe('describeTranslatedLanguages', () => {
	it('says nothing without translations', () => {
		expect(describeTranslatedLanguages([])).toBeUndefined();
	});

	it('names up to three languages in alphabetical order', () => {
		expect(describeTranslatedLanguages(['fr'])).toBe('Already available in French.');
		expect(describeTranslatedLanguages(['fr', 'de'])).toBe(
			'Already available in French and German.'
		);
		expect(describeTranslatedLanguages(['fr', 'de', 'es'])).toBe(
			'Already available in French, German, and Spanish.'
		);
	});

	it('counts the languages beyond three', () => {
		expect(describeTranslatedLanguages(['fr', 'de', 'es', 'it'])).toBe(
			'Already available in 4 languages.'
		);
	});
});

describe('describeRelatedLanguages', () => {
	it('points out related versions of the chosen language', () => {
		const start = describeStart('de', ['de-AT']);
		expect(describeRelatedLanguages(start, 'de-CH')).toBe(
			'This article already exists in Austrian German and German. Swiss High German becomes a separate version.'
		);
	});

	it('says nothing for an unrelated language', () => {
		expect(describeRelatedLanguages(describeStart('en', ['de']), 'fr')).toBeUndefined();
	});
});

describe('listDraftsInLanguage', () => {
	it('lists only the drafts translating into that language', () => {
		const draft = (key: string, language: string): DraftEntry => ({
			key,
			title: key,
			location: { kind: 'draft', draftId: key },
			updatedAt: '2026-12-18T10:00:00Z',
			unsaved: false,
			translation: { source: SOURCE, language }
		});
		const start = describeStart('en', [], [draft('a', 'de'), draft('b', 'fr'), draft('c', 'de')]);
		expect(listDraftsInLanguage(start, 'de').map(({ key }) => key)).toEqual(['a', 'c']);
		expect(listDraftsInLanguage(start, 'it')).toEqual([]);
	});
});
