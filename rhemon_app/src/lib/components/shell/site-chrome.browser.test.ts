// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page, userEvent } from 'vitest/browser';
import type { ArticleDocument } from '#lib/features/documents/types.ts';
import {
	closePage,
	createArticle,
	listBlockedControls,
	listVisibleControls,
	openPage,
	query,
	receivesPointerAtCenter,
	signInAs,
	signInTestAccount,
	signOutTestAccount
} from '#lib/testing/page-harness.ts';
import { REPOSITORY_URL } from './footer-links.ts';
import ArticlePage from '../../../routes/articles/[[language=content_language]]/[slug]/+page.svelte';

const ROOT = '0198f2d0-0000-7000-8000-000000000001';
const HEADING = '0198f2d0-0000-7000-8000-000000000002';
const TEXT = '0198f2d0-0000-7000-8000-000000000003';
const BLOCK = '0198f2d0-0000-7000-8000-000000000004';

const WIDTHS = [320, 390, 640, 768, 1024, 1280];
const DESKTOP_WIDTHS = [768, 1024, 1100, 1280];
const NAVIGATION_WIDTHS = [768, 832, 960, 1008, 1024, 1088, 1152, 1280];
const ACCOUNT_STATES = [
	{ state: 'signed out', prepareAccount: signOutTestAccount },
	{ state: 'signed in', prepareAccount: signInTestAccount }
];
const LONG_TRANSLATION_FACTOR = 2;
const WORDMARK_WIDTH = 119;
const LONG_USERNAME = 'a-remarkably-long-username';

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

function createDocument(text: string): ArticleDocument {
	return {
		schema: 1,
		root: ROOT,
		nodes: {
			[ROOT]: { type: 'article', children: [HEADING, TEXT] },
			[HEADING]: { type: 'heading', content: [{ type: 'text', text: 'Obsidian' }] },
			[TEXT]: {
				type: 'text',
				blocks: [{ id: BLOCK, type: 'paragraph', content: [{ type: 'text', text }] }]
			}
		},
		sources: {}
	};
}

async function openArticle(width: number, height: number, text = 'Volcanic glass.'): Promise<void> {
	const article = createArticle(createDocument(text));
	await openPage(width, ArticlePage, {
		params: { slug: article.slug },
		data: { article, versions: null, media: {}, formulas: new Map() }
	});
	await page.viewport(width, height);
}

function lengthenLabels(container: HTMLElement): void {
	const walker = document.createTreeWalker(container, NodeFilter.SHOW_TEXT);
	for (let node = walker.nextNode(); node; node = walker.nextNode()) {
		const text = node.nodeValue?.trim();
		if (text) node.nodeValue = Array<string>(LONG_TRANSLATION_FACTOR).fill(text).join(' ');
	}
}

function listControlsOutside(container: HTMLElement, width: number): string[] {
	return listVisibleControls(container)
		.filter((control) => {
			const { left, right } = control.getBoundingClientRect();
			return left < 0 || right > width || control.scrollWidth > control.clientWidth + 1;
		})
		.map((control) => control.getAttribute('aria-label') ?? control.textContent.trim());
}

async function openDrawer(): Promise<HTMLElement> {
	await page.elementLocator(query('.menu-button')).click();
	const drawer = query('dialog[open]');
	await Promise.all(drawer.getAnimations().map(({ finished }) => finished));
	return drawer;
}

async function measureSearch(width: number, prepareAccount: () => void) {
	prepareAccount();
	await openArticle(width, 600);
	const { left, right } = query('.site-header .search').getBoundingClientRect();
	await closePage();
	return { left, right };
}

afterEach(closePage);

describe('header search', () => {
	it.each(DESKTOP_WIDTHS)('keeps its place at %i px when signing in', async (width) => {
		const signedOut = await measureSearch(width, signOutTestAccount);
		const signedIn = await measureSearch(width, signInTestAccount);

		const longName = await measureSearch(width, () => signInAs(LONG_USERNAME));

		expect(signedIn).toEqual(signedOut);
		expect(longName).toEqual(signedOut);
	});

	it.each([1024, 1280])('is centered at %i px', async (width) => {
		const { left, right } = await measureSearch(width, signOutTestAccount);

		expect((left + right) / 2).toBeCloseTo(width / 2, 0);
	});
});

describe.each([
	...ACCOUNT_STATES,
	{ state: 'signed in with a long name', prepareAccount: () => signInAs(LONG_USERNAME) }
])('header navigation, $state', ({ prepareAccount }) => {
	it.each(NAVIGATION_WIDTHS)('stays clear of search and account at %i px', async (width) => {
		prepareAccount();
		await openArticle(width, 600);

		const links = [...document.querySelectorAll('.primary-navigation a')];
		const navigation = query('.primary-navigation').getBoundingClientRect();
		const search = query('.site-header .search').getBoundingClientRect();
		const account = query('.site-header .account').getBoundingClientRect();
		expect(links.map((link) => link.getAttribute('href'))).toEqual(['/random']);
		expect(navigation.right).toBeLessThanOrEqual(search.left);
		expect(search.right).toBeLessThanOrEqual(account.left);
		expect(account.right).toBeLessThanOrEqual(width);
		expect(query('.primary-navigation').scrollWidth).toBeLessThanOrEqual(navigation.width);
		expect(document.documentElement.scrollWidth).toBe(width);
	});
});

describe.each(ACCOUNT_STATES)('header and footer, $state', ({ prepareAccount }) => {
	it.each(WIDTHS)('fit into %i px with long translations', async (width) => {
		prepareAccount();
		await openArticle(width, 800);
		lengthenLabels(query('.site-header'));
		lengthenLabels(query('.site-footer'));

		expect(document.documentElement.scrollWidth).toBe(width);
		expect(listControlsOutside(query('.site-header'), width)).toEqual([]);
		expect(listControlsOutside(query('.site-footer'), width)).toEqual([]);
		await page.viewport(width, query('.shell').offsetHeight);
		expect(listBlockedControls(query('.site-header'))).toEqual([]);
		expect(listBlockedControls(query('.site-footer'))).toEqual([]);
	});

	it.each([
		[320, 568],
		[640, 360],
		[320, 256]
	])('offer the whole menu in a window of %i by %i px', async (width, height) => {
		prepareAccount();
		await openArticle(width, height);
		const drawer = await openDrawer();
		lengthenLabels(drawer);

		expect(listControlsOutside(drawer, width)).toEqual([]);
		for (const control of listVisibleControls(drawer)) {
			control.scrollIntoView({ block: 'nearest' });
			expect(receivesPointerAtCenter(control), control.outerHTML).toBe(true);
		}
	});

	it.each([390, 1280])('show the keyboard focus on every control at %i px', async (width) => {
		prepareAccount();
		await openArticle(width, 800);
		const controls = [
			...listVisibleControls(query('.site-header')),
			...listVisibleControls(query('.site-footer'))
		];
		query('.skip-link').focus();

		const reached = new Set<Element>();
		for (let presses = 0; presses < controls.length + 5; presses += 1) {
			await userEvent.keyboard('{Tab}');
			const focused = document.activeElement;
			if (!(focused instanceof HTMLElement) || !controls.includes(focused)) continue;
			reached.add(focused);
			const target = focused.matches('[type="radio"]') ? focused.closest('label') : focused;
			expect(getComputedStyle(target ?? focused).outlineStyle).toBe('solid');
		}

		const expected = controls.filter(
			(control) => !control.matches('[type="radio"]:not(:checked), [tabindex="-1"]')
		);
		expect(expected.filter((control) => !reached.has(control))).toEqual([]);
	});
});

describe.each([320, 390])('header at %i px with a doubled font size', (width) => {
	beforeEach(async () => {
		signOutTestAccount();
		document.documentElement.style.fontSize = '200%';
		await openArticle(width, 800);
	});

	afterEach(() => {
		document.documentElement.style.fontSize = '';
	});

	it('keeps the wordmark clear of the controls', () => {
		const brand = query('.site-header .brand').getBoundingClientRect();
		const wordmark = query('.site-header .brand svg').getBoundingClientRect();
		const search = query('.search-link').getBoundingClientRect();
		const menu = query('.menu-button').getBoundingClientRect();

		expect(wordmark.right).toBeLessThanOrEqual(brand.right);
		expect(wordmark.right).toBeLessThanOrEqual(search.left);
		expect(search.right).toBeLessThanOrEqual(menu.left);
		expect(menu.right).toBeLessThanOrEqual(width);
		expect(wordmark.width).toBeGreaterThanOrEqual(WORDMARK_WIDTH);
	});

	it('keeps the wordmark clear of the close button in the menu', async () => {
		const drawer = await openDrawer();
		const wordmark = query('dialog[open] .brand svg').getBoundingClientRect();
		const close = query('dialog[open] .icon-button').getBoundingClientRect();

		expect(wordmark.right).toBeLessThanOrEqual(close.left);
		expect(close.right).toBeLessThanOrEqual(drawer.getBoundingClientRect().right);
		expect(wordmark.width).toBeGreaterThanOrEqual(WORDMARK_WIDTH);
	});
});

describe('mobile menu', () => {
	it('moves the focus into the menu and back', async () => {
		signOutTestAccount();
		await openArticle(390, 800);
		const button = query('.menu-button');

		const drawer = await openDrawer();
		expect(button.getAttribute('aria-expanded')).toBe('true');
		expect(drawer.contains(document.activeElement)).toBe(true);

		await userEvent.keyboard('{Escape}');
		await vi.waitFor(() => expect(document.activeElement).toBe(button));
		expect(button.getAttribute('aria-expanded')).toBe('false');
	});

	it('emphasizes the registration', async () => {
		signOutTestAccount();
		await openArticle(390, 800);
		await openDrawer();

		const drawer = page.getByRole('dialog');
		const register = drawer.getByRole('link', { name: 'Create account' }).element();
		const signIn = drawer.getByRole('link', { name: 'Sign in' }).element();
		expect(getComputedStyle(register).backgroundColor).toBe('rgb(194, 65, 12)');
		expect(getComputedStyle(signIn).backgroundColor).toBe('rgba(0, 0, 0, 0)');
	});
});

describe('hover', () => {
	it.each([
		['.primary-navigation a', 1280],
		['.account .sign-in', 1280],
		['.account .outlined', 1280],
		['.search-link', 390],
		['.menu-button', 390],
		['.language-menu .trigger', 390]
	])('outlines %s', async (selector, width) => {
		signOutTestAccount();
		await openArticle(width, 800);
		const control = query(selector);
		const idle = getComputedStyle(control).borderColor;

		await userEvent.hover(control);

		await vi.waitFor(() => expect(getComputedStyle(control).borderColor).not.toBe(idle));
	});
});

describe('footer', () => {
	it('fits into 390 px with a doubled font size', async () => {
		signOutTestAccount();
		await openArticle(390, 800);
		document.documentElement.style.fontSize = '200%';

		const footer = query('.site-footer');
		const overflow = footer.scrollWidth - footer.clientWidth;
		const outside = listControlsOutside(footer, 390);
		document.documentElement.style.fontSize = '';

		expect(overflow).toBe(0);
		expect(outside).toEqual([]);
	});

	it.each([390, 1280])('ends a short page at the window edge at %i px', async (width) => {
		signOutTestAccount();
		await openArticle(width, 1400);

		expect(query('.site-footer').getBoundingClientRect().bottom).toBeCloseTo(1400, 0);
	});

	it.each([390, 1280])('follows a long page without covering it at %i px', async (width) => {
		signOutTestAccount();
		await openArticle(width, 600, 'Lava cools quickly. '.repeat(600));

		const footer = query('.site-footer').getBoundingClientRect();
		expect(footer.top).toBeGreaterThan(600);
		expect(footer.top).toBeGreaterThanOrEqual(query('main').getBoundingClientRect().bottom);
		expect(getComputedStyle(query('.site-footer')).position).toBe('static');
	});

	it('links only to available pages', async () => {
		signOutTestAccount();
		await openArticle(1280, 800);

		const navigation = page.getByRole('navigation', { name: 'Footer' });
		const listLinks = (group: string) =>
			navigation
				.getByRole('list', { name: group })
				.getByRole('link')
				.elements()
				.map((link) => link.getAttribute('href'));
		expect(listLinks('Rhemon')).toEqual([
			'/help/article/what-is-rhemon',
			'/help/article/our-mission',
			'/changes'
		]);
		expect(listLinks('Resources')).toEqual([
			'/help',
			'/help/article/run-your-own-instance',
			REPOSITORY_URL
		]);
		expect(listLinks('Policies')).toEqual([
			'/help/policies/community-guidelines',
			'/help/policies/editorial-philosophy',
			'/help/policies/what-belongs-on-rhemon',
			'/help/policies/content-licensing',
			'/help/policies/moderation',
			'/report'
		]);
		expect(navigation.getByRole('list').elements()).toHaveLength(3);
		const repository = page.getByRole('link', { name: 'Rhemon on GitHub' });
		await expect.element(repository).toHaveAttribute('href', REPOSITORY_URL);
	});

	it('shows no legal links without a configuration', async () => {
		signOutTestAccount();
		await openArticle(1280, 800);

		expect(document.querySelector('.site-footer .legal')).toBeNull();
	});
});
