// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { isPast, resolveEnd, toDateTimeInput } from './end-time.ts';

const now = new Date(2026, 11, 21, 14, 30, 45);

function resolveTimestamp(duration: 'days_1' | 'days_30' | 'exact', exactEnd = ''): Date {
	const end = resolveEnd({ duration, exactEnd }, now);
	if (!end.ok || end.expiresAt === null) throw new Error('no end');
	return new Date(end.expiresAt);
}

describe('resolveEnd', () => {
	it('keeps the local time of day for whole days', () => {
		expect(resolveTimestamp('days_1')).toEqual(new Date(2026, 11, 22, 14, 30, 45));
		expect(resolveTimestamp('days_30')).toEqual(new Date(2027, 0, 20, 14, 30, 45));
	});

	it('reads an exact end as local time', () => {
		expect(resolveTimestamp('exact', '2026-12-24T18:00')).toEqual(new Date(2026, 11, 24, 18, 0));
	});

	it('has no end for an unlimited duration', () => {
		expect(resolveEnd({ duration: 'unlimited', exactEnd: '2020-01-01T00:00' }, now)).toEqual({
			ok: true,
			expiresAt: null
		});
	});

	it.each([
		['', 'missing'],
		['2026-12-21T14:30', 'past'],
		['2020-01-01T00:00', 'past']
	])('rejects the exact end %j', (exactEnd, problem) => {
		expect(resolveEnd({ duration: 'exact', exactEnd }, now)).toEqual({ ok: false, problem });
	});
});

describe('toDateTimeInput', () => {
	it('round-trips to the minute in winter and summer', () => {
		for (const moment of [new Date(2026, 0, 5, 3, 7), new Date(2026, 6, 5, 23, 59)]) {
			expect(new Date(toDateTimeInput(moment))).toEqual(moment);
		}
	});
});

describe('isPast', () => {
	it('treats a missing end as never past', () => {
		expect(isPast(null, now)).toBe(false);
		expect(isPast(now.toISOString(), now)).toBe(true);
		expect(isPast(new Date(now.getTime() + 1000).toISOString(), now)).toBe(false);
	});
});
