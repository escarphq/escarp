// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, describe, expect, it, vi } from 'vitest';
import type { ArticleDocument } from '#lib/features/documents/types.ts';
import { draftApi, readDraftTarget, type DraftMetadata } from './api.ts';

const DOCUMENT: ArticleDocument = { schema: 1, root: 'a', nodes: {}, sources: {}, future: true };
const GENERATION = 3;
const METADATA = {
	id: 'draft',
	kind: 'article',
	version: 3,
	article_id: 'article',
	base_revision_id: 'revision',
	slug: null,
	language: 'und',
	title: 'Granite',
	created_at: '2026-12-18T10:00:00Z',
	updated_at: '2026-12-18T11:00:00Z'
};

function respondWith(...responses: { status: number; body: unknown }[]) {
	const fetch = vi.fn<(url: string, init: RequestInit) => Promise<Response>>(() => {
		const { status, body } = responses.shift() ?? { status: 500, body: null };
		const headers = { 'content-type': 'application/json' };
		return Promise.resolve(new Response(JSON.stringify(body), { status, headers }));
	});
	vi.stubGlobal('fetch', fetch);
	return fetch;
}

function readRequest(fetch: ReturnType<typeof respondWith>, index = 0) {
	const [url, init] = fetch.mock.calls[index];
	return { url, method: init.method, headers: init.headers, body: init.body as string };
}

afterEach(() => vi.unstubAllGlobals());

describe('draftApi', () => {
	it('loads the CSRF token before the account it belongs to', async () => {
		const account = { id: 'account', username: 'ada', display_name: 'Ada' };
		const fetch = respondWith(
			{ status: 200, body: { session: {}, csrf_token: 'token' } },
			{ status: 200, body: { account } }
		);
		const lookup = await draftApi.loadCredentials();
		expect(lookup).toMatchObject({ kind: 'signed-in', credentials: { csrfToken: 'token' } });
		expect(fetch.mock.calls.map(([url]) => url)).toEqual([
			'/api/v1/auth/session',
			'/api/v1/account'
		]);
	});

	it('creates a draft of an article with its base revision', async () => {
		const fetch = respondWith({ status: 201, body: { draft: METADATA, diagnostics: [] } });
		const target = { kind: 'article', articleId: 'article', baseRevisionId: 'revision' } as const;
		const result = await draftApi.create('token', target, DOCUMENT, GENERATION);
		expect(result).toMatchObject({ ok: true, value: { draft: { version: 3 } } });
		const request = readRequest(fetch);
		expect(request).toMatchObject({ method: 'POST', headers: { 'X-CSRF-Token': 'token' } });
		expect(JSON.parse(request.body)).toEqual({
			kind: 'article',
			article_id: 'article',
			base_revision_id: 'revision',
			document: DOCUMENT,
			redaction_generation: GENERATION
		});
	});

	it('reads the redaction generation of a loaded draft and treats a missing one as the oldest', async () => {
		respondWith(
			{
				status: 200,
				body: { draft: METADATA, diagnostics: [], document: DOCUMENT, redaction_generation: 7 }
			},
			{ status: 200, body: { draft: METADATA, diagnostics: [], document: DOCUMENT } }
		);
		expect(await draftApi.load('draft')).toMatchObject({ value: { redactionGeneration: 7 } });
		expect(await draftApi.load('draft')).toMatchObject({ value: { redactionGeneration: 0 } });
	});

	it('saves with the version it is based on', async () => {
		const fetch = respondWith({ status: 200, body: { draft: METADATA, diagnostics: [] } });
		const target = { kind: 'new', slug: 'granite', language: 'de' } as const;
		await draftApi.save('token', { id: 'draft', version: 2 }, target, DOCUMENT, GENERATION);
		const request = readRequest(fetch);
		expect(request).toMatchObject({ method: 'PUT', url: '/api/v1/drafts/draft' });
		expect(JSON.parse(request.body)).toEqual({
			version: 2,
			slug: 'granite',
			language: 'de',
			document: DOCUMENT,
			redaction_generation: GENERATION
		});
	});

	it('creates a draft of a new article with its language', async () => {
		const fetch = respondWith({ status: 201, body: { draft: METADATA, diagnostics: [] } });
		const target = { kind: 'new', slug: null, language: 'de' } as const;
		await draftApi.create('token', target, DOCUMENT, GENERATION);
		expect(JSON.parse(readRequest(fetch).body)).toEqual({
			kind: 'article',
			language: 'de',
			document: DOCUMENT,
			redaction_generation: GENERATION
		});
	});

	it('sends the text type of a new article and reads it back', async () => {
		const draft = { ...METADATA, article_id: null, base_revision_id: null, text_kind: 'essay' };
		const fetch = respondWith(
			{ status: 201, body: { draft, diagnostics: [] } },
			{ status: 200, body: { draft, diagnostics: [] } }
		);
		const target = { kind: 'new', slug: null, language: 'de', textKind: 'essay' } as const;
		const created = await draftApi.create('token', target, DOCUMENT, GENERATION);
		await draftApi.save('token', { id: 'draft', version: 1 }, target, DOCUMENT, GENERATION);
		expect(JSON.parse(readRequest(fetch).body)).toMatchObject({ text_kind: 'essay' });
		expect(JSON.parse(readRequest(fetch, 1).body)).toMatchObject({ text_kind: 'essay' });
		expect(created.ok && readDraftTarget(created.value.draft)).toMatchObject({
			kind: 'new',
			textKind: 'essay'
		});
	});

	it('never sends a text type for drafts of existing articles or profiles', async () => {
		const saved = { status: 200, body: { draft: METADATA, diagnostics: [] } };
		const fetch = respondWith(saved, saved);
		const article = { kind: 'article', articleId: 'article', baseRevisionId: 'revision' } as const;
		const profile = { kind: 'profile', baseRevisionId: null, language: 'en' } as const;
		await draftApi.create('token', article, DOCUMENT, GENERATION);
		await draftApi.create('token', profile, DOCUMENT, GENERATION);
		for (const index of [0, 1]) {
			expect(JSON.parse(readRequest(fetch, index).body)).not.toHaveProperty('text_kind');
		}
	});

	it('always sends the language of a profile draft', async () => {
		const draft = { ...METADATA, kind: 'profile', article_id: null, language: 'en' };
		const saved = { status: 200, body: { draft, diagnostics: [] } };
		const fetch = respondWith(saved, saved);
		const target = { kind: 'profile', baseRevisionId: null, language: 'en' } as const;

		const created = await draftApi.create('token', target, DOCUMENT, GENERATION);
		await draftApi.save(
			'token',
			{ id: 'draft', version: 3 },
			{ ...target, baseRevisionId: 'revision' },
			DOCUMENT,
			GENERATION
		);

		expect(created).toMatchObject({ value: { draft: { kind: 'profile', language: 'en' } } });
		expect(JSON.parse(readRequest(fetch).body)).toEqual({
			kind: 'profile',
			language: 'en',
			document: DOCUMENT,
			redaction_generation: GENERATION
		});
		expect(JSON.parse(readRequest(fetch, 1).body)).toEqual({
			version: 3,
			base_revision_id: 'revision',
			language: 'en',
			document: DOCUMENT,
			redaction_generation: GENERATION
		});
	});

	it('publishes a profile without a summary', async () => {
		const fetch = respondWith({
			status: 200,
			body: {
				profile_document: {
					revision_id: 'revision',
					published_at: '2026-12-18T12:00:00Z',
					language: 'en',
					visibility: 'public',
					document: DOCUMENT
				}
			}
		});
		const result = await draftApi.publish(
			'token',
			{ id: 'draft', version: 3 },
			{ kind: 'profile' }
		);
		expect(result).toMatchObject({
			value: { kind: 'profile', profile: { revisionId: 'revision', language: 'en' } }
		});
		expect(JSON.parse(readRequest(fetch).body)).toEqual({ version: 3 });
	});

	it('reads the licence consent of a draft and sends the confirmed licence on publication', async () => {
		const licence = { key: 'CC-BY-SA-4.0', terms_version: '2026-12' };
		const fetch = respondWith(
			{
				status: 200,
				body: {
					draft: METADATA,
					diagnostics: [],
					licence_consent: { required: true, licence, reason: 'terms_changed' }
				}
			},
			{ status: 200, body: { draft: METADATA, diagnostics: [] } }
		);
		const saved = await draftApi.save(
			'token',
			{ id: 'draft', version: 2 },
			{ kind: 'article', articleId: 'article', baseRevisionId: 'revision' },
			DOCUMENT,
			GENERATION
		);
		expect(saved).toMatchObject({
			ok: true,
			value: {
				licenceConsent: {
					required: true,
					licence: { key: 'CC-BY-SA-4.0', termsVersion: '2026-12' },
					reason: 'terms_changed'
				}
			}
		});
		await draftApi.publish(
			'token',
			{ id: 'draft', version: 3 },
			{ kind: 'article', summary: 'Fix', licence: { key: 'CC-BY-SA-4.0', termsVersion: '2026-12' } }
		);
		expect(JSON.parse(readRequest(fetch, 1).body)).toEqual({
			version: 3,
			summary: 'Fix',
			licence
		});
	});

	it('passes on public error details', async () => {
		const error = { code: 'draft_conflict', message: '', details: { current_version: 4 } };
		respondWith({ status: 409, body: { error } });
		const result = await draftApi.load('draft');
		expect(result).toMatchObject({
			ok: false,
			failure: { code: 'draft_conflict', details: { current_version: 4 } }
		});
	});

	it('does not treat an unreadable response as a saved draft', async () => {
		respondWith({ status: 200, body: { draft: { id: 'draft' } } });
		const target = { kind: 'new', slug: null, language: 'und' } as const;
		const result = await draftApi.save(
			'token',
			{ id: 'draft', version: 2 },
			target,
			DOCUMENT,
			GENERATION
		);
		expect(result).toMatchObject({ ok: false, failure: { code: 'unexpected_response' } });
	});

	describe('translations', () => {
		const SOURCE = { article_id: 'original', revision_id: 'original-revision' };
		const TRANSLATION = { ...METADATA, article_id: null, base_revision_id: null, language: 'de' };

		it('sends the source revision when a translation draft is created', async () => {
			const fetch = respondWith({ status: 201, body: { draft: TRANSLATION, diagnostics: [] } });
			const target = {
				kind: 'new',
				slug: null,
				language: 'de',
				translationSource: { articleId: 'original', revisionId: 'original-revision' }
			} as const;
			await draftApi.create('token', target, DOCUMENT, GENERATION);
			expect(JSON.parse(readRequest(fetch).body)).toEqual({
				kind: 'article',
				language: 'de',
				translation_source_revision_id: 'original-revision',
				document: DOCUMENT,
				redaction_generation: GENERATION
			});
		});

		it('never sends the source revision when a draft is saved', async () => {
			const fetch = respondWith({ status: 200, body: { draft: TRANSLATION, diagnostics: [] } });
			const target = {
				kind: 'new',
				slug: 'granit',
				language: 'de',
				translationSource: { articleId: 'original', revisionId: 'original-revision' }
			} as const;
			await draftApi.save('token', { id: 'draft', version: 1 }, target, DOCUMENT, GENERATION);
			expect(JSON.parse(readRequest(fetch).body)).toEqual({
				version: 1,
				slug: 'granit',
				language: 'de',
				document: DOCUMENT,
				redaction_generation: GENERATION
			});
		});

		it('reads the source of a translation draft', async () => {
			respondWith({
				status: 200,
				body: {
					draft: { ...TRANSLATION, translation_source: SOURCE },
					diagnostics: [],
					document: DOCUMENT
				}
			});
			const result = await draftApi.load('draft');
			expect(result).toMatchObject({
				ok: true,
				value: {
					draft: {
						translationSource: { articleId: 'original', revisionId: 'original-revision' }
					}
				}
			});
		});

		it.each([
			['is missing', undefined],
			['is null', null]
		])('reads a draft whose source %s as no translation', async (_, translationSource) => {
			respondWith({
				status: 200,
				body: { drafts: [{ ...TRANSLATION, translation_source: translationSource }] }
			});
			const result = await draftApi.list();
			expect(result).toMatchObject({ ok: true, value: [{ translationSource: null }] });
		});

		it.each([
			['a string', 'original'],
			['an array', []],
			['without a revision', { article_id: 'original' }],
			['without an article', { revision_id: 'original-revision' }],
			['with numbers', { article_id: 1, revision_id: 2 }]
		])('rejects a source that is %s', async (_, translationSource) => {
			respondWith({
				status: 200,
				body: { drafts: [{ ...TRANSLATION, translation_source: translationSource }] }
			});
			const result = await draftApi.list();
			expect(result).toMatchObject({ ok: false, failure: { code: 'unexpected_response' } });
		});

		it('keeps the source in the target of a draft of a new article', () => {
			const translationSource = { articleId: 'original', revisionId: 'original-revision' };
			const draft: DraftMetadata = {
				id: 'draft',
				kind: 'article',
				version: 1,
				articleId: null,
				baseRevisionId: null,
				slug: 'granit',
				language: 'de',
				translationSource,
				title: 'Granit',
				updatedAt: '2026-12-18T11:00:00Z'
			};
			expect(readDraftTarget(draft)).toEqual({
				kind: 'new',
				slug: 'granit',
				language: 'de',
				textKind: 'article',
				translationSource
			});
			expect(readDraftTarget({ ...draft, translationSource: null })).toEqual({
				kind: 'new',
				slug: 'granit',
				language: 'de',
				textKind: 'article'
			});
		});
	});
});
