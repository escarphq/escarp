// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, describe, expect, it, vi } from 'vitest';
import { overwriteGetLocale } from '#lib/paraglide/runtime.js';
import { describeTranslationFailure } from './translation-failures.ts';
import { linkArticleVersion, unlinkArticleVersion } from './translation-group.ts';

const GROUP_ID = '0193f1a0-0000-7000-8000-000000000001';
const OTHER_ID = '0193f1a0-0000-7000-8000-000000000003';

const fetchMock = vi.fn<typeof fetch>();

function respond(status: number, body: unknown, headers: Record<string, string> = {}) {
	fetchMock.mockReset().mockResolvedValue(
		new Response(body === null ? null : JSON.stringify(body), {
			status,
			headers: body === null ? headers : { 'content-type': 'application/json', ...headers }
		})
	);
	vi.stubGlobal('fetch', fetchMock);
}

function readToken(): string | null {
	return new Headers(fetchMock.mock.calls[0][1]?.headers).get('X-CSRF-Token');
}

afterEach(() => void vi.unstubAllGlobals());

describe('linkArticleVersion', () => {
	it('puts the other article with the token and reads the new group', async () => {
		respond(200, {
			group_id: GROUP_ID,
			translations: [{ article_id: OTHER_ID, language: 'de', slug: 'granit', title: 'Granit' }]
		});

		const result = await linkArticleVersion('csrf', 'en:granite', OTHER_ID);

		expect(fetchMock).toHaveBeenCalledExactlyOnceWith(
			'/api/v1/articles/en%3Agranite/translation-group',
			expect.objectContaining({ method: 'PUT', body: JSON.stringify({ article_id: OTHER_ID }) })
		);
		expect(readToken()).toBe('csrf');
		expect(result).toEqual({
			ok: true,
			translations: {
				groupId: GROUP_ID,
				versions: [{ articleId: OTHER_ID, language: 'de', slug: 'granit', title: 'Granit' }]
			}
		});
	});

	it('rejects an unreadable body', async () => {
		respond(200, { translations: 5 });

		expect(await linkArticleVersion('csrf', 'a', OTHER_ID)).toMatchObject({ ok: false });
	});

	it('reports the error code and details', async () => {
		respond(409, {
			error: { code: 'translation_exists', message: '', details: { article_id: 'x' } }
		});

		expect(await linkArticleVersion('csrf', 'a', OTHER_ID)).toEqual({
			ok: false,
			failure: {
				kind: 'error',
				status: 409,
				code: 'translation_exists',
				retryAfterSeconds: null,
				details: { article_id: 'x' }
			}
		});
	});
});

describe('unlinkArticleVersion', () => {
	it('deletes the article from the group that was shown', async () => {
		respond(204, null);

		expect(await unlinkArticleVersion('csrf', OTHER_ID, GROUP_ID)).toEqual({ ok: true });

		expect(fetchMock).toHaveBeenCalledExactlyOnceWith(
			`/api/v1/articles/${OTHER_ID}/translation-group?group_id=${GROUP_ID}`,
			expect.objectContaining({ method: 'DELETE', body: undefined })
		);
		expect(readToken()).toBe('csrf');
	});
});

describe('describeTranslationFailure', () => {
	function fail(status: number, code: string, retryAfterSeconds: number | null = null) {
		return describeTranslationFailure({ kind: 'error', status, code, retryAfterSeconds });
	}

	it.each([
		['language_required', 400, 'Articles without a language cannot be linked.', false],
		['unknown_article', 400, 'This article does not exist anymore.', false],
		['unknown', 404, 'This article does not exist anymore.', false],
		['translation_exists', 409, 'This language already has a version in the group.', true],
		[
			'translation_groups_differ',
			409,
			'Both articles are already linked with other language versions. Remove one of them from its group first.',
			false
		],
		[
			'translation_group_conflict',
			409,
			'The language versions changed in the meantime. The list now shows the current state.',
			true
		]
	])('describes %s', (code, status, message, listIsStale) => {
		overwriteGetLocale(() => 'en');
		expect(fail(status, code)).toEqual({ message, listIsStale });
	});

	it('names the delay of a rate limit', () => {
		overwriteGetLocale(() => 'en');
		expect(fail(429, 'rate_limited', 30).message).toBe(
			'You have linked or unlinked many articles in a short time. Try again in 30 seconds.'
		);
	});

	it.each([
		['unauthenticated', 401],
		['csrf_token_invalid', 403]
	])('uses the session messages for %s', (code, status) => {
		expect(fail(status, code).message).not.toBe('');
		expect(fail(status, code).listIsStale).toBe(false);
	});

	it('describes an unreachable server', () => {
		expect(describeTranslationFailure({ kind: 'unreachable' }).message).not.toBe('');
	});
});
