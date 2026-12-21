// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import type { ApiFailure } from '#lib/api/client.ts';
import { describeActionFailure, describeLoadFailure } from './failures.ts';

function fail(status: number, code: string, details?: Record<string, unknown>): ApiFailure {
	return { kind: 'error', status, code, retryAfterSeconds: null, details };
}

describe('describeActionFailure', () => {
	it('reloads the case after an invalid transition', () => {
		expect(describeActionFailure(fail(409, 'invalid_case_transition'))).toMatchObject({
			reload: true,
			field: null
		});
	});

	it('reloads the case after the case file was deleted', () => {
		expect(describeActionFailure(fail(409, 'case_file_deleted'))).toMatchObject({ reload: true });
	});

	it('puts an invalid assignee on the assignee field', () => {
		expect(describeActionFailure(fail(400, 'invalid_assignee'))).toMatchObject({
			field: 'assignee',
			reload: false
		});
	});

	it.each([
		['note', 'note'],
		['urgency', 'urgency'],
		['decision', 'decision'],
		['assigned_to', 'assignee'],
		['affected', 'affected']
	])('maps the rejected API field %s to %s', (apiField, field) => {
		expect(describeActionFailure(fail(400, 'invalid_case_event', { field }))).toMatchObject({
			field: apiField === 'assigned_to' ? null : field
		});
		expect(
			describeActionFailure(fail(400, 'invalid_case_event', { field: apiField }))
		).toMatchObject({ field, reload: false });
	});

	it('shows an unknown rejected field as a general message', () => {
		expect(describeActionFailure(fail(400, 'invalid_case_event', { field: 'kind' }))).toMatchObject(
			{
				field: null
			}
		);
	});

	it('falls back to the shared messages', () => {
		expect(describeActionFailure({ kind: 'unreachable' }).message).toContain(
			'could not be reached'
		);
		expect(describeActionFailure(fail(401, 'unauthenticated')).message).toContain('session');
		expect(describeActionFailure(fail(403, 'csrf_token_invalid')).message).toContain('Reload');
		expect(describeActionFailure(fail(500, 'internal_error')).reload).toBe(false);
	});

	it('explains a missing permission and an unavailable service', () => {
		expect(describeActionFailure(fail(403, 'permission_denied')).message).toContain('not allowed');
		expect(describeActionFailure(fail(503, 'reports_unavailable')).message).toContain(
			'encryption key'
		);
	});
});

describe('describeLoadFailure', () => {
	it.each([
		['permission_denied', 'forbidden'],
		['not_found', 'not-found'],
		['reports_unavailable', 'unavailable'],
		['invalid_query', 'failed'],
		['internal_error', 'failed']
	])('maps %s to %s', (code, kind) => {
		expect(describeLoadFailure(fail(400, code)).kind).toBe(kind);
	});

	it('maps an unreachable server to a retryable failure', () => {
		expect(describeLoadFailure({ kind: 'unreachable' }).kind).toBe('failed');
	});
});
