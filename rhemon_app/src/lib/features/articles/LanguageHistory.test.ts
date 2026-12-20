// SPDX-License-Identifier: AGPL-3.0-only

import { render } from 'svelte/server';
import { describe, expect, it } from 'vitest';
import type { LanguageChange } from './api.ts';
import ArticleLanguageLine from './ArticleLanguageLine.svelte';
import LanguageHistory from './LanguageHistory.svelte';

const CHANGE_ID = '01a28e00-0000-7000-8000-000000000002';

function readText(body: string): string {
	return body
		.replaceAll(/<[^>]+>/g, ' ')
		.replaceAll(/\s+/g, ' ')
		.trim();
}

function renderHistory(
	changes: LanguageChange[],
	isFirstPage = true,
	nextCursor: string | null = null
) {
	return render(LanguageHistory, {
		props: { address: { slug: 'granite' }, page: { changes, nextCursor }, isFirstPage }
	}).body;
}

function createChange(previousLanguage: string, language: string): LanguageChange {
	return {
		id: CHANGE_ID,
		previousLanguage,
		language,
		changedBy: { id: CHANGE_ID, username: 'ada' },
		createdAt: '2026-12-17T14:08:00Z'
	};
}

describe('LanguageHistory', () => {
	it.each([
		['en', 'en-GB', 'Changed from English to British English'],
		['', 'en', 'Set to English']
	])('describes the change from %j to %j', (previous, language, description) => {
		const text = readText(renderHistory([createChange(previous, language)]));

		expect(text).toContain('December 17, 2026, 14:08 UTC by ada');
		expect(text).toContain(description);
	});

	it('does not link to revisions', () => {
		const body = renderHistory([createChange('en', 'de')]);

		expect(body.match(/href="[^"]*"/g)).toEqual(['href="/@ada"']);
	});

	it.each([
		[true, 'The language has not changed since the article was created.'],
		[false, 'There are no language changes on this page.']
	])('explains an empty list, first page: %s', (isFirstPage, explanation) => {
		expect(readText(renderHistory([], isFirstPage))).toContain(explanation);
	});

	it('links to newer and older changes', () => {
		const body = renderHistory([createChange('en', 'de')], false, CHANGE_ID);

		expect(body).toContain('href="/articles/granite/history/language"');
		expect(body).toContain(`href="/articles/granite/history/language?cursor=${CHANGE_ID}"`);
	});
});

describe('ArticleLanguageLine', () => {
	it.each([
		[
			'en',
			'2026-12-17T14:08:00Z',
			'Language: English Last changed on December 17, 2026 Language history',
			'/articles/en/granite/history/language'
		],
		['en', null, 'Language: English Language history', '/articles/en/granite/history/language'],
		['', null, 'Language: Not specified Language history', '/articles/granite/history/language']
	])('describes %j, changed at %j', (language, changedAt, text, historyPath) => {
		const { body } = render(ArticleLanguageLine, {
			props: { article: { slug: 'granite', language, title: 'Granite' }, changedAt }
		});

		expect(readText(body)).toBe(text);
		expect(body).toContain(`href="${historyPath}"`);
	});
});
