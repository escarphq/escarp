// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { formatHex, joinFill, parseHexInput, splitFill } from './fill.ts';

describe('splitFill', () => {
	it('reads an opaque color', () => {
		expect(splitFill('#C2410C')).toEqual({ color: '#c2410c', opacity: 100 });
	});

	it('derives the opacity from the alpha channel', () => {
		expect(splitFill('#c2410c80')).toEqual({ color: '#c2410c', opacity: 50 });
	});

	it('rejects invalid fills', () => {
		expect(splitFill('red')).toBeUndefined();
		expect(splitFill('#c2410')).toBeUndefined();
		expect(splitFill(undefined)).toBeUndefined();
	});
});

describe('joinFill', () => {
	it('omits the alpha channel at full opacity', () => {
		expect(joinFill('#C2410C', 100)).toBe('#c2410c');
	});

	it('writes the alpha channel below full opacity', () => {
		expect(joinFill('#c2410c', 50)).toBe('#c2410c80');
		expect(joinFill('#c2410c', 0)).toBe('#c2410c00');
	});

	it('clamps the opacity', () => {
		expect(joinFill('#c2410c', 140)).toBe('#c2410c');
		expect(joinFill('#c2410c', -3)).toBe('#c2410c00');
	});

	it('round-trips through splitFill', () => {
		for (const opacity of [1, 25, 33, 50, 99]) {
			expect(splitFill(joinFill('#123456', opacity))?.opacity).toBe(opacity);
		}
	});
});

describe('parseHexInput', () => {
	it('accepts colors with and without a hash', () => {
		expect(parseHexInput('#AABBCC')).toEqual({ color: '#aabbcc', opacity: 100 });
		expect(parseHexInput(' aabbcc ')).toEqual({ color: '#aabbcc', opacity: 100 });
	});

	it('expands shorthand colors without changing the opacity', () => {
		expect(parseHexInput('f0a')).toEqual({ color: '#ff00aa' });
	});

	it('reads the opacity of eight-digit colors', () => {
		expect(parseHexInput('aabbcc80')).toEqual({ color: '#aabbcc', opacity: 50 });
	});

	it('rejects anything else', () => {
		expect(parseHexInput('blue')).toBeUndefined();
		expect(parseHexInput('#abcd')).toBeUndefined();
	});
});

describe('formatHex', () => {
	it('shows the color without hash in upper case', () => {
		expect(formatHex('#c2410c')).toBe('C2410C');
	});
});
