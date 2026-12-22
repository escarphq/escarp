// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, describe, expect, it, vi } from 'vitest';
import type { ApiFailure } from '#lib/api/client.ts';
import { EDIT_REVISION_ID, HEAD_REVISION_ID } from '#lib/testing/comparison-fixtures.ts';
import {
	describeRevertFailure,
	describeRevertReason,
	publishRevert,
	readRevertPreview
} from './revert.ts';

function createFailure(code: string, details?: Record<string, unknown>, status = 409): ApiFailure {
	return { kind: 'error', status, code, retryAfterSeconds: null, details };
}

afterEach(() => vi.unstubAllGlobals());

describe('readRevertPreview', () => {
	it('treats an unknown state as not reversible', () => {
		expect(
			readRevertPreview({
				base_revision_id: HEAD_REVISION_ID,
				changes: [
					{ id: 'a', status: 'applicable', reason: null },
					{ id: 'b', status: 'postponed', reason: 'review' }
				]
			})
		).toEqual({
			baseRevisionId: HEAD_REVISION_ID,
			changes: [
				{ id: 'a', status: 'applicable', reason: null },
				{ id: 'b', status: 'conflict', reason: 'review' }
			]
		});
	});

	it.each([null, {}, { base_revision_id: 'x' }, { base_revision_id: 'x', changes: [{}] }])(
		'rejects %j',
		(body) => {
			expect(readRevertPreview(body)).toBeNull();
		}
	);
});

describe('describeRevertReason', () => {
	it('gives every known reason its own sentence', () => {
		const reasons = [
			'changed_since',
			'missing_element',
			'missing_parent',
			'dependent_change',
			'redacted',
			'invalid_result',
			'something_new'
		].map((reason) => describeRevertReason({ status: 'conflict', reason }));

		expect(new Set(reasons).size).toBe(reasons.length);
	});
});

describe('describeRevertFailure', () => {
	it('asks for a new look after a newer publication', () => {
		expect(describeRevertFailure(createFailure('revision_conflict')).kind).toBe('outdated');
	});

	it('names the changes that conflict', () => {
		const failure = describeRevertFailure(
			createFailure('revert_conflict', {
				changes: [{ id: 'a', reason: 'changed_since' }, { reason: 'x' }, { id: 'b' }]
			})
		);

		expect(failure).toMatchObject({
			kind: 'conflict',
			conflicts: new Map([
				['a', 'changed_since'],
				['b', null]
			])
		});
	});

	it('explains a protected article with its end', () => {
		const { message } = describeRevertFailure(
			createFailure('article_protected', { expires_at: '2027-01-05T10:00:00Z' }, 403)
		);

		expect(message).toContain('protected');
		expect(message).toContain('January 5, 2027, 10:00 UTC');
	});

	it('explains a restricted account with its reason and without an unknown end', () => {
		const { message } = describeRevertFailure(
			createFailure('account_restricted', { reason: 'Repeated vandalism', expires_at: null }, 403)
		);

		expect(message).toContain('Reason: Repeated vandalism');
		expect(message).not.toContain('ends on');
	});

	it.each([
		['nothing_to_revert', 'nothing to undo'],
		['invalid_changes', 'Reload the page'],
		['media_removed', 'images'],
		['redacted_title', 'title'],
		['unsupported_document', 'cannot publish anymore'],
		['unauthenticated', 'Sign in again'],
		['rate_limited', 'many changes'],
		['a_future_code', 'went wrong']
	])('explains %s', (code, text) => {
		expect(describeRevertFailure(createFailure(code))).toMatchObject({
			kind: 'blocked',
			message: expect.stringContaining(text) as string
		});
	});
});

describe('publishRevert', () => {
	it('sends the chosen changes with the confirmed licence', async () => {
		const fetch = vi.fn<(path: string, init?: RequestInit) => Promise<Response>>((path) =>
			Promise.resolve(
				path === '/api/v1/auth/session'
					? Response.json({ csrf_token: 'token' })
					: Response.json({ error: { code: 'nothing_to_revert' } }, { status: 409 })
			)
		);
		vi.stubGlobal('fetch', fetch);

		await publishRevert({
			article: 'en:granite',
			revisionId: EDIT_REVISION_ID,
			baseRevisionId: HEAD_REVISION_ID,
			changeIds: ['a', 'b'],
			summary: ' Undo ',
			licence: { key: 'CC-BY-SA-4.0', termsVersion: '1' }
		});

		const [path, init] = fetch.mock.calls[1];
		expect(path).toBe(`/api/v1/articles/en%3Agranite/revisions/${EDIT_REVISION_ID}/revert`);
		expect(init?.headers).toMatchObject({ 'X-CSRF-Token': 'token' });
		expect(JSON.parse(init?.body as string)).toEqual({
			base_revision_id: HEAD_REVISION_ID,
			changes: ['a', 'b'],
			summary: 'Undo',
			licence: { key: 'CC-BY-SA-4.0', terms_version: '1' }
		});
	});
});
