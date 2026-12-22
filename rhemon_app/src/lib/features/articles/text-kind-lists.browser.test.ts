// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { ArticleSearchResult } from '#lib/features/search/api.ts';
import SearchResultList from '#lib/features/search/SearchResultList.svelte';
import { setLocale } from '#lib/paraglide/runtime.js';
import { closePage, openPage, query, signOutTestAccount } from '#lib/testing/page-harness.ts';
import type { ArticleListEntry } from './api.ts';
import ArticleList from './ArticleList.svelte';
import type { TextKind } from './text-kind.ts';

const WIDTH = 800;

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));
vi.mock('$app/navigation', () => ({
	goto: vi.fn(() => Promise.resolve()),
	invalidateAll: vi.fn(() => Promise.resolve()),
	afterNavigate: vi.fn(),
	beforeNavigate: vi.fn(),
	onNavigate: vi.fn()
}));

const ENTRY: ArticleListEntry = {
	id: '01a28e00-0000-7000-8000-000000000001',
	slug: 'granite',
	language: 'en',
	title: 'Granite',
	createdAt: '2026-12-18T10:00:00Z',
	updatedAt: '2026-12-18T10:00:00Z',
	revision: {
		id: '01a28e00-0000-7000-8000-000000000002',
		parentId: null,
		author: { id: '01a28e00-0000-7000-8000-000000000003', username: 'ada', kind: 'user' },
		summary: '',
		createdAt: '2026-12-18T10:00:00Z'
	}
};

const RESULT: ArticleSearchResult = {
	id: '01a28e00-0000-7000-8000-000000000004',
	slug: 'basalt',
	language: 'en',
	title: 'Basalt',
	updatedAt: '2026-12-18T10:00:00Z',
	excerpt: []
};

const LISTS = [
	{
		name: 'ArticleList',
		title: 'Granite',
		open: (textKind: TextKind | undefined) =>
			openPage(WIDTH, ArticleList, { articles: [{ ...ENTRY, textKind }] }),
		findLink: () => query('li a.title')
	},
	{
		name: 'SearchResultList',
		title: 'Basalt',
		open: (textKind: TextKind | undefined) =>
			openPage(WIDTH, SearchResultList, { results: [{ ...RESULT, textKind }] }),
		findLink: () => query('li h3 a')
	}
];

function readText(element: Element): string {
	return element.textContent.replaceAll(/\s+/g, ' ').trim();
}

function findLabel(): HTMLElement | null {
	return document.querySelector<HTMLElement>('.text-kind-label');
}

beforeEach(signOutTestAccount);

afterEach(async () => {
	await closePage();
	await setLocale('en', { reload: false });
	delete document.documentElement.dataset.theme;
});

describe.each(LISTS)('text kind label in $name', ({ title, open, findLink }) => {
	it('follows the title and stays out of the link name', async () => {
		await open('essay');

		const link = findLink();
		const label = query('.text-kind-label');
		expect(link.textContent.trim()).toBe(title);
		expect(link.contains(label)).toBe(false);
		expect(label.closest('li')).toBe(link.closest('li'));
		expect(link.compareDocumentPosition(label) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
		expect(label.checkVisibility()).toBe(true);
		expect(readText(label)).toBe('Text type: Essay');
		expect(label.querySelector('.visually-hidden')?.textContent.trim()).toBe('Text type:');
	});

	it.each([['article' as const], [undefined]])('shows nothing for %j', async (kind) => {
		await open(kind);

		expect(findLabel()).toBeNull();
		expect(findLink().textContent.trim()).toBe(title);
	});

	it('reads in German', async () => {
		await setLocale('de', { reload: false });
		await open('fiction');

		expect(readText(query('.text-kind-label'))).toBe('Textart: Fiktion');
		expect(findLink().textContent.trim()).toBe(title);
	});

	it.each(['light', 'dark'])(
		'has a text color that differs from its background in %s',
		async (theme) => {
			document.documentElement.dataset.theme = theme;
			await open('curatorial');

			const style = getComputedStyle(query('.text-kind-label'));
			expect(style.color).not.toBe('');
			expect(style.backgroundColor).not.toBe('');
			expect(style.color).not.toBe(style.backgroundColor);
		}
	);
});
