// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page } from 'vitest/browser';
import {
	closePage,
	listBlockedControls,
	listVisibleControls,
	openPage,
	query,
	signOutTestAccount
} from '#lib/testing/page-harness.ts';
import { REPOSITORY_URL } from './footer-links.ts';
import SearchPage from '../../../routes/search/+page.svelte';

const { PAGES, SOURCE_CODE } = vi.hoisted(() => ({
	PAGES: {
		RHEMON_TERMS_URL: 'https://wiki.example/terms',
		RHEMON_PRIVACY_URL: 'https://wiki.example/privacy',
		RHEMON_LEGAL_NOTICE_URL: 'https://wiki.example/legal-notice'
	},
	SOURCE_CODE: 'https://code.example/rhemon/tree/v1'
}));

const LONG_WORD = 'Nutzungsbedingungen';
const ICON_INSET = 20;
const SUBPIXEL = 0.5;
const PAGE_PROPS = { params: {}, data: { query: '', isFirstPage: true, search: null } };

vi.mock('$app/env/public', () => ({ ...PAGES, RHEMON_SOURCE_CODE_URL: SOURCE_CODE }));
vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

function measureContentArea(element: HTMLElement) {
	const { left, right } = element.getBoundingClientRect();
	const { paddingLeft, paddingRight } = getComputedStyle(element);
	return { start: left + parseFloat(paddingLeft), end: right - parseFloat(paddingRight) };
}

beforeEach(signOutTestAccount);

afterEach(async () => {
	document.documentElement.style.fontSize = '';
	await closePage();
});

describe('configured legal links', () => {
	it('lead to the pages of the instance', async () => {
		await openPage(1280, SearchPage, PAGE_PROPS);

		const links = [...query('.site-footer .legal').querySelectorAll('a')];
		expect(links.map(({ href, rel }) => [href, rel])).toEqual(
			Object.values(PAGES).map((url) => [url, 'external'])
		);
	});

	it('lead to the configured source code and keep GitHub on the official repository', async () => {
		await openPage(1280, SearchPage, PAGE_PROPS);

		const footer = page.getByRole('contentinfo');
		await expect
			.element(footer.getByRole('link', { name: 'Source code' }))
			.toHaveAttribute('href', SOURCE_CODE);
		await expect
			.element(footer.getByRole('link', { name: 'Rhemon on GitHub' }))
			.toHaveAttribute('href', REPOSITORY_URL);
	});

	it.each([
		[320, '100%'],
		[390, '100%'],
		[768, '100%'],
		[1024, '100%'],
		[320, '200%'],
		[390, '200%']
	])('fit into %i px at a font size of %s', async (width, fontSize) => {
		document.documentElement.style.fontSize = fontSize;
		await openPage(width, SearchPage, PAGE_PROPS);

		const footer = query('.site-footer');
		query('.legal a').textContent = LONG_WORD;
		const { start, end } = measureContentArea(query('.site-footer .inner'));
		await page.viewport(width, query('.shell').offsetHeight);
		expect(footer.scrollWidth).toBe(width);
		for (const control of listVisibleControls(footer)) {
			const { left, right } = control.getBoundingClientRect();
			expect(left, control.outerHTML).toBeGreaterThanOrEqual(start - ICON_INSET);
			expect(right, control.outerHTML).toBeLessThanOrEqual(end + SUBPIXEL);
		}
		expect(listBlockedControls(footer)).toEqual([]);
	});
});
