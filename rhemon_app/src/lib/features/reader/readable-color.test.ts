// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { formatReadableText } from './readable-color.ts';

describe('readable text on fills', () => {
	it('chooses dark or light text for opaque fills', () => {
		expect(formatReadableText(['#ffe08a'])).toBe('#161b22');
		expect(formatReadableText(['#102a43'])).toBe('#f0f2f4');
	});

	it('follows the theme behind translucent fills', () => {
		expect(formatReadableText(['#ffe08a22'])).toBe('light-dark(#161b22, #f0f2f4)');
		expect(formatReadableText(['#102a43', '#ffe08a22'])).toBe('#f0f2f4');
	});

	it('keeps the color of the author while it is readable', () => {
		expect(formatReadableText(['#ffe08a'], '#7a1f1f')).toBe('#7a1f1f');
		expect(formatReadableText(['#ffe08a'], '#ffffff')).toBe('#161b22');
	});

	it('ignores values that are not colors', () => {
		expect(formatReadableText([undefined, 'url(x)'])).toBeUndefined();
	});
});
