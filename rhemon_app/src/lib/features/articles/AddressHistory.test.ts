// SPDX-License-Identifier: AGPL-3.0-only

import { render } from 'svelte/server';
import { describe, expect, it, vi } from 'vitest';
import AddressHistory from './AddressHistory.svelte';
import type {
	AddressChange,
	ArticleVersion,
	LanguageHistoryEntry,
	TextKindChange,
	VersionChange
} from './api.ts';
import ArticleLanguageLine from './ArticleLanguageLine.svelte';
import CurrentAddressLine from './CurrentAddressLine.svelte';

const CHANGE_ID = '01a28e00-0000-7000-8000-000000000002';

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

function readText(body: string): string {
	return body
		.replaceAll(/<[^>]+>/g, ' ')
		.replaceAll(/\s+/g, ' ')
		.trim();
}

function renderHistory(
	changes: LanguageHistoryEntry[],
	isFirstPage = true,
	nextCursor: string | null = null
) {
	return render(AddressHistory, {
		props: { address: { slug: 'granite' }, page: { changes, nextCursor }, isFirstPage }
	}).body;
}

function createChange(change: Partial<AddressChange>): AddressChange {
	return {
		id: CHANGE_ID,
		kind: 'address',
		previousLanguage: 'en',
		language: 'en',
		previousSlug: 'granite',
		slug: 'granite',
		reason: null,
		changedBy: { id: CHANGE_ID, username: 'ada', kind: 'user' },
		createdAt: '2026-12-17T14:08:00Z',
		...change
	};
}

function createVersion(version: Partial<ArticleVersion>): ArticleVersion {
	return { articleId: CHANGE_ID, language: 'en', slug: 'granite', title: 'Granite', ...version };
}

function createVersionChange(change: Partial<VersionChange>): VersionChange {
	return {
		id: CHANGE_ID,
		kind: 'linked',
		article: createVersion({}),
		linkedArticle: createVersion({ language: 'de', slug: 'granit', title: 'Granit' }),
		changedBy: { id: CHANGE_ID, username: 'ada', kind: 'user' },
		createdAt: '2026-12-17T14:08:00Z',
		...change
	};
}

describe('AddressHistory', () => {
	it.each<[string, Partial<AddressChange>, string]>([
		[
			'language',
			{ language: 'en-GB' },
			'Language changed from English to British English ' +
				'Address changed from /articles/en/granite to /articles/en-GB/granite'
		],
		[
			'first language',
			{ previousLanguage: '' },
			'Language set to English ' + 'Address changed from /articles/granite to /articles/en/granite'
		],
		[
			'slug',
			{ slug: 'granite-rock', reason: 'Tell it from the town' },
			'Address changed from /articles/en/granite to /articles/en/granite-rock ' +
				'Reason: Tell it from the town'
		],
		[
			'language and slug',
			{ language: 'de', slug: 'granit', reason: 'German title' },
			'Language changed from English to German ' +
				'Address changed from /articles/en/granite to /articles/de/granit ' +
				'Reason: German title'
		],
		[
			'language before addresses had one',
			{ language: 'de', previousSlug: null, slug: null },
			'Language changed from English to German'
		]
	])('describes a change of the %s as one entry', (_, change, description) => {
		const body = renderHistory([createChange(change)]);

		expect(body.match(/<li/g)).toHaveLength(1);
		expect(readText(body)).toBe(`December 17, 2026, 14:08 UTC by ada ${description}`);
	});

	it('shows removed addresses and reasons without links', () => {
		const body = renderHistory([
			createChange({
				previousSlug: null,
				previousAddressRemoved: true,
				addressRemoved: true,
				slug: null,
				reason: null,
				reasonRedacted: true
			})
		]);

		expect(readText(body)).toBe(
			'December 17, 2026, 14:08 UTC by ada Address changed from a removed address to a removed address Reason removed'
		);
		expect(body.match(/href="[^"]*"/g)).toEqual(['href="/@ada"']);
	});

	it('shows a version without address as text', () => {
		const body = renderHistory([
			createVersionChange({
				article: createVersion({ slug: '', addressRemoved: true, title: '' })
			})
		]);

		expect(readText(body)).toContain('Untitled article (English)');
		expect(body.match(/href="[^"]*"/g)).toEqual(['href="/@ada"', 'href="/articles/de/granit"']);
	});

	it('only links to the account', () => {
		const body = renderHistory([createChange({ language: 'de' })]);

		expect(body.match(/href="[^"]*"/g)).toEqual(['href="/@ada"']);
	});

	it.each<[string, Partial<VersionChange>, string, string[]]>([
		[
			'translated',
			{ kind: 'translated' },
			'Translation Granite (English) created from Granit (German)',
			['/articles/en/granite', '/articles/de/granit']
		],
		[
			'linked',
			{ kind: 'linked' },
			'Granite (English) linked with Granit (German)',
			['/articles/en/granite', '/articles/de/granit']
		],
		[
			'unlinked',
			{ kind: 'unlinked', linkedArticle: null },
			'Granite (English) removed from the language versions',
			['/articles/en/granite']
		]
	])('describes a %s version as one entry', (_, change, description, paths) => {
		const body = renderHistory([createVersionChange(change)]);

		expect(body.match(/<li/g)).toHaveLength(1);
		expect(readText(body)).toBe(`December 17, 2026, 14:08 UTC by ada ${description}`);
		expect(body.match(/href="[^"]*"/g)).toEqual([
			'href="/@ada"',
			...paths.map((p) => `href="${p}"`)
		]);
	});

	it('marks the language and direction of a version title', () => {
		const body = renderHistory([
			createVersionChange({
				article: createVersion({ language: 'ar', slug: 'granite-ar', title: 'غرانيت' })
			})
		]);

		expect(body).toContain('<bdi lang="ar" dir="rtl">غرانيت</bdi>');
		expect(body).toContain('<bdi lang="de" dir="ltr">Granit</bdi>');
	});

	it('escapes HTML in version titles', () => {
		const body = renderHistory([
			createVersionChange({ article: createVersion({ title: '<img src=x>' }) })
		]);

		expect(body).not.toContain('<img');
		expect(body).toContain('&lt;img src=x>');
	});

	it.each([
		[
			true,
			'The language, address and language versions have not changed since the article was created.'
		],
		[false, 'There are no changes on this page.']
	])('explains an empty list, first page: %s', (isFirstPage, explanation) => {
		expect(readText(renderHistory([], isFirstPage))).toContain(explanation);
	});

	it('links to newer and older changes', () => {
		const body = renderHistory([createChange({ language: 'de' })], false, CHANGE_ID);

		expect(body).toContain('href="/articles/granite/history/language"');
		expect(body).toContain(`href="/articles/granite/history/language?cursor=${CHANGE_ID}"`);
	});
});

describe('AddressHistory text kind', () => {
	it('describes a change of the text kind as one entry', () => {
		const change: TextKindChange = {
			id: CHANGE_ID,
			kind: 'text_kind',
			previousTextKind: 'article',
			textKind: 'curatorial',
			changedBy: { id: CHANGE_ID, username: 'ada', kind: 'user' },
			createdAt: '2026-12-17T14:08:00Z'
		};

		const body = renderHistory([change]);

		expect(body.match(/<li/g)).toHaveLength(1);
		expect(readText(body)).toBe(
			'December 17, 2026, 14:08 UTC by ada Text type changed from Article to Curatorial text'
		);
	});
});

describe('ArticleLanguageLine', () => {
	it.each([
		[
			'en',
			'2026-12-17T14:08:00Z',
			'Language: English Language, address or language versions last changed on December 17, 2026 Language and address history',
			'/articles/en/granite/history/language'
		],
		[
			'en',
			null,
			'Language: English Language and address history',
			'/articles/en/granite/history/language'
		],
		[
			'',
			null,
			'Language: Not specified Language and address history',
			'/articles/granite/history/language'
		]
	])('describes %j, changed at %j', (language, changedAt, text, historyPath) => {
		const { body } = render(ArticleLanguageLine, {
			props: { article: { slug: 'granite', language, title: 'Granite' }, changedAt }
		});

		expect(readText(body)).toBe(text);
		expect(body).toContain(`href="${historyPath}"`);
	});
});

describe('CurrentAddressLine', () => {
	it.each([
		['en', 'Language: English Address: /articles/en/granite', '/articles/en/granite'],
		['', 'Language: Not specified Address: /articles/granite', '/articles/granite']
	])('names the current language %j and address', (language, text, path) => {
		const { body } = render(CurrentAddressLine, {
			props: { article: { slug: 'granite', language, title: 'Granite' } }
		});

		expect(readText(body)).toBe(text);
		expect(body).toContain(`href="${path}"`);
	});
});
