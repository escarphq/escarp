// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { describeSourceByline, describeSourceTitle } from './source-labels.ts';

describe('describeSourceByline', () => {
	it('shortens long author lists', () => {
		expect(
			describeSourceByline({
				author: [{ family: 'A' }, { family: 'B' }, { literal: 'C Group' }],
				issued: { literal: 'circa 1900' }
			})
		).toBe('A et al., circa 1900');
	});

	it('is empty without contributors or a date', () => {
		expect(describeSourceByline({ title: 'Anonymous' })).toBe('');
	});
});

describe('describeSourceTitle', () => {
	it('falls back for missing or blank titles', () => {
		expect(describeSourceTitle({ title: '  Granite  ' })).toBe('Granite');
		expect(describeSourceTitle({ title: ' ' })).toBe('Untitled source');
	});
});
