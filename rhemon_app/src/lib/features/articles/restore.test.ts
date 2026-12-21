// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, describe, expect, it, vi } from 'vitest';
import type { ApiFailure } from '#lib/api/client.ts';
import { m } from '#lib/paraglide/messages.js';
import { describeRestoreFailure, restoreRevision } from './restore.ts';

const ARTICLE_ID = '0193f1a0-0000-7000-8000-000000000001';
const REVISION_ID = '0193f1a0-0000-7000-8000-000000000002';
const HEAD_REVISION_ID = '0193f1a0-0000-7000-8000-000000000003';
const CSRF_TOKEN = 'csrf-token-value';
const MEDIA_ID = '0193f1a0-0000-7000-8000-000000000009';
const RETRY_AFTER_MINUTES = 3;
const SECONDS_PER_MINUTE = 60;
const CONFLICT_STATUS = 409;
const TOO_MANY_REQUESTS_STATUS = 429;

function createError(
	status: number,
	code: string,
	extra: Partial<Extract<ApiFailure, { kind: 'error' }>> = {}
): ApiFailure {
	return { kind: 'error', status, code, retryAfterSeconds: null, ...extra };
}

const restoredArticle = {
	id: ARTICLE_ID,
	slug: 'granite',
	language: 'en',
	title: 'Granite',
	revision: {
		id: HEAD_REVISION_ID,
		parent_id: REVISION_ID,
		author: null,
		summary: '',
		created_at: '2026-12-18T10:00:00Z'
	},
	document: { schema: 1, root: ARTICLE_ID, nodes: {}, sources: {} }
};

function stubRestoreEndpoint(restoreResponse: Response) {
	const fetch = vi.fn((path: string) =>
		Promise.resolve(
			path === '/api/v1/auth/session' ? Response.json({ csrf_token: CSRF_TOKEN }) : restoreResponse
		)
	);
	vi.stubGlobal('fetch', fetch);
	return fetch;
}

afterEach(() => vi.unstubAllGlobals());

describe('describeRestoreFailure', () => {
	it.each(['redacted_content', 'invalid_redaction_marker', 'redacted_title'])(
		'blocks %s',
		(code) => {
			const failure = describeRestoreFailure(createError(CONFLICT_STATUS, code));

			expect(failure.kind).toBe('blocked');
			expect(failure.message).toBe(
				code === 'redacted_title' ? m.revision_restore_error_title() : m.redaction_failed_content()
			);
		}
	);

	it('marks a newer head revision as outdated', () => {
		const failure = describeRestoreFailure(
			createError(CONFLICT_STATUS, 'revision_conflict', {
				details: { head_revision_id: HEAD_REVISION_ID }
			})
		);

		expect(failure.kind).toBe('outdated');
		expect(failure.message).toContain('newer version');
	});

	it('marks an already current version as current', () => {
		const failure = describeRestoreFailure(createError(CONFLICT_STATUS, 'revision_is_current'));

		expect(failure).toMatchObject({ kind: 'current' });
		expect(failure.message).toContain('already the current version');
	});

	it('names a single removed image in the singular', () => {
		const failure = describeRestoreFailure(
			createError(CONFLICT_STATUS, 'media_removed', { details: { media_ids: [MEDIA_ID] } })
		);

		expect(failure.kind).toBe('blocked');
		expect(failure.message).toContain('contains an image');
	});

	it('counts several removed images in the plural', () => {
		const failure = describeRestoreFailure(
			createError(CONFLICT_STATUS, 'media_removed', {
				details: { media_ids: [MEDIA_ID, `${MEDIA_ID}-b`, `${MEDIA_ID}-c`] }
			})
		);

		expect(failure.kind).toBe('blocked');
		expect(failure.message).toContain('contains 3 images');
	});

	it('assumes one removed image when the details are missing', () => {
		const failure = describeRestoreFailure(createError(CONFLICT_STATUS, 'media_removed'));

		expect(failure.message).toContain('contains an image');
	});

	it.each(['unsupported_document', 'unsupported_schema_version'])(
		'blocks restoring for %s',
		(code) => {
			const failure = describeRestoreFailure(createError(CONFLICT_STATUS, code));

			expect(failure.kind).toBe('blocked');
			expect(failure.message).toContain('cannot publish anymore');
		}
	);

	it('explains the daily restore limit and the retry delay', () => {
		const failure = describeRestoreFailure(
			createError(TOO_MANY_REQUESTS_STATUS, 'restore_limit_reached', {
				retryAfterSeconds: RETRY_AFTER_MINUTES * SECONDS_PER_MINUTE
			})
		);

		expect(failure.kind).toBe('blocked');
		expect(failure.message).toContain('daily limit');
		expect(failure.message).toContain('in 3 minutes');
	});

	it('explains the general rate limit differently from the restore limit', () => {
		const limit = describeRestoreFailure(
			createError(TOO_MANY_REQUESTS_STATUS, 'restore_limit_reached')
		);
		const rateLimited = describeRestoreFailure(
			createError(TOO_MANY_REQUESTS_STATUS, 'rate_limited')
		);

		expect(rateLimited.kind).toBe('blocked');
		expect(rateLimited.message).toContain('many changes in a short time');
		expect(rateLimited.message).not.toBe(limit.message);
	});

	it('asks for the licence consent when the server requires it', () => {
		const failure = describeRestoreFailure(
			createError(CONFLICT_STATUS, 'licence_consent_required', {
				details: { licence: { key: 'CC-BY-SA-4.0', terms_version: '1' }, reason: 'terms_changed' }
			})
		);

		expect(failure).toEqual({
			kind: 'consent',
			consent: {
				required: true,
				licence: { key: 'CC-BY-SA-4.0', termsVersion: '1' },
				reason: 'terms_changed'
			},
			message: 'Confirm the license to publish.'
		});
	});

	it('falls back to a generic message for other failures', () => {
		const failure = describeRestoreFailure(createError(500, 'internal_error'));

		expect(failure.kind).toBe('blocked');
		expect(failure.message).toContain('Something went wrong');
	});
});

describe('restoreRevision', () => {
	it('posts the base revision with the CSRF token to the encoded restore address', async () => {
		const fetch = stubRestoreEndpoint(Response.json(restoredArticle, { status: 201 }));

		const result = await restoreRevision({
			article: 'en:granite',
			revisionId: REVISION_ID,
			baseRevisionId: HEAD_REVISION_ID,
			summary: 'Undo vandalism'
		});

		expect(result).toMatchObject({ ok: true, article: { slug: 'granite' } });
		const [path, init] = fetch.mock.calls[1] as unknown as [string, RequestInit];
		expect(path).toBe(`/api/v1/articles/en%3Agranite/revisions/${REVISION_ID}/restore`);
		expect(init.method).toBe('POST');
		expect(new Headers(init.headers).get('X-CSRF-Token')).toBe(CSRF_TOKEN);
		expect(JSON.parse(init.body as string)).toEqual({
			base_revision_id: HEAD_REVISION_ID,
			summary: 'Undo vandalism'
		});
	});

	it('sends a confirmed licence with the restore', async () => {
		const fetch = stubRestoreEndpoint(Response.json(restoredArticle, { status: 201 }));

		await restoreRevision({
			article: 'en:granite',
			revisionId: REVISION_ID,
			baseRevisionId: HEAD_REVISION_ID,
			summary: '',
			licence: { key: 'CC-BY-SA-4.0', termsVersion: '1' }
		});

		const [, init] = fetch.mock.calls[1] as unknown as [string, RequestInit];
		expect(JSON.parse(init.body as string)).toEqual({
			base_revision_id: HEAD_REVISION_ID,
			licence: { key: 'CC-BY-SA-4.0', terms_version: '1' }
		});
	});

	it('trims the summary', async () => {
		const fetch = stubRestoreEndpoint(Response.json(restoredArticle, { status: 201 }));

		await restoreRevision({
			article: 'en:granite',
			revisionId: REVISION_ID,
			baseRevisionId: HEAD_REVISION_ID,
			summary: '  Undo vandalism \n'
		});

		const [, init] = fetch.mock.calls[1] as unknown as [string, RequestInit];
		expect(JSON.parse(init.body as string)).toEqual({
			base_revision_id: HEAD_REVISION_ID,
			summary: 'Undo vandalism'
		});
	});

	it('omits a blank summary', async () => {
		const fetch = stubRestoreEndpoint(Response.json(restoredArticle, { status: 201 }));

		await restoreRevision({
			article: 'en:granite',
			revisionId: REVISION_ID,
			baseRevisionId: HEAD_REVISION_ID,
			summary: '   '
		});

		const [, init] = fetch.mock.calls[1] as unknown as [string, RequestInit];
		expect(JSON.parse(init.body as string)).toEqual({ base_revision_id: HEAD_REVISION_ID });
	});

	it('reports a conflict from the server as outdated', async () => {
		stubRestoreEndpoint(
			Response.json(
				{
					error: {
						code: 'revision_conflict',
						message: '',
						details: { head_revision_id: HEAD_REVISION_ID }
					}
				},
				{ status: CONFLICT_STATUS }
			)
		);

		const result = await restoreRevision({
			article: 'en:granite',
			revisionId: REVISION_ID,
			baseRevisionId: REVISION_ID,
			summary: ''
		});

		expect(result).toMatchObject({ ok: false, failure: { kind: 'outdated' } });
	});

	it('does not send the restore when the session cannot be confirmed', async () => {
		const fetch = vi.fn(() =>
			Promise.resolve(
				Response.json({ error: { code: 'unauthenticated', message: '' } }, { status: 401 })
			)
		);
		vi.stubGlobal('fetch', fetch);

		const result = await restoreRevision({
			article: 'en:granite',
			revisionId: REVISION_ID,
			baseRevisionId: HEAD_REVISION_ID,
			summary: ''
		});

		expect(result).toMatchObject({ ok: false, failure: { kind: 'blocked' } });
		expect(fetch).toHaveBeenCalledTimes(1);
	});
});
