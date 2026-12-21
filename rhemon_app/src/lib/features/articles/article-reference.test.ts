// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { readArticleReference } from './article-reference.ts';

const ID = '01a28861-2eb4-7eae-969b-b9d355036e99';

describe('readArticleReference', () => {
	it.each([
		['  granite ', 'granite'],
		['de:berlin', 'de:berlin'],
		[ID, ID]
	])('accepts the plain reference %j', (input, reference) => {
		expect(readArticleReference(input)).toBe(reference);
	});

	it.each([
		['https://rhemon.example/articles/lake-baikal', 'lake-baikal'],
		['https://rhemon.example/articles/de/berlin', 'de:berlin'],
		['https://rhemon.example/articles/de/berlin?x=1#history', 'de:berlin'],
		['/articles/pt-BR/berlin/history', 'pt-BR:berlin'],
		[`/articles/de/berlin/revisions/${ID}`, 'de:berlin'],
		['/articles/und/de/history', 'de'],
		['/articles/granite/history', 'granite'],
		['/articles/granite/', 'granite'],
		[`/articles/${ID}/history`, ID]
	])('reads the article from the reader address %s', (input, reference) => {
		expect(readArticleReference(input)).toBe(reference);
	});

	it.each([
		['/articles/de', 'de'],
		['/articles/de/', 'de'],
		['/articles/de/history', 'de:history'],
		['/articles/de/history/language', 'de'],
		[`/articles/de/revisions/${ID}`, 'de'],
		['/articles/de/revisions', 'de:revisions']
	])('tells an article named like a language from a language in %s', (input, reference) => {
		expect(readArticleReference(input)).toBe(reference);
	});

	it.each([
		[`http://localhost:5173/studio/${ID}?x=1`, ID],
		['/studio/granite', 'granite'],
		['/studio/de:berlin', 'de:berlin'],
		['/studio/de%3Aberlin', 'de:berlin'],
		[`/edit/${ID}`, ID],
		['/edit/de:berlin', 'de:berlin']
	])('reads the article from the editor address %s', (input, reference) => {
		expect(readArticleReference(input)).toBe(reference);
	});

	it.each([
		'',
		'two words',
		'/articles',
		'/articles/',
		'/studio',
		'/edit',
		'/articles/%E0%A4%A',
		'https://rhemon.example/search?q=granite'
	])('rejects %j, which names no article', (input) => {
		expect(readArticleReference(input)).toBeUndefined();
	});
});
