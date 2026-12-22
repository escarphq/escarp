// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { ArticleDocument } from '#lib/features/documents/types.ts';
import type { ArticleSearchResult } from '#lib/features/search/api.ts';
import SearchResultList from '#lib/features/search/SearchResultList.svelte';
import { setLocale } from '#lib/paraglide/runtime.js';
import {
	ACCOUNT_NAME,
	TEST_AVATAR_COLOR,
	closePage,
	createArticle,
	openPage,
	query,
	signInTestAccount,
	signOutTestAccount
} from '#lib/testing/page-harness.ts';
import ArticlePage from '../../../routes/articles/[[language=content_language]]/[slug]/+page.svelte';
import AddressHistory from './AddressHistory.svelte';
import type { AddressChange, ArticleListEntry, RevisionInfo, RevisionPage } from './api.ts';
import ArticleList from './ArticleList.svelte';
import RevisionHistory from './RevisionHistory.svelte';
import RevisionNotice from './RevisionNotice.svelte';

const WIDTH = 1000;
const ROOT = '0198f2d0-0000-7000-8000-000000000001';
const HEAD_REVISION_ID = '01a28e00-0000-7000-8000-000000000003';
const OLD_REVISION_ID = '01a28e00-0000-7000-8000-000000000002';
const ADDRESS = { language: 'en', slug: 'granite' };

vi.mock('$app/env/public', () => ({
	RHEMON_TERMS_URL: undefined,
	RHEMON_PRIVACY_URL: undefined,
	RHEMON_LEGAL_NOTICE_URL: undefined,
	RHEMON_SOURCE_CODE_URL: undefined,
	RHEMON_STUDIO_ENABLED: true
}));
vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));
vi.mock('$app/navigation', () => ({
	goto: vi.fn(() => Promise.resolve()),
	invalidateAll: vi.fn(() => Promise.resolve()),
	afterNavigate: () => {},
	beforeNavigate: () => {},
	onNavigate: () => {}
}));

const document1: ArticleDocument = {
	schema: 1,
	root: ROOT,
	nodes: { [ROOT]: { type: 'article', children: [] } },
	sources: {}
};

const revision: RevisionInfo = {
	id: OLD_REVISION_ID,
	parentId: null,
	author: { id: '01a28e00-0000-7000-8000-000000000009', username: 'editor', kind: 'user' },
	summary: '',
	createdAt: '2026-11-05T09:15:00Z'
};

const entry: ArticleListEntry = {
	id: '01a28e00-0000-7000-8000-000000000001',
	slug: 'granite',
	language: 'en',
	title: '',
	createdAt: '2026-12-18T10:00:00Z',
	updatedAt: '2026-12-18T10:00:00Z',
	revision: { ...revision, summaryRedacted: true }
};

const hit: ArticleSearchResult = {
	id: '01a28e00-0000-7000-8000-000000000004',
	slug: 'basalt',
	language: 'en',
	title: '',
	updatedAt: '2026-12-18T10:00:00Z',
	excerpt: []
};

const revisionPage: RevisionPage = {
	headRevisionId: HEAD_REVISION_ID,
	slug: 'granite',
	language: 'en',
	title: '',
	revisions: [
		{ ...revision, id: HEAD_REVISION_ID, summary: '', summaryRedacted: true },
		{ ...revision, summary: '' }
	],
	nextCursor: null
};

const change: AddressChange = {
	id: '01a28e00-0000-7000-8000-000000000005',
	kind: 'address',
	previousLanguage: 'en',
	language: 'en',
	previousSlug: null,
	previousAddressRemoved: true,
	slug: 'granite',
	reason: null,
	reasonRedacted: true,
	changedBy: null,
	createdAt: '2026-12-17T14:08:00Z'
};

function readText(element: Element): string {
	return element.textContent.replaceAll(/\s+/g, ' ').trim();
}

beforeEach(signOutTestAccount);

afterEach(async () => {
	await closePage();
	await setLocale('en', { reload: false });
	document.head.querySelectorAll('meta[name="robots"]').forEach((meta) => meta.remove());
});

describe('articles without a title', () => {
	it('names the link in the article list', async () => {
		await openPage(WIDTH, ArticleList, { articles: [entry] });

		const link = query('li a.title');
		expect(link.textContent.trim()).toBe('Untitled article');
		expect(link.hasAttribute('lang')).toBe(false);
		expect(link.getAttribute('href')).toBe('/articles/en/granite');
	});

	it('names the link of a search hit', async () => {
		await openPage(WIDTH, SearchResultList, { results: [hit] });

		expect(query('li h3 a').textContent.trim()).toBe('Untitled article');
	});

	it('uses the German fallback', async () => {
		await setLocale('de', { reload: false });
		await openPage(WIDTH, SearchResultList, { results: [hit] });

		expect(query('li h3 a').textContent.trim()).toBe('Artikel ohne Titel');
	});
});

describe('removed summaries', () => {
	it('says so in the article list', async () => {
		await openPage(WIDTH, ArticleList, { articles: [entry] });

		expect(readText(query('li .summary'))).toBe('Summary removed');
	});

	it('distinguishes them from missing summaries in the history', async () => {
		await openPage(WIDTH, RevisionHistory, { page: revisionPage, isFirstPage: true });

		const summaries = Array.from(document.querySelectorAll('li .summary')).map(readText);
		expect(summaries).toEqual(['Summary removed', 'No edit summary']);
	});

	it('says so on the revision notice together with the removal notice', async () => {
		await openPage(WIDTH, RevisionNotice, {
			address: ADDRESS,
			revision: {
				...revision,
				summaryRedacted: true,
				redactedAt: '2026-12-19T08:00:00Z'
			},
			headRevisionId: HEAD_REVISION_ID
		});

		const text = readText(query('.revision-notice'));
		expect(text).toContain('Summary removed');
		expect(text).toContain('Parts of this version were removed.');
	});

	it('shows the removal in the restore dialog', async () => {
		signInTestAccount();
		vi.stubGlobal(
			'fetch',
			vi.fn((path: string) =>
				Promise.resolve(
					path === '/api/v1/account'
						? Response.json({
								account: {
									id: '0198f2d0-0000-7000-8000-000000000030',
									username: ACCOUNT_NAME,
									display_name: 'Ada',
									default_avatar_color: TEST_AVATAR_COLOR
								}
							})
						: Response.json({})
				)
			)
		);
		await openPage(WIDTH, RevisionNotice, {
			address: ADDRESS,
			revision: { ...revision, summaryRedacted: true, redactedAt: '2026-12-19T08:00:00Z' },
			headRevisionId: HEAD_REVISION_ID
		});

		const button = Array.from(document.querySelectorAll('button')).find(
			(candidate) => candidate.textContent.trim() === 'Restore this version'
		);
		button?.click();
		await vi.waitFor(() => expect(query('dialog[open]')).toBeInstanceOf(HTMLDialogElement));

		const text = readText(query('dialog[open]'));
		expect(text).toContain('Summary removed');
		expect(text).toContain('Parts of this version were removed and stay removed.');
	});

	it('reads in German', async () => {
		await setLocale('de', { reload: false });
		await openPage(WIDTH, ArticleList, { articles: [entry] });

		expect(readText(query('li .summary'))).toBe('Zusammenfassung entfernt');
	});
});

describe('article page', () => {
	async function openArticle(titleRedacted: boolean, redactedAt?: string): Promise<void> {
		const article = createArticle(document1);
		await openPage(WIDTH, ArticlePage, {
			params: { slug: article.slug },
			data: {
				article: {
					...article,
					title: titleRedacted ? '' : article.title,
					titleRedacted: titleRedacted || undefined,
					revision: { ...article.revision, redactedAt }
				},
				versions: null,
				media: {},
				formulas: new Map()
			}
		});
	}

	it('asks search engines to skip an article whose title was removed', async () => {
		await openArticle(true);

		expect(document.head.querySelector('meta[name="robots"]')?.getAttribute('content')).toBe(
			'noindex'
		);
		expect(document.title).toContain('Untitled article');
	});

	it('stays indexable otherwise and has no removal notice', async () => {
		await openArticle(false);

		expect(document.head.querySelector('meta[name="robots"]')).toBeNull();
		expect(document.body.textContent).not.toContain('Parts of this version were removed.');
	});

	it('shows the removal notice for a redacted head revision', async () => {
		await openArticle(false, '2026-12-19T08:00:00Z');

		expect(document.body.textContent).toContain('Parts of this version were removed.');
	});
});

describe('address history', () => {
	it('shows removed addresses and reasons', async () => {
		await openPage(WIDTH, AddressHistory, {
			address: ADDRESS,
			page: { changes: [change], nextCursor: null },
			isFirstPage: true
		});

		const text = readText(query('ol.history li, main li'));
		expect(text).toContain('Address changed from a removed address to /articles/en/granite');
		expect(text).toContain('Reason removed');
	});

	it('reads in German', async () => {
		await setLocale('de', { reload: false });
		await openPage(WIDTH, AddressHistory, {
			address: ADDRESS,
			page: { changes: [change], nextCursor: null },
			isFirstPage: true
		});

		const text = readText(query('ol.history li, main li'));
		expect(text).toContain('Adresse von einer entfernten Adresse zu');
		expect(text).toContain('Begründung entfernt');
	});
});
