// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import type { ApiFailure } from '#lib/api/client.ts';
import {
	MAX_NOTE_LENGTH,
	MAX_REASON_LENGTH,
	readRejectedField,
	toNoticePayload,
	validateNotice
} from './notice.ts';

const now = new Date(2026, 11, 21, 14, 30);
const draft = {
	duration: 'unlimited',
	exactEnd: '',
	reason: ' Repeated vandalism ',
	internalNote: '  '
} as const;

function reject(status: number, field: string): ApiFailure {
	return { kind: 'error', status, code: 'invalid', retryAfterSeconds: null, details: { field } };
}

describe('validateNotice', () => {
	it('trims texts and sends no empty note', () => {
		const validation = validateNotice(draft, now);

		expect(validation.ok && toNoticePayload(validation.notice)).toEqual({
			reason: 'Repeated vandalism',
			internal_note: null,
			expires_at: null
		});
	});

	it('names every invalid field', () => {
		const validation = validateNotice(
			{
				duration: 'exact',
				exactEnd: '',
				reason: ' ',
				internalNote: 'a'.repeat(MAX_NOTE_LENGTH + 1)
			},
			now
		);

		expect(validation).toEqual({
			ok: false,
			errors: {
				reason: 'Enter a reason.',
				internal_note: expect.stringContaining('5000') as string,
				expires_at: 'Enter a complete date and time.'
			}
		});
	});

	it('counts characters, not UTF-16 units', () => {
		expect(
			validateNotice({ ...draft, reason: '\u{1F30B}'.repeat(MAX_REASON_LENGTH) }, now).ok
		).toBe(true);
		expect(validateNotice({ ...draft, reason: 'a'.repeat(MAX_REASON_LENGTH + 1) }, now).ok).toBe(
			false
		);
	});
});

describe('readRejectedField', () => {
	it('maps the field named by the server', () => {
		expect(readRejectedField(reject(400, 'expires_at'))).toEqual({
			expires_at: 'The end must be in the future.'
		});
	});

	it.each([
		reject(409, 'reason'),
		reject(400, 'something_new'),
		{ kind: 'unreachable' } satisfies ApiFailure
	])('leaves other failures to the caller', (failure) => {
		expect(readRejectedField(failure)).toBeNull();
	});
});
