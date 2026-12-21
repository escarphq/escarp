// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import type { ApiFailure } from '#lib/api/client.ts';
import { describeReportFailure } from './failures.ts';

function fail(status: number, code: string, details?: Record<string, unknown>): ApiFailure {
	return { kind: 'error', status, code, retryAfterSeconds: null, details };
}

describe('describeReportFailure', () => {
	it.each(['category', 'target_url', 'description', 'contact_email'])(
		'maps invalid_report to the field %s',
		(field) => {
			expect(describeReportFailure(fail(400, 'invalid_report', { field }))).toEqual({
				kind: 'field',
				field
			});
		}
	);

	it('recognizes a rejected target', () => {
		expect(describeReportFailure(fail(400, 'invalid_report', { field: 'target' }))).toEqual({
			kind: 'target'
		});
	});

	it('treats an unknown field as a general failure', () => {
		expect(describeReportFailure(fail(400, 'invalid_report', { field: 'other' }))).toMatchObject({
			kind: 'general'
		});
	});

	it('detects an unavailable report service', () => {
		expect(describeReportFailure(fail(503, 'reports_unavailable'))).toEqual({
			kind: 'unavailable'
		});
	});

	it.each([
		[429, 'rate_limited', 'Too many reports from your network. Try again later.'],
		[503, 'service_busy', 'Rhemon is handling a lot of requests right now. Try again later.']
	])('describes %s %s', (status, code, message) => {
		expect(describeReportFailure(fail(status, code))).toEqual({ kind: 'general', message });
	});

	it.each([fail(400, 'invalid_request_body'), fail(403, 'origin_not_allowed'), fail(415, 'x')])(
		'describes %j generically',
		(failure) => {
			expect(describeReportFailure(failure)).toMatchObject({ kind: 'general' });
		}
	);

	it('describes an unreachable server', () => {
		expect(describeReportFailure({ kind: 'unreachable' })).toMatchObject({ kind: 'general' });
	});
});
