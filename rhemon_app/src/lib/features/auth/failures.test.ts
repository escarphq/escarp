// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { overwriteGetLocale } from '#lib/paraglide/runtime.js';
import { describeGeneralFailure, describeRetryDelay } from './failures.ts';

describe('describeRetryDelay', () => {
	it.each([
		[null, 'in a moment', 'in Kürze'],
		[1, 'in 1 second', 'in 1 Sekunde'],
		[59, 'in 59 seconds', 'in 59 Sekunden'],
		[60, 'in 1 minute', 'in 1 Minute'],
		[61, 'in 2 minutes', 'in 2 Minuten'],
		[3600, 'in 60 minutes', 'in 60 Minuten'],
		[3601, 'in 2 hours', 'in 2 Stunden'],
		[86400, 'in 24 hours', 'in 24 Stunden']
	])('describes %s seconds', (seconds, english, german) => {
		overwriteGetLocale(() => 'en');
		expect(describeRetryDelay(seconds)).toBe(english);

		overwriteGetLocale(() => 'de');
		expect(describeRetryDelay(seconds)).toBe(german);
	});
});

describe('describeGeneralFailure', () => {
	it('uses the language at the time of the failure', () => {
		const failure = {
			kind: 'error',
			status: 429,
			code: 'rate_limited',
			retryAfterSeconds: 120
		} as const;

		overwriteGetLocale(() => 'en');
		expect(describeGeneralFailure(failure)).toBe(
			'Too many attempts from your network. Try again in 2 minutes.'
		);
		overwriteGetLocale(() => 'de');
		expect(describeGeneralFailure(failure)).toBe(
			'Zu viele Versuche aus deinem Netzwerk. Versuche es in 2 Minuten erneut.'
		);
	});
});
