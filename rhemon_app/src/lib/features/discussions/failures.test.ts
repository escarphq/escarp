// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import type { ApiFailure } from '#lib/api/client.ts';
import { describeBodyProblem, describeCommentFailure } from './failures.ts';

function failure(
	status: number,
	code: string,
	extra: { retryAfterSeconds?: number; details?: Record<string, unknown> } = {}
): ApiFailure {
	return {
		kind: 'error',
		status,
		code,
		retryAfterSeconds: extra.retryAfterSeconds ?? null,
		...extra
	};
}

describe('describeCommentFailure', () => {
	it('marks a ended session', () => {
		expect(describeCommentFailure(failure(401, 'unauthenticated'))).toMatchObject({
			kind: 'session-ended'
		});
	});

	it('carries the current version of an edit conflict', () => {
		expect(
			describeCommentFailure(failure(409, 'comment_conflict', { details: { current_version: 4 } }))
		).toMatchObject({ kind: 'conflict', currentVersion: 4 });
		expect(describeCommentFailure(failure(409, 'comment_conflict'))).toMatchObject({
			kind: 'conflict',
			currentVersion: null
		});
	});

	it('explains a deleted parent', () => {
		expect(describeCommentFailure(failure(409, 'parent_deleted'))).toMatchObject({
			kind: 'parent-deleted'
		});
		expect(describeCommentFailure(failure(400, 'invalid_parent')).message).toContain('not itself');
	});

	it('names the delay of the comment limit', () => {
		const described = describeCommentFailure(
			failure(429, 'comment_limit_exceeded', { retryAfterSeconds: 300 })
		);

		expect(described.message).toContain('in 5 minutes');
	});

	it('shows the reason and the end of a restriction', () => {
		const described = describeCommentFailure(
			failure(403, 'account_restricted', {
				details: { reason: 'Repeated personal attacks', expires_at: '2027-01-05T09:30:00Z' }
			})
		);

		expect(described.message).toContain('Repeated personal attacks');
		expect(described.message).toContain('January 5, 2027, 09:30 UTC');
	});

	it('says so when a restriction has no end or no reason', () => {
		const open = describeCommentFailure(
			failure(403, 'account_restricted', { details: { reason: 'Spam', expires_at: null } })
		);
		const unexplained = describeCommentFailure(failure(403, 'account_restricted'));

		expect(open.message).toContain('no end date');
		expect(unexplained.message).toContain('no reason given');
	});

	it('maps missing comments and refused actions', () => {
		expect(describeCommentFailure(failure(404, 'not_found'))).toMatchObject({ kind: 'missing' });
		expect(describeCommentFailure(failure(403, 'permission_denied')).message).toContain(
			'not allowed'
		);
	});

	it('asks to reload after an unconfirmed session', () => {
		expect(describeCommentFailure(failure(403, 'csrf_token_invalid')).message).toContain('Reload');
	});

	it('falls back to the general messages', () => {
		expect(describeCommentFailure({ kind: 'unreachable' }).message).toContain(
			'could not be reached'
		);
		expect(describeCommentFailure(failure(500, 'unknown')).message).toContain('went wrong');
		expect(
			describeCommentFailure(failure(429, 'rate_limited', { retryAfterSeconds: 30 })).message
		).toContain('30 seconds');
	});
});

describe('describeBodyProblem', () => {
	it.each([
		['empty', 'Write something'],
		['too_long', '5000 characters'],
		['too_many_blocks', '50 paragraphs'],
		['too_many_items', '100 list items'],
		['too_many_runs', 'too much formatting']
	] as const)('describes %s', (problem, text) => {
		expect(describeBodyProblem(problem)).toContain(text);
	});
});
