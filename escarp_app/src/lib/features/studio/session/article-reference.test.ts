// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { readArticleReference } from './article-reference.ts';

describe('readArticleReference', () => {
	it('accepts a slug or an article id', () => {
		expect(readArticleReference('  granite ')).toBe('granite');
		expect(readArticleReference('01a28861-2eb4-7eae-969b-b9d355036e99')).toBe(
			'01a28861-2eb4-7eae-969b-b9d355036e99'
		);
	});

	it('reads the article from reader and Studio addresses', () => {
		expect(readArticleReference('https://rhemon.example/articles/lake-baikal')).toBe('lake-baikal');
		expect(readArticleReference('/articles/granite/history')).toBe('granite');
		expect(readArticleReference('http://localhost:5173/studio/granite?x=1')).toBe('granite');
	});

	it('rejects input that names no article', () => {
		expect(readArticleReference('')).toBeUndefined();
		expect(readArticleReference('two words')).toBeUndefined();
		expect(readArticleReference('https://rhemon.example/search?q=granite')).toBeUndefined();
	});
});
