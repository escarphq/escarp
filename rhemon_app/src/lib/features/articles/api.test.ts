// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it, vi } from 'vitest';
import type { ApiFetch } from '#lib/api/client.ts';
import {
	loadAddressChangePage,
	loadArticleHead,
	loadArticleList,
	loadArticle,
	loadArticleRevision,
	loadCurrentArticle,
	loadEditableArticle,
	loadEditableRevision,
	loadLastAddressChange,
	loadRandomArticle,
	loadRevisionPage
} from './api.ts';

const ARTICLE_ID = '0193f1a0-0000-7000-8000-000000000001';
const REVISION_ID = '0193f1a0-0000-7000-8000-000000000002';
const SOURCE_ID = '0193f1a0-0000-7000-8000-000000000004';

const revision = {
	id: REVISION_ID,
	parent_id: null,
	author: { id: '0193f1a0-0000-7000-8000-000000000003', username: 'editor' },
	summary: 'Create the article',
	created_at: '2026-12-18T10:00:00Z'
};

function respondWith(status: number, body: unknown) {
	return vi.fn<ApiFetch>(() =>
		Promise.resolve(
			new Response(JSON.stringify(body), {
				status,
				headers: { 'content-type': 'application/json' }
			})
		)
	);
}

describe('loadArticleList', () => {
	it('reads a page of articles without credentials', async () => {
		const fetch = respondWith(200, {
			articles: [
				{
					id: ARTICLE_ID,
					slug: 'granite',
					language: 'de',
					title: 'Granite',
					created_at: '2026-12-18T10:00:00Z',
					updated_at: '2026-12-18T10:00:00Z',
					revision
				}
			],
			next_cursor: 'opaque'
		});

		const result = await loadArticleList(fetch, { cursor: 'previous', limit: 10 });

		expect(fetch).toHaveBeenCalledWith(
			'/api/v1/articles?limit=10&cursor=previous',
			expect.objectContaining({ credentials: 'omit' })
		);
		expect(result).toEqual({
			ok: true,
			value: {
				articles: [
					{
						id: ARTICLE_ID,
						slug: 'granite',
						language: 'de',
						title: 'Granite',
						createdAt: '2026-12-18T10:00:00Z',
						updatedAt: '2026-12-18T10:00:00Z',
						revision: {
							id: REVISION_ID,
							parentId: null,
							author: { ...revision.author, kind: 'user' },
							summary: 'Create the article',
							createdAt: '2026-12-18T10:00:00Z'
						}
					}
				],
				nextCursor: 'opaque'
			}
		});
	});

	it('treats a rejected cursor as a missing page', async () => {
		const result = await loadArticleList(respondWith(400, { error: { code: 'invalid_cursor' } }), {
			cursor: 'stale',
			limit: 10
		});

		expect(result).toEqual({ ok: false, failure: 'not-found' });
	});

	it('reads whether the author of the current revision is a bot', async () => {
		const entry = (kind: unknown) => ({
			id: ARTICLE_ID,
			slug: 'granite',
			title: 'Granite',
			created_at: '2026-12-18T10:00:00Z',
			updated_at: '2026-12-18T10:00:00Z',
			revision: { ...revision, author: { ...revision.author, kind } }
		});
		const fetch = respondWith(200, { articles: [entry('bot'), entry('robot')], next_cursor: null });

		const result = await loadArticleList(fetch, { cursor: null, limit: 10 });

		expect(result.ok && result.value.articles.map(({ revision }) => revision.author?.kind)).toEqual(
			['bot', 'user']
		);
	});

	it('keeps entries whose author cannot be resolved', async () => {
		const entry = {
			id: ARTICLE_ID,
			slug: 'granite',
			title: 'Granite',
			created_at: '2026-12-18T10:00:00Z',
			updated_at: '2026-12-18T10:00:00Z'
		};
		const fetch = respondWith(200, {
			articles: [
				{ ...entry, revision: { ...revision, author: null } },
				{ ...entry, revision: { ...revision, author: { id: revision.author.id, username: ' ' } } }
			],
			next_cursor: null
		});

		const result = await loadArticleList(fetch, { cursor: null, limit: 10 });

		expect(result.ok && result.value.articles.map((article) => article.revision.author)).toEqual([
			null,
			null
		]);
	});

	it('rejects entries with slugs that are not article slugs', async () => {
		const fetch = respondWith(200, {
			articles: [{ id: ARTICLE_ID, slug: '../settings', title: 'Granite', revision }],
			next_cursor: null
		});

		expect(await loadArticleList(fetch, { cursor: null, limit: 10 })).toEqual({
			ok: false,
			failure: 'unavailable'
		});
	});
});

describe('article list previews', () => {
	const MEDIA_ID = '0193f1a0-0000-7000-8000-000000000009';
	const variants = [
		{ name: 'small', content_type: 'image/webp', width: 320, height: 160, byte_size: 1 },
		{ name: 'medium', content_type: 'image/webp', width: 1280, height: 640, byte_size: 1 }
	].map((variant) => ({
		...variant,
		url: `/api/v1/media/${MEDIA_ID}/variants/${variant.name}`
	}));
	const attribution = {
		description: '',
		creator: 'Ada',
		source_url: null,
		license: 'CC0-1.0',
		license_url: null
	};
	const image = {
		media_id: MEDIA_ID,
		alt: 'A quarry',
		crop: { x: 0.25, y: 0, width: 0.5, height: 1 },
		fit: null,
		width: 2000,
		height: 1000,
		variants,
		attribution
	};
	const entry = {
		id: ARTICLE_ID,
		slug: 'granite',
		language: 'en',
		title: 'Granite',
		created_at: '2026-12-18T10:00:00Z',
		updated_at: '2026-12-18T10:00:00Z',
		revision
	};

	async function readPreview(preview: unknown) {
		const result = await loadArticleList(
			respondWith(200, { articles: [{ ...entry, preview }], next_cursor: null }),
			{ cursor: null, limit: 10, include: 'preview' }
		);
		if (!result.ok) throw new Error('The list was rejected');
		return result.value.articles[0].preview;
	}

	it('asks for previews only when requested', async () => {
		const fetch = respondWith(200, { articles: [], next_cursor: null });

		await loadArticleList(fetch, { cursor: null, limit: 30, include: 'preview' });

		expect(fetch).toHaveBeenCalledWith(
			'/api/v1/articles?limit=30&include=preview',
			expect.objectContaining({ credentials: 'omit' })
		);
	});

	it('reads the excerpt, the image variants, the crop and the credit', async () => {
		const preview = await readPreview({
			excerpt: 'Granite is a rock.',
			excerpt_truncated: false,
			image
		});

		expect(preview).toEqual({
			excerpt: 'Granite is a rock.',
			image: {
				alt: 'A quarry',
				crop: { x: 0.25, y: 0, width: 0.5, height: 1 },
				fit: 'cover',
				media: {
					src: `/api/v1/media/${MEDIA_ID}/variants/medium`,
					width: 1280,
					height: 640,
					credit: {
						author: 'Ada',
						license: 'CC0 1.0',
						licenseUrl: undefined,
						sourceUrl: undefined
					},
					sources: [
						{ url: `/api/v1/media/${MEDIA_ID}/variants/small`, width: 320 },
						{ url: `/api/v1/media/${MEDIA_ID}/variants/medium`, width: 1280 }
					]
				}
			}
		});
	});

	it('adds an ellipsis to a truncated excerpt and keeps contained images whole', async () => {
		const preview = await readPreview({
			excerpt: 'Granite is a rock',
			excerpt_truncated: true,
			image: { ...image, crop: null, fit: 'contain' }
		});

		expect(preview?.excerpt).toBe('Granite is a rock\u2026');
		expect(preview?.image?.fit).toBe('contain');
		expect(preview?.image?.crop).toBeUndefined();
	});

	it('reads a missing excerpt and image as none', async () => {
		expect(await readPreview({ excerpt: null, excerpt_truncated: true, image: null })).toEqual({
			excerpt: ''
		});
	});

	it('keeps a null preview and leaves out entries without one', async () => {
		expect(await readPreview(null)).toBeNull();
		const result = await loadArticleList(
			respondWith(200, { articles: [entry], next_cursor: null }),
			{ cursor: null, limit: 10 }
		);
		expect(result.ok && result.value.articles[0].preview).toBeUndefined();
	});

	it.each([
		['a malformed preview', { excerpt: 5, excerpt_truncated: false, image: null }],
		['a preview without the truncation flag', { excerpt: 'Text', image: null }]
	])('treats %s as unavailable', async (_name, preview) => {
		expect(await readPreview(preview)).toBeNull();
	});

	it.each([
		['variants of another media file', { ...image, media_id: ARTICLE_ID }],
		['no variants', { ...image, variants: [] }],
		['no licence', { ...image, attribution: { ...attribution, license: null } }],
		['a malformed alternative text', { ...image, alt: null }]
	])('drops an image with %s but keeps the excerpt', async (_name, broken) => {
		expect(await readPreview({ excerpt: 'Text', excerpt_truncated: false, image: broken })).toEqual(
			{ excerpt: 'Text' }
		);
	});
});

describe('article language', () => {
	const document = { schema: 1, root: ARTICLE_ID, nodes: {}, sources: {} };
	const article = { id: ARTICLE_ID, slug: 'granite', title: 'Granite', revision, document };
	const history = {
		head_revision_id: REVISION_ID,
		slug: 'granite',
		title: 'Granite',
		revisions: [revision],
		next_cursor: null
	};

	it.each([
		['de-AT', 'de-AT'],
		['und', ''],
		[undefined, '']
	])('reads %j as %j', async (language, expected) => {
		const articleFetch = respondWith(200, { ...article, language });
		const loads = await Promise.all([
			loadCurrentArticle(articleFetch, 'granite'),
			loadArticleRevision(articleFetch, 'granite', REVISION_ID),
			loadRevisionPage(respondWith(200, { ...history, language }), 'granite', null)
		]);

		expect(loads.map((load) => load.ok && load.value.language)).toEqual([
			expected,
			expected,
			expected
		]);
	});
});

describe('redaction generation', () => {
	const document = { schema: 1, root: ARTICLE_ID, nodes: {}, sources: {} };
	const article = { id: ARTICLE_ID, slug: 'granite', title: 'Granite', revision, document };
	const GENERATION = 1_798_761_600_123_457;

	function respondInOrder(generation: Response) {
		const requests: string[] = [];
		const fetch = vi.fn<ApiFetch>((input) => {
			const path = input instanceof Request ? input.url : String(input);
			requests.push(path);
			return Promise.resolve(
				path.endsWith('/redaction-generation') ? generation.clone() : Response.json(article)
			);
		});
		return { fetch, requests };
	}

	it('reads the generation before the article and keeps every microsecond', async () => {
		const { fetch, requests } = respondInOrder(Response.json({ redaction_generation: GENERATION }));

		const load = await loadEditableArticle(fetch, 'granite');

		expect(requests).toEqual([
			'/api/v1/articles/granite/redaction-generation',
			'/api/v1/articles/granite'
		]);
		expect(load.ok && load.value.redactionGeneration).toBe(GENERATION);
		expect(fetch.mock.calls[0][1]).toMatchObject({
			credentials: 'same-origin',
			cache: 'no-store'
		});
	});

	it('reads the generation before a pinned revision', async () => {
		const { fetch, requests } = respondInOrder(Response.json({ redaction_generation: GENERATION }));

		const load = await loadEditableRevision(fetch, ARTICLE_ID, REVISION_ID, 'no-cache');

		expect(requests).toEqual([
			`/api/v1/articles/${ARTICLE_ID}/redaction-generation`,
			`/api/v1/articles/${ARTICLE_ID}/revisions/${REVISION_ID}`
		]);
		expect(load.ok && load.value.redactionGeneration).toBe(GENERATION);
	});

	it.each([
		[3, 3],
		[undefined, 0],
		[-1, 0],
		[1.5, 0],
		['2', 0]
	])('reads %j as %j', async (sent, expected) => {
		const { fetch } = respondInOrder(Response.json({ redaction_generation: sent }));
		const load = await loadEditableArticle(fetch, 'granite');
		expect(load.ok && load.value.redactionGeneration).toBe(expected);
	});

	it('uses 0 when no account is signed in', async () => {
		const { fetch } = respondInOrder(new Response(null, { status: 401 }));
		const load = await loadEditableArticle(fetch, 'granite');
		expect(load.ok && load.value.redactionGeneration).toBe(0);
	});

	it('does not load the article when the generation is unavailable', async () => {
		const { fetch, requests } = respondInOrder(new Response(null, { status: 503 }));
		expect(await loadEditableArticle(fetch, 'granite')).toEqual({
			ok: false,
			failure: 'unavailable'
		});
		expect(requests).toHaveLength(1);
	});

	it('ignores a generation in a public article response', async () => {
		const load = await loadCurrentArticle(
			respondWith(200, { ...article, redaction_generation: 5 }),
			'granite'
		);
		expect(load.ok && load.value.redactionGeneration).toBeUndefined();
	});
});

describe('translation source', () => {
	const document = { schema: 1, root: ARTICLE_ID, nodes: {}, sources: {} };
	const article = { id: ARTICLE_ID, slug: 'granit', title: 'Granit', revision, document };
	const source = {
		article_id: SOURCE_ID,
		revision_id: REVISION_ID,
		language: 'en-GB',
		slug: 'granite',
		title: 'Granite',
		created_at: '2026-12-12T09:30:00Z'
	};

	it('reads the source revision of a translation', async () => {
		const load = await loadCurrentArticle(
			respondWith(200, { ...article, translation_source: source }),
			'de:granit'
		);

		expect(load.ok && load.value.translationSource).toEqual({
			articleId: SOURCE_ID,
			revisionId: REVISION_ID,
			language: 'en-GB',
			slug: 'granite',
			title: 'Granite',
			createdAt: '2026-12-12T09:30:00Z'
		});
	});

	it.each([null, undefined])('reads %j as an article without source', async (value) => {
		const load = await loadCurrentArticle(
			respondWith(200, { ...article, translation_source: value }),
			'de:granit'
		);

		expect(load.ok && load.value.translationSource).toBeNull();
	});

	it('rejects a source without its revision', async () => {
		const body = { ...article, translation_source: { ...source, revision_id: null } };

		expect(await loadCurrentArticle(respondWith(200, body), 'de:granit')).toEqual({
			ok: false,
			failure: 'unavailable'
		});
	});
});

describe('loadRandomArticle', () => {
	it('reads the chosen article', async () => {
		const fetch = respondWith(200, {
			article: { id: ARTICLE_ID, slug: 'lake-baikal', language: 'de' }
		});

		expect(await loadRandomArticle(fetch)).toEqual({
			ok: true,
			value: { id: ARTICLE_ID, slug: 'lake-baikal', language: 'de' }
		});
	});

	it('reports when no article exists', async () => {
		const fetch = respondWith(404, { error: { code: 'not_found' } });

		expect(await loadRandomArticle(fetch)).toEqual({ ok: false, failure: 'not-found' });
	});

	it('reports an unreachable api as unavailable', async () => {
		const fetch = vi.fn<ApiFetch>(() => Promise.reject(new TypeError('fetch failed')));

		expect(await loadRandomArticle(fetch)).toEqual({ ok: false, failure: 'unavailable' });
	});
});

describe('loadCurrentArticle', () => {
	it('revalidates cached responses, so a new revision is never missed', async () => {
		const document = { schema: 1, root: ARTICLE_ID, nodes: {}, sources: {} };
		const fetch = respondWith(200, {
			id: ARTICLE_ID,
			slug: 'granite',
			title: 'Granite',
			revision,
			document
		});

		const result = await loadCurrentArticle(fetch, 'granite');

		expect(result).toMatchObject({ ok: true, value: { revision: { id: REVISION_ID } } });
		expect(fetch).toHaveBeenCalledWith(
			'/api/v1/articles/granite',
			expect.objectContaining({ cache: 'no-cache', credentials: 'omit' })
		);
	});
});

describe('loadArticleHead', () => {
	it('reads the current revision and title from the first revision page', async () => {
		const fetch = respondWith(200, {
			head_revision_id: REVISION_ID,
			slug: 'granite',
			language: 'de',
			title: 'Granite',
			revisions: [revision],
			next_cursor: null
		});

		const result = await loadArticleHead(fetch, 'granite');

		expect(fetch).toHaveBeenCalledWith(
			'/api/v1/articles/granite/revisions?limit=1',
			expect.anything()
		);
		expect(result).toEqual({
			ok: true,
			value: { headRevisionId: REVISION_ID, slug: 'granite', language: 'de', title: 'Granite' }
		});
	});

	it('rejects revision pages without the current revision', async () => {
		const fetch = respondWith(200, { revisions: [revision], next_cursor: null });

		expect(await loadArticleHead(fetch, 'granite')).toEqual({
			ok: false,
			failure: 'unavailable'
		});
	});
});

describe('text kind', () => {
	const document = { schema: 1, root: ARTICLE_ID, nodes: {}, sources: {} };
	const article = { id: ARTICLE_ID, slug: 'granite', title: 'Granite', revision, document };

	it.each([
		['essay', 'essay'],
		['article', 'article'],
		['poem', undefined],
		[7, undefined],
		[null, undefined],
		[undefined, undefined]
	])('reads %j of an article as %j', async (value, expected) => {
		const load = await loadArticle(respondWith(200, { ...article, text_kind: value }), 'granite');

		expect(load.ok && load.value.textKind).toBe(expected);
	});

	it('reads the text kind of a revision response', async () => {
		const load = await loadArticleRevision(
			respondWith(200, { ...article, text_kind: 'fiction' }),
			'granite',
			REVISION_ID
		);

		expect(load.ok && load.value.textKind).toBe('fiction');
	});

	it('reads the text kind of listed articles', async () => {
		const entry = {
			id: ARTICLE_ID,
			slug: 'granite',
			title: 'Granite',
			revision,
			created_at: '2026-12-18T10:00:00Z',
			updated_at: '2026-12-18T10:00:00Z'
		};
		const load = await loadArticleList(
			respondWith(200, {
				articles: [
					{ ...entry, text_kind: 'curatorial' },
					{ ...entry, text_kind: 'unknown' }
				],
				next_cursor: null
			}),
			{ cursor: null, limit: 10 }
		);

		expect(load.ok && load.value.articles.map((listed) => listed.textKind)).toEqual([
			'curatorial',
			undefined
		]);
	});
});

describe('language and address changes', () => {
	const change = {
		id: REVISION_ID,
		previous_language: 'und',
		previous_slug: 'granite',
		language: 'tw',
		slug: 'granit',
		reason: 'Use the local name',
		changed_by: revision.author,
		created_at: '2026-12-18T10:00:00Z'
	};
	const addressChange = {
		id: REVISION_ID,
		kind: 'address',
		previousLanguage: '',
		language: 'tw',
		previousSlug: 'granite',
		slug: 'granit',
		reason: 'Use the local name',
		changedBy: { ...revision.author, kind: 'user' },
		createdAt: '2026-12-18T10:00:00Z'
	};

	it('reads a page of changes without credentials', async () => {
		const fetch = respondWith(200, { changes: [change], next_cursor: REVISION_ID });

		const result = await loadAddressChangePage(fetch, 'granite', ARTICLE_ID);

		expect(fetch).toHaveBeenCalledWith(
			`/api/v1/articles/granite/language-address-changes?limit=25&cursor=${ARTICLE_ID}`,
			expect.objectContaining({ credentials: 'omit' })
		);
		expect(result).toEqual({
			ok: true,
			value: { changes: [addressChange], nextCursor: REVISION_ID }
		});
	});

	it('reads changes from before addresses had a language', async () => {
		const earlier = { ...change, previous_slug: null, slug: null, reason: null };

		expect(
			await loadAddressChangePage(
				respondWith(200, { changes: [earlier], next_cursor: null }),
				'granite',
				null
			)
		).toEqual({
			ok: true,
			value: {
				changes: [{ ...addressChange, previousSlug: null, slug: null, reason: null }],
				nextCursor: null
			}
		});
	});

	it('skips kinds of changes it does not know', async () => {
		const unknown = { id: ARTICLE_ID, kind: 'unknown', created_at: change.created_at };
		const changes = [unknown, { ...change, kind: 'address' }];

		expect(
			await loadAddressChangePage(
				respondWith(200, { changes, next_cursor: REVISION_ID }),
				'granite',
				null
			)
		).toEqual({ ok: true, value: { changes: [addressChange], nextCursor: REVISION_ID } });
	});

	it('reads changes of the text kind and skips unreadable ones', async () => {
		const entry = {
			id: '1',
			kind: 'text_kind',
			previous_text_kind: 'article',
			text_kind: 'essay',
			after_revision_id: REVISION_ID,
			changed_by: revision.author,
			created_at: change.created_at
		};
		const changes = [entry, { ...entry, id: '2', text_kind: 'poem' }];

		const load = await loadAddressChangePage(
			respondWith(200, { changes, next_cursor: null }),
			'granite',
			null
		);

		expect(load.ok && load.value.changes).toEqual([
			{
				id: '1',
				kind: 'text_kind',
				previousTextKind: 'article',
				textKind: 'essay',
				changedBy: { ...revision.author, kind: 'user' },
				createdAt: change.created_at
			}
		]);
	});

	it('reads whether the actor of a change is a bot', async () => {
		const bot = { ...revision.author, kind: 'bot' };
		const version = { article_id: SOURCE_ID, language: 'en', slug: 'granite', title: 'Granite' };
		const changes = [
			{ ...change, id: '1', changed_by: bot },
			{ ...change, id: '2', changed_by: { ...bot, kind: 'robot' } },
			{
				id: '3',
				kind: 'linked',
				changed_by: bot,
				created_at: change.created_at,
				article: version,
				linked_article: version
			},
			{
				id: '4',
				kind: 'text_kind',
				previous_text_kind: 'article',
				text_kind: 'essay',
				changed_by: bot,
				created_at: change.created_at
			}
		];

		const load = await loadAddressChangePage(
			respondWith(200, { changes, next_cursor: null }),
			'granite',
			null
		);

		expect(load.ok && load.value.changes.map((entry) => entry.changedBy?.kind)).toEqual([
			'bot',
			'user',
			'bot',
			'bot'
		]);
	});

	it('reads changes of the linked language versions', async () => {
		const version = { article_id: SOURCE_ID, language: 'en', slug: 'granite', title: 'Granite' };
		const other = { ...version, article_id: ARTICLE_ID, language: 'de', slug: 'granit' };
		const entry = { changed_by: revision.author, created_at: change.created_at };
		const changes = [
			{ ...entry, id: '1', kind: 'translated', article: other, linked_article: version },
			{ ...entry, id: '2', kind: 'linked', article: other, linked_article: version },
			{ ...entry, id: '3', kind: 'unlinked', article: other, linked_article: null }
		];

		const load = await loadAddressChangePage(
			respondWith(200, { changes, next_cursor: null }),
			'granite',
			null
		);

		const read = (value: typeof version) => ({
			articleId: value.article_id,
			language: value.language,
			slug: value.slug,
			title: value.title
		});
		expect(load.ok && load.value.changes).toEqual(
			changes.map(({ id, kind }, index) => ({
				id,
				kind,
				article: read(other),
				linkedArticle: index === 2 ? null : read(version),
				changedBy: { ...revision.author, kind: 'user' },
				createdAt: change.created_at
			}))
		);
	});

	it.each([
		{ kind: 'linked', linked_article: null },
		{ kind: 'unlinked', linked_article: { slug: 'granite' } }
	])('rejects the incomplete change %j', async (fields) => {
		const article = { article_id: ARTICLE_ID, language: 'de', slug: 'granit', title: 'Granit' };
		const entry = { id: '1', article, created_at: change.created_at, ...fields };

		expect(
			await loadAddressChangePage(
				respondWith(200, { changes: [entry], next_cursor: null }),
				'granite',
				null
			)
		).toEqual({ ok: false, failure: 'unavailable' });
	});

	it('requests only the last change for the revision history', async () => {
		const fetch = respondWith(200, { changes: [change], next_cursor: null });

		expect(await loadLastAddressChange(fetch, 'granite')).toEqual(addressChange);
		expect(fetch).toHaveBeenCalledWith(
			'/api/v1/articles/granite/language-address-changes?limit=1',
			expect.anything()
		);
	});

	it.each([
		[200, { changes: [], next_cursor: null }],
		[503, { error: { code: 'service_busy', message: '' } }]
	])('reports no last change for a response with status %i', async (status, body) => {
		expect(await loadLastAddressChange(respondWith(status, body), 'granite')).toBeNull();
	});
});

describe('redacted metadata', () => {
	const document = { schema: 1, root: ARTICLE_ID, nodes: {}, sources: {} };
	const article = { id: ARTICLE_ID, slug: 'granite', title: 'Granite', revision, document };

	it('reads the redaction markers of an article and its revision', async () => {
		const redacted = {
			...article,
			title: '',
			title_redacted: true,
			revision: {
				...revision,
				summary: '',
				summary_redacted: true,
				redacted_at: '2026-12-19T08:00:00Z'
			}
		};

		const load = await loadArticle(respondWith(200, redacted), 'granite');

		expect(load.ok && load.value.titleRedacted).toBe(true);
		expect(load.ok && load.value.revision).toMatchObject({
			summary: '',
			summaryRedacted: true,
			redactedAt: '2026-12-19T08:00:00Z'
		});
	});

	it('treats missing markers as not redacted', async () => {
		const load = await loadArticle(respondWith(200, article), 'granite');

		expect(load.ok && load.value.titleRedacted).toBeUndefined();
		expect(load.ok && load.value.revision.summaryRedacted).toBeUndefined();
		expect(load.ok && load.value.revision.redactedAt).toBeUndefined();
	});

	it('reads the redaction marker of listed articles and revision pages', async () => {
		const listed = await loadArticleList(
			respondWith(200, {
				articles: [
					{
						id: ARTICLE_ID,
						slug: 'granite',
						title: '',
						title_redacted: true,
						created_at: '2026-12-18T10:00:00Z',
						updated_at: '2026-12-18T10:00:00Z',
						revision
					}
				],
				next_cursor: null
			}),
			{ cursor: null, limit: 10 }
		);
		const page = await loadRevisionPage(
			respondWith(200, {
				head_revision_id: REVISION_ID,
				slug: 'granite',
				title: '',
				title_redacted: true,
				revisions: [{ ...revision, summary_redacted: true, summary: '' }],
				next_cursor: null
			}),
			'granite',
			null
		);

		expect(listed.ok && listed.value.articles[0].titleRedacted).toBe(true);
		expect(page.ok && page.value.titleRedacted).toBe(true);
		expect(page.ok && page.value.revisions[0].summaryRedacted).toBe(true);
	});

	it('marks removed addresses and reasons of address changes', async () => {
		const change = {
			id: REVISION_ID,
			previous_language: 'en',
			previous_slug: null,
			previous_address_id: SOURCE_ID,
			language: 'en',
			slug: 'granit',
			address_id: ARTICLE_ID,
			reason: null,
			reason_redacted: true,
			changed_by: revision.author,
			created_at: '2026-12-18T10:00:00Z'
		};

		const load = await loadAddressChangePage(
			respondWith(200, { changes: [change], next_cursor: null }),
			'granite',
			null
		);

		expect(load.ok && load.value.changes[0]).toMatchObject({
			previousSlug: null,
			previousAddressRemoved: true,
			slug: 'granit',
			addressRemoved: undefined,
			reason: null,
			reasonRedacted: true
		});
	});

	it('keeps a history page readable when a version has no address', async () => {
		const version = { article_id: SOURCE_ID, language: 'en', slug: 'granite', title: 'Granite' };
		const changes = [
			{
				id: REVISION_ID,
				kind: 'linked',
				article: { ...version, slug: null },
				linked_article: version,
				changed_by: revision.author,
				created_at: '2026-12-18T10:00:00Z'
			},
			{
				id: ARTICLE_ID,
				kind: 'unlinked',
				article: version,
				linked_article: null,
				changed_by: revision.author,
				created_at: '2026-12-18T10:00:00Z'
			}
		];

		const load = await loadAddressChangePage(
			respondWith(200, { changes, next_cursor: null }),
			'granite',
			null
		);

		expect(load.ok && load.value.changes).toHaveLength(2);
		expect(load.ok && load.value.changes[0]).toMatchObject({
			article: { slug: '', addressRemoved: true }
		});
	});

	it('keeps an article readable when its translation source has no address', async () => {
		const source = {
			article_id: SOURCE_ID,
			revision_id: REVISION_ID,
			language: 'de',
			slug: null,
			title: 'Granit',
			created_at: '2026-12-18T10:00:00Z'
		};

		const load = await loadArticle(
			respondWith(200, { ...article, translation_source: source }),
			'granite'
		);

		expect(load.ok && load.value.translationSource).toMatchObject({ addressRemoved: true });
	});
});
