// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { readDefaultAvatarColor } from './avatar.ts';

describe('readDefaultAvatarColor', () => {
	it.each([0, 3, 7])('keeps the color %i', (color) => {
		expect(readDefaultAvatarColor(color)).toBe(color);
	});

	it.each([undefined, null, -1, 8, 2.5, '3'])('falls back to the first color for %j', (value) => {
		expect(readDefaultAvatarColor(value)).toBe(0);
	});
});
