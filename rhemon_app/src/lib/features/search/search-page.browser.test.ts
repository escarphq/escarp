// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page as browserPage } from 'vitest/browser';
import { page as pageState } from '#lib/testing/page-state.ts';
import { closePage, openPage, query, signOutTestAccount } from '#lib/testing/page-harness.ts';
import SearchPage from '../../../routes/search/+page.svelte';
import type { ArticleSearchLoad } from './api.ts';

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

const ARTICLE_ROUTE = pageState.route.id;
const SEARCH_ROUTE = '/search';
const LONG_TITLE = 'Hochgradig zusammengesetzte Wortbildungen im Alltagsdeutschen';
const WIDTHS = [320, 390, 768, 1280];

const SEARCH: ArticleSearchLoad = {
	ok: true,
	page: {
		nextCursor: 'next',
		articles: [
			{
				id: '01a28e00-0000-7000-8000-000000000001',
				slug: 'columnar-jointing',
				language: 'en',
				title: 'Columnar jointing',
				updatedAt: '2026-12-18T10:00:00Z',
				textKind: 'essay',
				excerpt: [
					{ text: 'Columns of ', match: false },
					{ text: 'basalt', match: true },
					{ text: ' form when a thick lava flow cools and contracts.', match: false }
				]
			},
			{
				id: '01a28e00-0000-7000-8000-000000000002',
				slug: 'saeulenbasalt',
				language: 'de',
				title: LONG_TITLE,
				updatedAt: '2026-12-17T10:00:00Z',
				textKind: 'article',
				excerpt: []
			}
		]
	}
};

function openResults(width: number): Promise<void> {
	return openPage(width, SearchPage, {
		params: {},
		data: { query: 'basalt', isFirstPage: true, search: SEARCH }
	});
}

beforeEach(() => {
	signOutTestAccount();
	pageState.route.id = SEARCH_ROUTE;
});

afterEach(async () => {
	pageState.route.id = ARTICLE_ROUTE;
	await closePage();
});

describe('search page', () => {
	it.each(WIDTHS)('fits into %i px', async (width) => {
		await openResults(width);

		expect(document.documentElement.scrollWidth).toBe(width);
	});

	it('shows language, text type and date as plain text of each result', async () => {
		await openResults(1280);

		const [first, second] = [...document.querySelectorAll('section li')];
		const meta = (entry: Element) =>
			entry.querySelector('.meta')?.textContent.replaceAll(/\s+/g, ' ');
		expect(meta(first)).toContain('English');
		expect(meta(first)).toContain('Essay');
		expect(meta(first)).toContain('Updated December 18, 2026');
		expect(meta(second)).toContain('German');
		expect(meta(second)).not.toContain('Text type');
		const label = query('.text-kind-label');
		expect(getComputedStyle(label).borderTopWidth).toBe('0px');
	});

	it('keeps the form in the content column beside the navigation', async () => {
		await openResults(1280);

		const form = query('form[role="search"].prominent').getBoundingClientRect();
		expect(form.left).toBeCloseTo(query('main').getBoundingClientRect().left, 0);
		const button = query('form.prominent button');
		expect(getComputedStyle(button).backgroundColor).not.toBe('rgb(194, 65, 12)');
	});

	it('names the search and the results for assistive technology', async () => {
		await openResults(1280);

		await expect
			.element(browserPage.getByRole('heading', { level: 1, name: 'Search' }))
			.toBeVisible();
		await expect
			.element(browserPage.getByRole('main').getByRole('heading', { level: 2 }))
			.toHaveTextContent('Results for “basalt”');
		expect(browserPage.getByRole('link', { name: 'Columnar jointing' }).elements()).toHaveLength(1);
	});
});
