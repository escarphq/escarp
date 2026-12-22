// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it, vi } from 'vitest';
import type { ApiFetch } from '#lib/api/client.ts';
import {
	ACTOR_ID,
	ARTICLE_ID,
	ARTICLE_JSON,
	createChangeJson,
	PARENT_ID,
	REVISION_ID,
	REVISION_JSON
} from '#lib/testing/changes.ts';
import { loadChangePage, readChangePage } from './api.ts';

const OTHER_ARTICLE_JSON = {
	...ARTICLE_JSON,
	id: '01a28e00-0000-7000-8000-000000000009',
	language: 'de',
	slug: 'granit',
	title: 'Granit'
};

function readSingle(overrides: Record<string, unknown>) {
	const page = readChangePage({ changes: [createChangeJson(overrides)], next_cursor: null });
	return page?.changes[0];
}

describe('readChangePage', () => {
	it('reads a revision change', () => {
		const change = readSingle({});

		expect(change).toEqual({
			id: expect.any(String) as string,
			kind: 'edited',
			createdAt: '2026-12-18T14:32:00Z',
			article: {
				id: ARTICLE_ID,
				language: 'en',
				slug: 'granite',
				title: 'Granite',
				titleRedacted: false,
				textKind: 'article'
			},
			actor: { id: ACTOR_ID, username: 'ada', kind: 'user' },
			revision: {
				id: REVISION_ID,
				parentId: PARENT_ID,
				summary: 'Add the melting point',
				summaryRedacted: false,
				restoredFromRevisionId: null,
				revertedRevisionId: null,
				translationSource: null
			},
			details: null
		});
	});

	it('reads the cursor and an empty list', () => {
		expect(readChangePage({ changes: [], next_cursor: 'abc' })).toEqual({
			changes: [],
			nextCursor: 'abc'
		});
	});

	it('reads the pointers of restored, reverted and translated revisions', () => {
		const restored = readSingle({
			kind: 'restored',
			revision: { ...REVISION_JSON, restored_from_revision_id: 'earlier' }
		});
		const reverted = readSingle({
			kind: 'reverted',
			revision: { ...REVISION_JSON, reverted_revision_id: 'undone' }
		});
		const translated = readSingle({
			kind: 'translated',
			revision: {
				...REVISION_JSON,
				parent_id: null,
				translation_source: { article_id: 'source', revision_id: 'source-revision' }
			}
		});

		expect(restored?.revision?.restoredFromRevisionId).toBe('earlier');
		expect(reverted?.revision?.revertedRevisionId).toBe('undone');
		expect(translated?.revision?.parentId).toBeNull();
		expect(translated?.revision?.translationSource).toEqual({
			articleId: 'source',
			revisionId: 'source-revision'
		});
	});

	it.each(['language_changed', 'address_changed'])('reads the details of %s', (kind) => {
		const change = readSingle({
			kind,
			revision: null,
			details: {
				previous_language: 'en',
				language: 'de',
				previous_slug: 'granite',
				slug: 'granit',
				reason: 'Wrong language',
				reason_redacted: false
			}
		});

		expect(change?.revision).toBeNull();
		expect(change?.details).toEqual({
			type: 'address',
			previousLanguage: 'en',
			language: 'de',
			previousSlug: 'granite',
			slug: 'granit',
			reason: 'Wrong language',
			reasonRedacted: false
		});
	});

	it('keeps redacted slugs and reasons as missing values with their flag', () => {
		const change = readSingle({
			kind: 'address_changed',
			revision: null,
			details: {
				previous_language: 'en',
				language: 'en',
				previous_slug: null,
				slug: 'granite',
				reason: null,
				reason_redacted: true
			}
		});

		expect(change?.details).toMatchObject({
			previousSlug: null,
			reason: null,
			reasonRedacted: true
		});
	});

	it('reads the details of a text kind change', () => {
		const change = readSingle({
			kind: 'text_kind_changed',
			revision: null,
			details: { previous_text_kind: 'article', text_kind: 'essay' }
		});

		expect(change?.details).toEqual({
			type: 'text_kind',
			previousTextKind: 'article',
			textKind: 'essay'
		});
	});

	it('drops text kinds it does not know', () => {
		const change = readSingle({
			kind: 'text_kind_changed',
			revision: null,
			details: { previous_text_kind: 'article', text_kind: 'poem' }
		});

		expect(change?.details).toMatchObject({ previousTextKind: 'article', textKind: undefined });
	});

	it.each(['translation_linked', 'translation_unlinked'])('reads the details of %s', (kind) => {
		const change = readSingle({
			kind,
			revision: null,
			details: { linked_article: OTHER_ARTICLE_JSON }
		});

		expect(change?.details).toMatchObject({
			type: 'translation',
			linkedArticle: { slug: 'granit', language: 'de', title: 'Granit' }
		});
	});

	it('reads an unlink without a linked article', () => {
		const change = readSingle({
			kind: 'translation_unlinked',
			revision: null,
			details: { linked_article: null }
		});

		expect(change?.details).toEqual({ type: 'translation', linkedArticle: null });
	});

	it('tolerates an unknown kind and ignores its payload', () => {
		const change = readSingle({
			kind: 'protected',
			revision: null,
			details: { level: 'full', anything: [1, 2] }
		});

		expect(change).toMatchObject({ kind: 'protected', revision: null, details: null });
	});

	it('reads redacted titles and summaries', () => {
		const change = readSingle({
			article: { ...ARTICLE_JSON, title: '', title_redacted: true },
			revision: { ...REVISION_JSON, summary: '', summary_redacted: true, redacted_at: 'x' }
		});

		expect(change?.article).toMatchObject({ title: '', titleRedacted: true });
		expect(change?.revision).toMatchObject({ summary: '', summaryRedacted: true });
	});

	it('reads a missing actor as null', () => {
		expect(readSingle({ actor: null })?.actor).toBeNull();
	});

	it('reads whether the actor is a bot', () => {
		const actor = { id: ACTOR_ID, username: 'linkfixbot', kind: 'bot' };

		expect(readSingle({ actor })?.actor).toEqual(actor);
	});

	it.each([undefined, null, 'robot', 3])('reads the actor kind %j as a user', (kind) => {
		expect(readSingle({ actor: { id: ACTOR_ID, username: 'ada', kind } })?.actor?.kind).toBe(
			'user'
		);
	});

	it('does not accept an actor without a username', () => {
		expect(readSingle({ actor: { id: ACTOR_ID, username: '  ' } })?.actor).toBeNull();
	});

	it('addresses an article by its id when the slug is unusable', () => {
		const change = readSingle({ article: { ...ARTICLE_JSON, slug: null } });

		expect(change?.article.slug).toBe(ARTICLE_ID);
	});

	it('claims no language for undetermined articles', () => {
		const change = readSingle({ article: { ...ARTICLE_JSON, language: 'und' } });

		expect(change?.article.language).toBe('');
	});

	it.each([
		['a missing change list', { next_cursor: null }],
		['a missing cursor', { changes: [] }],
		[
			'a change without an article',
			{ changes: [createChangeJson({ article: null })], next_cursor: null }
		],
		['a change without a kind', { changes: [createChangeJson({ kind: 3 })], next_cursor: null }],
		[
			'a change with an invalid time',
			{ changes: [createChangeJson({ created_at: 'yesterday' })], next_cursor: null }
		],
		['a body that is no object', null]
	])('rejects %s', (_name, body) => {
		expect(readChangePage(body)).toBeNull();
	});
});

describe('loadChangePage', () => {
	function respond(status: number, body: unknown) {
		return vi.fn<ApiFetch>(() =>
			Promise.resolve(
				new Response(JSON.stringify(body), {
					status,
					headers: { 'content-type': 'application/json' }
				})
			)
		);
	}

	const QUERY = { kind: 'edited', language: 'de', bots: null, cursor: 'next' } as const;

	it('requests the public list with the filter, cursor and page size', async () => {
		const fetch = respond(200, { changes: [], next_cursor: null });

		const outcome = await loadChangePage(fetch, { kind: 'all' }, QUERY, 50);

		expect(outcome).toEqual({ ok: true, value: { changes: [], nextCursor: null } });
		expect(fetch.mock.calls[0][0]).toBe(
			'/api/v1/changes?language=de&kind=edited&cursor=next&limit=50'
		);
		expect(fetch.mock.calls[0][1]).toMatchObject({ credentials: 'omit' });
	});

	it('requests the contributions of an account', async () => {
		const fetch = respond(200, { changes: [], next_cursor: null });

		await loadChangePage(
			fetch,
			{ kind: 'account', username: 'a b' },
			{ kind: null, language: null, bots: null, cursor: null },
			10
		);

		expect(fetch.mock.calls[0][0]).toBe('/api/v1/users/a%20b/contributions?limit=10');
	});

	it('reports the error code of the API', async () => {
		const fetch = respond(400, { error: { code: 'invalid_cursor', message: '' } });

		const outcome = await loadChangePage(fetch, { kind: 'all' }, QUERY, 50);

		expect(outcome).toMatchObject({ ok: false, failure: { status: 400, code: 'invalid_cursor' } });
	});

	it('rejects a response it cannot read', async () => {
		const outcome = await loadChangePage(
			respond(200, { changes: 'none' }),
			{ kind: 'all' },
			QUERY,
			50
		);

		expect(outcome).toMatchObject({ ok: false, failure: { code: 'unexpected_response' } });
	});
});
