// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page, userEvent } from 'vitest/browser';
import { page as pageState } from '#lib/testing/page-state.ts';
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
import PreferenceSettings from '#lib/features/account-settings/PreferenceSettings.svelte';
import { THEME_STORAGE_KEY } from '#lib/styles/theme.ts';
import { REPOSITORY_URL } from './footer-links.ts';
import { NAVIGATION_RAIL_STORAGE_KEY } from './navigation-rail.ts';
import ArticlePage from '../../../routes/articles/[[language=content_language]]/[slug]/+page.svelte';

const ROOT = '0198f2d0-0000-7000-8000-000000000001';
const HEADING = '0198f2d0-0000-7000-8000-000000000002';
const TEXT = '0198f2d0-0000-7000-8000-000000000003';
const BLOCK = '0198f2d0-0000-7000-8000-000000000004';

const WIDTHS = [320, 390, 640, 768, 1024, 1280];
const RAIL_WIDTHS = [1072, 1100, 1280, 1440];
const MIDDLE_WIDTHS = [768, 900, 1024, 1071];
const ARTICLE_ROUTE = pageState.route.id;
const ARTICLE_URL = pageState.url;
const HEADER_HEIGHT = 56;
const SUBPIXEL = 0.5;
const ACCOUNT_STATES = [
	{ state: 'signed out', prepareAccount: signOutTestAccount },
	{ state: 'signed in', prepareAccount: signInTestAccount }
];
const LONG_TRANSLATION_FACTOR = 2;
const WORDMARK_WIDTH = 106;
const LONG_USERNAME = 'a-remarkably-long-username';
const HELP_ARTICLE_ROUTE = '/help/[[lang=help_language]]/article/[slug]';
const LOGIN_ROUTE = '/login';
const SHARED_HEADER_ROUTES = [
	[ARTICLE_ROUTE, ARTICLE_URL.pathname],
	['/', '/'],
	['/@[username]', '/@ada'],
	[HELP_ARTICLE_ROUTE, '/help/article/what-is-rhemon'],
	['/settings/preferences', '/settings/preferences'],
	[LOGIN_ROUTE, LOGIN_ROUTE]
] as const;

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

async function openIndexPage(width: number, route = '/changes'): Promise<void> {
	pageState.route.id = route;
	pageState.url = new URL(route, ARTICLE_URL);
	await openArticle(width, 600);
}

async function openRoute(width: number, route: string, path = route): Promise<void> {
	pageState.route.id = route;
	pageState.url = new URL(path, ARTICLE_URL);
	await openArticle(width, 600);
}

function measureHeader() {
	const brand = query('.site-header .brand svg').getBoundingClientRect();
	const search = query('.site-header .search').getBoundingClientRect();
	return { brandLeft: brand.left, searchLeft: search.left, searchRight: search.right };
}

function findHeaderMenu(name: 'language' | 'theme'): HTMLElement {
	return query(`.site-header .${name}-menu .trigger`);
}

afterEach(async () => {
	localStorage.removeItem(NAVIGATION_RAIL_STORAGE_KEY);
	localStorage.removeItem(THEME_STORAGE_KEY);
	delete document.documentElement.dataset.navigationRail;
	delete document.documentElement.dataset.theme;
	pageState.route.id = ARTICLE_ROUTE;
	pageState.url = ARTICLE_URL;
	await closePage();
});

describe.each(RAIL_WIDTHS)('header and margin column at %i px', (width) => {
	it('align the menu and the search with the two lines of the page', async () => {
		signInTestAccount();
		await openIndexPage(width);

		const menu = query('.rail-button svg').getBoundingClientRect();
		const { brandLeft, searchLeft } = measureHeader();
		expect(menu.left).toBeCloseTo(query('.rail').getBoundingClientRect().left, 0);
		expect(brandLeft).toBeGreaterThan(menu.right);
		expect(searchLeft).toBeCloseTo(query('main').getBoundingClientRect().left, 0);
	});

	it.each([
		['signed out', signOutTestAccount],
		['signed in', signInTestAccount],
		['signed in with a long name', () => signInAs(LONG_USERNAME)]
	])('keep the search in its place when %s', async (_, prepareAccount) => {
		signOutTestAccount();
		await openIndexPage(width);
		const reference = measureHeader();
		await closePage();

		prepareAccount();
		await openIndexPage(width);

		expect(measureHeader()).toEqual(reference);
	});

	it('show the margin column of the article pages without a rail', async () => {
		signInTestAccount();
		await openArticle(width, 600);

		const brand = query('.site-header .brand svg').getBoundingClientRect();
		const menu = query('.menu-button').getBoundingClientRect();
		expect(document.querySelector('.rail')).toBeNull();
		expect(menu.right).toBeLessThanOrEqual(brand.left);
		expect(document.querySelector('.rail-button')).toBeNull();
	});
});

describe.each(MIDDLE_WIDTHS)('header at %i px', (width) => {
	it.each(ACCOUNT_STATES)(
		'keeps search, account and menu apart, $state',
		async ({ prepareAccount }) => {
			prepareAccount();
			await openIndexPage(width, ARTICLE_ROUTE);

			const brand = query('.site-header .brand').getBoundingClientRect();
			const search = query('.site-header .search').getBoundingClientRect();
			const account = query('.site-header .account').getBoundingClientRect();
			const menu = query('.menu-button').getBoundingClientRect();
			expect(menu.left).toBeGreaterThanOrEqual(0);
			expect(menu.right).toBeLessThanOrEqual(brand.left);
			expect(brand.right).toBeLessThanOrEqual(search.left);
			expect(search.right).toBeLessThanOrEqual(account.left);
			expect(account.right).toBeLessThanOrEqual(width);
			expect(document.documentElement.scrollWidth).toBe(width);
		}
	);
});

describe.each([390, 1024, 1440])('header at %i px on every page', (width) => {
	function measureChrome() {
		const brand = query('.site-header .brand').getBoundingClientRect();
		const menu = [...document.querySelectorAll('.site-header .start .icon-button')].find((button) =>
			button.checkVisibility()
		);
		const search = query('.site-header .search').getBoundingClientRect();
		return {
			menu: menu?.getBoundingClientRect().left,
			brand: brand.left,
			search: [search.left, search.width]
		};
	}

	it('keeps the menu, the wordmark and the search in place', async () => {
		signOutTestAccount();
		await openIndexPage(width);
		const reference = measureChrome();
		const account = query('.site-header .account').getBoundingClientRect().right;
		await closePage();

		for (const [route, path] of [
			[ARTICLE_ROUTE, ARTICLE_URL.pathname],
			['/', '/'],
			[HELP_ARTICLE_ROUTE, '/help/article/what-is-rhemon'],
			['/settings/profile', '/settings/profile']
		]) {
			signOutTestAccount();
			await openRoute(width, route, path);
			expect(measureChrome(), route).toEqual(reference);
			expect(query('.site-header .account').getBoundingClientRect().right, route).toBe(account);
			await closePage();
		}

		signOutTestAccount();
		await openRoute(width, LOGIN_ROUTE);
		expect(measureChrome()).toEqual(reference);
	});
});

describe('header search', () => {
	it.each([390, 1280])('searches the Help Center on help pages at %i px', async (width) => {
		signOutTestAccount();
		await openRoute(width, HELP_ARTICLE_ROUTE, '/help/article/what-is-rhemon');

		const form = page.getByRole('search', { name: 'Search the Help Center' });
		if (width >= 768) {
			await expect.element(form).toHaveAttribute('action', '/help/search');
		} else {
			const link = page.getByRole('link', { name: 'Search the Help Center' });
			await expect.element(link).toHaveAttribute('href', '/help/search');
		}
	});

	it('keeps its place empty beside the search of the Help Center', async () => {
		signOutTestAccount();
		await openRoute(1280, '/help/[[lang=help_language]]', '/help');

		expect(query('.site-header .search').childElementCount).toBe(0);
		expect(query('.site-header .search').getBoundingClientRect().width).toBeGreaterThan(0);
	});

	it.each([390, 1280])(
		'and the account actions leave the sign-in pages at %i px',
		async (width) => {
			signOutTestAccount();
			await openRoute(width, LOGIN_ROUTE);

			const header = query('.site-header');
			expect(header.querySelector('form[role="search"], .search-link, .account')).toBeNull();
			expect(header.querySelector('.menu-button')?.checkVisibility()).toBe(true);
		}
	);
});

describe.each([320, 390, 768, 1280])('header height at %i px', (width) => {
	it('stays one line of 3.5rem', async () => {
		signInAs(LONG_USERNAME);
		await openArticle(width, 600);

		expect(query('.site-header .inner').getBoundingClientRect().height).toBe(HEADER_HEIGHT);
	});
});

describe('navigation rail', () => {
	it('collapses and opens through the header button', async () => {
		signInTestAccount();
		await openIndexPage(1280);
		const button = query('.rail-button');
		const rail = query('.rail');
		const frameLeft = query('.frame').getBoundingClientRect().left;

		expect(button.getAttribute('aria-expanded')).toBe('true');
		expect(button.getAttribute('aria-controls')).toBe(rail.id);
		expect(rail.hidden).toBe(false);

		await page.elementLocator(button).click();

		expect(button.getAttribute('aria-expanded')).toBe('false');
		expect(rail.hidden).toBe(true);
		expect(query('main').getBoundingClientRect().left).toBeCloseTo(frameLeft + 24, 0);

		await page.elementLocator(button).click();

		expect(rail.hidden).toBe(false);
		expect(button.getAttribute('aria-expanded')).toBe('true');
	});

	it('stays hidden on the next page once hidden', async () => {
		signInTestAccount();
		await openIndexPage(1280);
		await page.elementLocator(query('.rail-button')).click();
		await closePage();

		signInTestAccount();
		await openIndexPage(1280, '/articles');

		await vi.waitFor(() => expect(query('.rail').hidden).toBe(true));
		expect(query('.rail-button').getAttribute('aria-expanded')).toBe('false');
	});

	it('starts collapsed when the document says so before the page runs', async () => {
		document.documentElement.dataset.navigationRail = 'hidden';
		signInTestAccount();
		await openIndexPage(1280);

		const button = query('.rail-button');
		expect(query('.rail').hidden).toBe(true);
		expect(button.getAttribute('aria-expanded')).toBe('false');
		expect(button.getAttribute('aria-label')).toBe('Show navigation');
		expect(button.dataset.hiddenRailLabel).toBe('Show navigation');
	});

	it('marks the current page and offers every group', async () => {
		signInTestAccount();
		await openIndexPage(1280);

		const navigation = page.getByRole('navigation', { name: 'Main' }).first();
		const current = navigation.getByRole('link', { name: 'Recent changes' });
		await expect.element(current).toHaveAttribute('aria-current', 'page');
		const groups = [...query('.rail').querySelectorAll('h2')].map((heading) =>
			heading.textContent.trim()
		);
		expect(groups).toEqual(['Explore', 'Contribute', 'About and help']);
		const explore = navigation.getByRole('list', { name: 'Explore' }).getByRole('link');
		expect(explore.elements().map((link) => link.textContent.trim())).toEqual([
			'Home',
			'Random article',
			'Recent changes'
		]);
	});

	it.each([390, 768, 1071])('is replaced by the menu at %i px', async (width) => {
		signInTestAccount();
		await openIndexPage(width);

		expect(query('.rail').checkVisibility()).toBe(false);
		expect(query('.rail-button').checkVisibility()).toBe(false);
		expect(query('.menu-button').checkVisibility()).toBe(true);
	});
});

describe('header preferences', () => {
	it.each([768, 1280])(
		'are offered on every page with the shared header at %i px',
		async (width) => {
			for (const [route, path] of SHARED_HEADER_ROUTES) {
				signOutTestAccount();
				await openRoute(width, route, path);
				await expect.element(page.getByRole('button', { name: 'Language: English' })).toBeVisible();
				await expect
					.element(page.getByRole('button', { name: 'Appearance: System' }))
					.toBeVisible();
				await closePage();
			}
		}
	);

	it('are left to the menu on a narrow screen', async () => {
		signOutTestAccount();
		await openArticle(390, 800);

		expect(findHeaderMenu('language').checkVisibility()).toBe(false);
		expect(findHeaderMenu('theme').checkVisibility()).toBe(false);
	});

	it.each([
		[900, ''],
		[1280, 'English']
	])('name the interface language at %i px', async (width, text) => {
		signOutTestAccount();
		await openArticle(width, 800);

		const trigger = findHeaderMenu('language');
		expect(trigger.getAttribute('aria-label')).toBe('Language: English');
		expect(trigger.innerText.trim()).toBe(text);
	});

	it.each([
		['language', 768],
		['language', 1280],
		['theme', 768],
		['theme', 1280]
	] as const)('open the %s menu below its button at %i px', async (name, width) => {
		signInAs(LONG_USERNAME);
		await openArticle(width, 800);
		const trigger = findHeaderMenu(name);

		await page.elementLocator(trigger).click();

		const menu = query(`.site-header .${name}-menu [role="menu"]`).getBoundingClientRect();
		expect(menu.top).toBeGreaterThanOrEqual(trigger.getBoundingClientRect().bottom);
		expect(menu.left).toBeGreaterThanOrEqual(0);
		expect(menu.right).toBeLessThanOrEqual(width);
		expect(document.documentElement.scrollWidth).toBe(width);
	});

	it('mark the current theme and apply a new one', async () => {
		signOutTestAccount();
		await openArticle(1280, 800);
		findHeaderMenu('theme').focus();

		await userEvent.keyboard('{ArrowDown}');
		await expect
			.element(page.getByRole('menuitemradio', { name: 'System' }))
			.toHaveAttribute('aria-checked', 'true');
		await userEvent.keyboard('{End}{Enter}');

		expect(document.documentElement.dataset.theme).toBe('dark');
		expect(localStorage.getItem(THEME_STORAGE_KEY)).toBe('dark');
		expect(document.activeElement).toBe(findHeaderMenu('theme'));
		expect(findHeaderMenu('theme').getAttribute('aria-label')).toBe('Appearance: Dark');
	});

	it('stay in step with the theme in the settings', async () => {
		signInTestAccount();
		pageState.route.id = '/settings/preferences';
		pageState.url = new URL('/settings/preferences', ARTICLE_URL);
		await openPage(1280, PreferenceSettings, {});
		const settings = page.getByRole('main').getByRole('group', { name: 'Appearance' });

		await page.elementLocator(findHeaderMenu('theme')).click();
		await page.getByRole('menuitemradio', { name: 'Light' }).click();

		await expect.element(settings.getByRole('radio', { name: 'Light' })).toBeChecked();

		await settings.getByRole('radio', { name: 'Dark' }).click();

		await expect
			.element(page.getByRole('button', { name: 'Appearance: Dark' }))
			.toHaveAttribute('aria-haspopup', 'menu');
		expect(document.documentElement.dataset.theme).toBe('dark');
	});
});

describe('active tab marker', () => {
	it('is an orange line of 3 px directly below the header', async () => {
		signInTestAccount();
		await openArticle(1280, 600);
		const tab = query('.tab-bar [aria-current="page"]');
		const header = query('.site-header').getBoundingClientRect();
		const marker = tab.getBoundingClientRect();

		expect(getComputedStyle(tab).borderTopWidth).toBe('3px');
		expect(marker.top).toBeCloseTo(header.bottom, 0);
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

	it.each([320, 640, 1280])(
		'fit into %i px with long translations on an index page',
		async (width) => {
			prepareAccount();
			await openIndexPage(width);
			const sections = [query('.site-header'), query('.rail'), query('.site-footer')];
			sections.forEach(lengthenLabels);

			expect(document.documentElement.scrollWidth).toBe(width);
			for (const section of sections) {
				expect(listControlsOutside(section, width)).toEqual([]);
			}
		}
	);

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
		const pressLimit = listVisibleControls(document.body).length + 5;
		for (let presses = 0; presses < pressLimit; presses += 1) {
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

		expect(menu.left).toBeGreaterThanOrEqual(0);
		expect(menu.right).toBeLessThanOrEqual(wordmark.left);
		expect(wordmark.right).toBeLessThanOrEqual(brand.right + SUBPIXEL);
		expect(wordmark.right).toBeLessThanOrEqual(search.left);
		expect(search.right).toBeLessThanOrEqual(width);
		expect(wordmark.width).toBeGreaterThanOrEqual(WORDMARK_WIDTH);
	});

	it('keeps the close button inside the menu', async () => {
		const drawer = await openDrawer();
		const close = query('dialog[open] .icon-button').getBoundingClientRect();

		expect(close.right).toBeLessThanOrEqual(drawer.getBoundingClientRect().right);
		expect(close.left).toBeGreaterThanOrEqual(0);
	});
});

describe('menu', () => {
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

	it('closes when a link is activated', async () => {
		signOutTestAccount();
		await openArticle(390, 800);
		const keepPage = (event: Event) => event.preventDefault();
		window.addEventListener('click', keepPage, { capture: true });
		try {
			await openDrawer();

			await page.getByRole('dialog').getByRole('link', { name: 'Recent changes' }).click();

			await vi.waitFor(() => expect(document.querySelector('dialog[open]')).toBeNull());
			expect(query('.menu-button').getAttribute('aria-expanded')).toBe('false');
		} finally {
			window.removeEventListener('click', keepPage, { capture: true });
		}
	});

	it('offers the site navigation next to an article on a wide screen', async () => {
		signOutTestAccount();
		await openArticle(1280, 800);

		const drawer = await openDrawer();

		const links = [...drawer.querySelectorAll('.site-navigation a')];
		expect(links.map((link) => link.getAttribute('href'))).toContain('/changes');
	});

	it('opens below the button on a wide screen without covering the page', async () => {
		signOutTestAccount();
		await openArticle(1280, 800);
		const main = query('main').getBoundingClientRect();
		const button = query('.menu-button');

		const panel = await openDrawer();

		expect(panel.matches(':modal')).toBe(false);
		expect(panel.getBoundingClientRect().top).toBeGreaterThanOrEqual(
			query('.site-header').getBoundingClientRect().bottom
		);
		expect(query('main').getBoundingClientRect()).toEqual(main);
		expect(receivesPointerAtCenter(query('.site-header .account .sign-in'))).toBe(true);
		expect(panel.contains(document.activeElement)).toBe(true);

		await userEvent.keyboard('{Escape}');

		expect(document.querySelector('dialog[open]')).toBeNull();
		expect(document.activeElement).toBe(button);
		expect(button.getAttribute('aria-expanded')).toBe('false');
	});

	it('lists the groups in one column as wide as the rail', async () => {
		signOutTestAccount();
		await openArticle(1280, 800);

		const panel = await openDrawer();

		const headings = [...panel.querySelectorAll('h2')].map((heading) =>
			heading.getBoundingClientRect()
		);
		expect(headings).toHaveLength(3);
		expect(new Set(headings.map(({ left }) => left)).size).toBe(1);
		expect(headings[0].left).toBeCloseTo(query('main').getBoundingClientRect().left, 0);
		const railWidth = parseFloat(getComputedStyle(panel).getPropertyValue('--size-margin-column'));
		expect(panel.getBoundingClientRect().width).toBeLessThan((railWidth + 3) * 16);
	});

	it('scrolls inside the wide panel on a short window', async () => {
		signInTestAccount();
		await openArticle(1280, 360);

		const panel = await openDrawer();

		expect(panel.getBoundingClientRect().bottom).toBeLessThanOrEqual(360);
		expect(panel.scrollHeight).toBeGreaterThan(panel.clientHeight);
	});

	it('closes the wide panel when the focus leaves it through the button', async () => {
		signOutTestAccount();
		await openArticle(1280, 800);
		await openDrawer();

		await userEvent.keyboard('{Shift>}{Tab}{Tab}{/Shift}');

		await vi.waitFor(() => expect(document.querySelector('dialog[open]')).toBeNull());
		expect(query('.menu-button').getAttribute('aria-expanded')).toBe('false');
	});

	it('closes the wide panel on a click outside', async () => {
		signOutTestAccount();
		await openArticle(1280, 800);
		await openDrawer();

		await userEvent.click(query('.site-footer .identity p'));

		await vi.waitFor(() => expect(document.querySelector('dialog[open]')).toBeNull());
	});

	it('offers language and theme in the mobile menu', async () => {
		signOutTestAccount();
		await openArticle(390, 800);

		const drawer = await openDrawer();

		expect(drawer.matches(':modal')).toBe(true);
		expect(drawer.querySelector('.language-menu .trigger')?.checkVisibility()).toBe(true);
		expect(drawer.querySelector('.theme-selector')?.checkVisibility()).toBe(true);
	});

	it('offers registration as the only outlined action', async () => {
		signOutTestAccount();
		await openArticle(390, 800);
		await openDrawer();

		const drawer = page.getByRole('dialog');
		const register = drawer.getByRole('link', { name: 'Create account' }).element();
		const signIn = drawer.getByRole('link', { name: 'Sign in' }).element();
		expect(getComputedStyle(register).borderTopWidth).toBe('1px');
		expect(getComputedStyle(register).borderTopColor).not.toBe('rgba(0, 0, 0, 0)');
		expect(getComputedStyle(register).backgroundColor).toBe('rgba(0, 0, 0, 0)');
		expect(getComputedStyle(signIn).borderTopColor).toBe('rgba(0, 0, 0, 0)');
	});
});

describe('hover', () => {
	it.each([
		['.account .sign-in', 1280],
		['.account .outlined', 1280],
		['.search-link', 390],
		['.menu-button', 390],
		['.site-header .language-menu .trigger .current', 1280],
		['.site-header .language-menu .trigger', 900],
		['.site-header .theme-menu .trigger', 1280]
	])('changes %s', async (selector, width) => {
		signOutTestAccount();
		await openArticle(width, 800);
		const control = query(selector);
		const describe = () => {
			const style = getComputedStyle(control);
			return [
				style.borderTopColor,
				style.backgroundColor,
				style.color,
				style.textDecorationLine
			].join('|');
		};
		const idle = describe();

		await userEvent.hover(control);

		await vi.waitFor(() => expect(describe()).not.toBe(idle));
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

	it('aligns the wordmark and the links with the two lines of the page', async () => {
		signOutTestAccount();
		await openIndexPage(1280);

		const brand = query('.site-footer .brand').getBoundingClientRect();
		const label = query('.site-footer h2').getBoundingClientRect();
		const link = query('.site-footer .group a').getBoundingClientRect();
		expect(brand.left).toBeCloseTo(query('.rail').getBoundingClientRect().left, 0);
		expect(label.left).toBeCloseTo(query('main').getBoundingClientRect().left, 0);
		expect(link.left).toBeCloseTo(label.left, 0);
	});

	it('describes Rhemon in one sentence below the wordmark', async () => {
		signOutTestAccount();
		await openArticle(1280, 800);

		const identity = query('.site-footer .identity');
		expect(identity.innerText.trim()).toBe('An independent, open-source encyclopedia.');
		const footer = query('.site-footer').innerText;
		expect(footer).not.toContain('Knowledge worth knowing.');
		expect(footer).not.toContain('An open encyclopedia for a world of ideas.');
		expect(footer).not.toContain('Rhemon is an independent, open-source encyclopedia.');
	});

	it.each([390, 1280])('leaves language and theme to the header at %i px', async (width) => {
		signOutTestAccount();
		await openArticle(width, 800);

		const footer = query('.site-footer');
		expect(footer.querySelector('[aria-haspopup="menu"], fieldset, input')).toBeNull();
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
		const repository = navigation.getByRole('link', { name: 'Source code' });
		await expect.element(repository).toHaveAttribute('href', REPOSITORY_URL);
	});

	it('links to the repository and to the content licensing', async () => {
		signOutTestAccount();
		await openArticle(1280, 800);

		const footer = page.getByRole('contentinfo');
		await expect
			.element(footer.getByRole('link', { name: 'Rhemon on GitHub' }))
			.toHaveAttribute('href', REPOSITORY_URL);
		const notice = query('.site-footer .licensing p');
		expect(notice.textContent).toContain(
			'Article text is available under the Creative Commons Attribution-ShareAlike 4.0 License'
		);
		await expect
			.element(page.elementLocator(notice).getByRole('link', { name: 'Content licensing' }))
			.toHaveAttribute('href', '/help/policies/content-licensing');
	});

	it('shows no legal links without a configuration', async () => {
		signOutTestAccount();
		await openArticle(1280, 800);

		expect(document.querySelector('.site-footer .legal')).toBeNull();
	});
});
