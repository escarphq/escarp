// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { formatRevisionDate, formatRevisionTimestamp } from './format.ts';

describe('revision timestamps', () => {
	it('are shown in UTC with a 24-hour clock', () => {
		expect(formatRevisionTimestamp('2026-12-18T23:05:09.123456Z')).toBe(
			'December 18, 2026, 23:05 UTC'
		);
		expect(formatRevisionDate('2026-12-18T23:05:09Z')).toBe('December 18, 2026');
	});
});
