// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { displayArticleTitle, isTitleMissing } from './title.ts';

describe('displayArticleTitle', () => {
	it('keeps a title', () => {
		expect(displayArticleTitle('Granite')).toBe('Granite');
		expect(isTitleMissing('Granite')).toBe(false);
	});

	it.each(['', '   ', '\n\t'])('replaces %j with the fallback', (title) => {
		expect(displayArticleTitle(title)).toBe('Untitled article');
		expect(isTitleMissing(title)).toBe(true);
	});
});
