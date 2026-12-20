// SPDX-License-Identifier: AGPL-3.0-only

import { mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page, userEvent } from 'vitest/browser';
import '#lib/styles/tokens.css';
import '#lib/styles/base.css';
import { query } from '#lib/testing/page-harness.ts';
import ArticleLanguageMenu from './ArticleLanguageMenu.svelte';
import { DIRECT_VERSION_LIMIT, nameVersion, orderVersions } from './language-versions.ts';
import type { NamedVersion } from './language-versions.ts';

const LANGUAGES = [
	'de',
	'en',
	'fr',
	'es',
	'it',
	'pl',
	'sv',
	'ja',
	'ar',
	'zh-Hant',
	'pt-BR',
	'nl',
	'ru',
	'uk',
	'cs',
	'sk',
	'hu',
	'ro',
	'bg',
	'hr',
	'sr',
	'sl',
	'el',
	'tr',
	'he',
	'fa',
	'hi',
	'bn',
	'ta',
	'te',
	'th',
	'vi',
	'id',
	'ms',
	'ko',
	'fi',
	'da',
	'nb',
	'is',
	'ga',
	'cy',
	'eu',
	'ca',
	'gl',
	'et',
	'lv',
	'lt',
	'sq',
	'mk',
	'hy',
	'ka',
	'af',
	'sw'
];
const MANY_VERSIONS = 52;
const SMALL_VERSIONS = 4;
const OVERFLOW_VERSIONS = 7;
const INTERFACE_LOCALE = 'en';
const MINIMUM_CONTRAST = 4.5;
const LONG_OWN_NAME = 'Donaudampfschifffahrtsgesellschaftssprache';
const LONG_LOCAL_NAME =
	'A language name that is much longer than the menu could ever hold in one line';

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

let mounted: Record<string, unknown>;
let row: HTMLElement;

function createVersions(count: number): NamedVersion[] {
	const versions = LANGUAGES.slice(0, count).map((language, index) =>
		nameVersion({
			articleId: `0198f2d0-0000-7000-8000-${String(index).padStart(12, '0')}`,
			language,
			slug: `article-${language}`,
			title: `Article ${language}`
		})
	);
	const current = versions[0];
	return orderVersions(versions, current.articleId, INTERFACE_LOCALE);
}

function withLongNames(versions: NamedVersion[]): NamedVersion[] {
	return versions.map((version, index) =>
		index === 1 ? { ...version, ownName: LONG_OWN_NAME, localName: LONG_LOCAL_NAME } : version
	);
}

function render(versions: NamedVersion[], translatable = true): void {
	mounted = mount(ArticleLanguageMenu, {
		target: row,
		props: { current: versions[0], versions, translatable }
	});
}

function trigger(): HTMLElement {
	return query('.trigger');
}

function menu(): HTMLElement {
	return query('[role="menu"]');
}

function dialog(): HTMLDialogElement {
	return query('dialog') as HTMLDialogElement;
}

function items(): HTMLElement[] {
	return Array.from(menu().querySelectorAll<HTMLElement>('[role="menuitem"]'));
}

function itemNames(): string[] {
	return items().map((item) => item.textContent.replaceAll(/\s+/g, ' ').trim());
}

function versionNames(): string[] {
	return items()
		.filter((item) => item.hasAttribute('hreflang'))
		.map((item) => item.querySelector('[lang]')?.textContent.trim() ?? '');
}

function listedNames(): string[] {
	return Array.from(dialog().querySelectorAll('li a [lang]')).map((name) =>
		name.textContent.trim()
	);
}

function focusedText(): string | undefined {
	return document.activeElement?.textContent.replaceAll(/\s+/g, ' ').trim();
}

async function openMenu(): Promise<void> {
	await page.elementLocator(trigger()).click();
	await vi.waitFor(() => expect(menu().hidden).toBe(false));
}

async function openDialog(): Promise<void> {
	await openMenu();
	const showAll = items().find((item) => item.tagName === 'BUTTON');
	if (!showAll) throw new Error('The menu has no button for all languages');
	showAll.click();
	await vi.waitFor(() => expect(dialog().open).toBe(true));
}

function toChannels(color: string): number[] {
	const numbers = color.match(/-?[\d.]+/g)?.map(Number) ?? [];
	const channels = numbers.slice(0, 3);
	return color.startsWith('color(') ? channels.map((channel) => channel * 255) : channels;
}

function luminance(color: string): number {
	const [red, green, blue] = toChannels(color).map((channel) => {
		const value = channel / 255;
		return value <= 0.03928 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
	});
	return 0.2126 * red + 0.7152 * green + 0.0722 * blue;
}

function contrast(foreground: string, background: string): number {
	const [lighter, darker] = [luminance(foreground), luminance(background)].sort((a, b) => b - a);
	return (lighter + 0.05) / (darker + 0.05);
}

function expectInsideViewportWidth(element: HTMLElement, label: string): void {
	const { left, right } = element.getBoundingClientRect();
	expect(left, `${label} left`).toBeGreaterThanOrEqual(0);
	expect(right, `${label} right`).toBeLessThanOrEqual(window.innerWidth);
}

function expectInsideViewport(element: HTMLElement, label: string): void {
	expectInsideViewportWidth(element, label);
	const { top, bottom } = element.getBoundingClientRect();
	expect(top, `${label} top`).toBeGreaterThanOrEqual(0);
	expect(bottom, `${label} bottom`).toBeLessThanOrEqual(window.innerHeight);
}

function expectNoHorizontalOverflow(): void {
	expect(document.documentElement.scrollWidth).toBeLessThanOrEqual(window.innerWidth);
}

beforeEach(async () => {
	await page.viewport(1280, 800);
	row = document.createElement('div');
	row.style.cssText =
		'display: flex; justify-content: space-between; align-items: center; gap: 1rem';
	const tabs = document.createElement('span');
	tabs.textContent = 'Article';
	row.append(tabs);
	document.body.append(row);
});

afterEach(async () => {
	await unmount(mounted);
	row.remove();
	delete document.documentElement.dataset.theme;
	document.documentElement.style.fontSize = '';
});

describe('ArticleLanguageMenu with few versions', () => {
	it('lists every version in the given order and marks the current one', async () => {
		const versions = createVersions(SMALL_VERSIONS);
		render(versions);
		await openMenu();

		expect(versionNames()).toEqual(versions.map(({ ownName }) => ownName));
		expect(itemNames().some((name) => /^All \d+ languages$/.test(name))).toBe(false);
		const current = items().filter((item) => item.getAttribute('aria-current') === 'page');
		expect(current).toHaveLength(1);
		expect(current[0]).toBe(items()[0]);
	});

	it('offers translation only when the article is translatable', async () => {
		render(createVersions(SMALL_VERSIONS), true);
		await openMenu();
		expect(itemNames()).toContain('Create translation');
		await unmount(mounted);

		render(createVersions(SMALL_VERSIONS), false);
		await openMenu();
		expect(itemNames()).not.toContain('Create translation');
		expect(itemNames()).toContain('Edit language versions');
	});

	it('links to the language versions page of the current article', async () => {
		const versions = createVersions(SMALL_VERSIONS);
		render(versions);
		await openMenu();

		const edit = items().find((item) => item.textContent.includes('Edit language versions'));
		expect(edit?.getAttribute('href')).toMatch(
			new RegExp(`/articles/${versions[0].language}/${versions[0].slug}/languages$`)
		);
		const create = items().find((item) => item.textContent.includes('Create translation'));
		expect(create?.getAttribute('href')).toMatch(
			new RegExp(`/studio/translate/${versions[0].articleId}$`)
		);
	});
});

describe('ArticleLanguageMenu with many versions', () => {
	it.each([OVERFLOW_VERSIONS, MANY_VERSIONS])(
		'shows six versions and a button for all %i languages',
		async (count) => {
			const versions = createVersions(count);
			render(versions);
			await openMenu();

			expect(versionNames()).toEqual(
				versions.slice(0, DIRECT_VERSION_LIMIT).map(({ ownName }) => ownName)
			);
			expect(itemNames()).toContain(`All ${count} languages`);
			expect(items()).toHaveLength(DIRECT_VERSION_LIMIT + 3);
		}
	);
});

describe('ArticleLanguageMenu keyboard', () => {
	it('opens with ArrowDown and moves through the items', async () => {
		render(createVersions(OVERFLOW_VERSIONS));
		trigger().focus();
		await userEvent.keyboard('{ArrowDown}');
		await vi.waitFor(() => expect(document.activeElement).toBe(items()[0]));

		await userEvent.keyboard('{ArrowDown}');
		expect(document.activeElement).toBe(items()[1]);
		await userEvent.keyboard('{ArrowUp}');
		expect(document.activeElement).toBe(items()[0]);
		await userEvent.keyboard('{ArrowUp}');
		expect(document.activeElement).toBe(items().at(-1));
		await userEvent.keyboard('{Home}');
		expect(document.activeElement).toBe(items()[0]);
		await userEvent.keyboard('{End}');
		expect(document.activeElement).toBe(items().at(-1));
		await userEvent.keyboard('{ArrowDown}');
		expect(document.activeElement).toBe(items()[0]);
	});

	it('closes with Escape and returns focus to the trigger', async () => {
		render(createVersions(SMALL_VERSIONS));
		trigger().focus();
		await userEvent.keyboard('{ArrowDown}');
		await vi.waitFor(() => expect(document.activeElement).toBe(items()[0]));

		await userEvent.keyboard('{Escape}');

		expect(menu().hidden).toBe(true);
		expect(trigger().getAttribute('aria-expanded')).toBe('false');
		expect(document.activeElement).toBe(trigger());
	});

	it('opens the dialog from the menu with Enter and returns focus on Escape', async () => {
		render(createVersions(OVERFLOW_VERSIONS));
		trigger().focus();
		await userEvent.keyboard('{ArrowDown}');
		await vi.waitFor(() => expect(document.activeElement).toBe(items()[0]));
		for (let step = 0; step < DIRECT_VERSION_LIMIT; step += 1) {
			await userEvent.keyboard('{ArrowDown}');
		}
		expect(focusedText()).toBe(`All ${OVERFLOW_VERSIONS} languages`);

		await userEvent.keyboard('{Enter}');

		await vi.waitFor(() => expect(dialog().open).toBe(true));
		expect(menu().hidden).toBe(true);
		expect(document.activeElement).toBe(dialog().querySelector('input[type="search"]'));

		await userEvent.keyboard('{Escape}');

		await vi.waitFor(() => expect(document.querySelector('dialog')).toBeNull());
		expect(document.activeElement).toBe(trigger());
	});
});

describe('ArticleLanguagesDialog search', () => {
	async function search(text: string): Promise<void> {
		await page.getByRole('searchbox', { name: 'Search languages' }).fill(text);
	}

	function status(): string {
		return query('dialog [role="status"]').textContent.trim();
	}

	it.each(['span', 'españ', 'SPANISH'])('finds Spanish with "%s"', async (text) => {
		render(createVersions(MANY_VERSIONS));
		await openDialog();

		await search(text);

		await vi.waitFor(() => expect(listedNames()).toEqual(['Español']));
		expect(status()).toBe('1 language found');
	});

	it('reports a query without match and restores the list when cleared', async () => {
		render(createVersions(MANY_VERSIONS));
		await openDialog();
		expect(listedNames()).toHaveLength(MANY_VERSIONS);

		await search('qqqqqq');

		await vi.waitFor(() => expect(dialog().querySelectorAll('li')).toHaveLength(0));
		expect(status()).toBe('No language matches your search.');

		await search('');

		await vi.waitFor(() => expect(listedNames()).toHaveLength(MANY_VERSIONS));
		expect(status()).toBe('');
	});

	it('scrolls the list and keeps the dialog size while filtering', async () => {
		render(createVersions(MANY_VERSIONS));
		await openDialog();
		const list = query('dialog ul');
		expect(list.scrollHeight).toBeGreaterThan(list.clientHeight);
		const before = dialog().getBoundingClientRect();

		await search('span');
		await vi.waitFor(() => expect(listedNames()).toHaveLength(1));

		const after = dialog().getBoundingClientRect();
		expect(after.width).toBe(before.width);
		expect(after.height).toBe(before.height);
	});
});

describe('ArticleLanguageMenu layout', () => {
	const cases = [320, 1280].flatMap((width) =>
		['100%', '200%'].map((fontSize) => ({ width, fontSize }))
	);

	it.each(cases)('stays inside a $width px viewport at $fontSize', async ({ width, fontSize }) => {
		await page.viewport(width, 800);
		document.documentElement.style.fontSize = fontSize;
		render(withLongNames(createVersions(MANY_VERSIONS)));
		expectInsideViewport(trigger(), 'trigger');
		expectNoHorizontalOverflow();

		await openMenu();
		expectInsideViewportWidth(menu(), 'menu');
		expect(menu().getBoundingClientRect().height).toBeLessThanOrEqual(window.innerHeight * 0.7 + 1);
		menu().scrollTop = menu().scrollHeight;
		expect(menu().scrollTop + menu().clientHeight).toBeGreaterThanOrEqual(menu().scrollHeight - 1);
		expect(menu().scrollWidth).toBeLessThanOrEqual(menu().clientWidth);
		for (const item of items()) {
			expect(item.scrollWidth, item.textContent.trim()).toBeLessThanOrEqual(item.clientWidth);
		}
		expectNoHorizontalOverflow();

		await userEvent.keyboard('{Escape}');
		await openDialog();
		expectInsideViewport(dialog(), 'dialog');
		const list = query('dialog ul');
		expect(list.scrollWidth).toBeLessThanOrEqual(list.clientWidth);
		for (const link of list.querySelectorAll('a')) {
			expect(link.scrollWidth, link.textContent.trim()).toBeLessThanOrEqual(link.clientWidth);
		}
		expectNoHorizontalOverflow();
	});

	it('wraps long language names onto several lines', async () => {
		await page.viewport(320, 800);
		render(withLongNames(createVersions(OVERFLOW_VERSIONS)));
		await openMenu();

		const longItem = items()[1];
		const regularItem = items()[2];
		expect(longItem.getBoundingClientRect().height).toBeGreaterThan(
			regularItem.getBoundingClientRect().height
		);
	});
});

describe('ArticleLanguageMenu themes', () => {
	it.each(['light', 'dark'])('keeps readable text in the %s theme', async (theme) => {
		document.documentElement.dataset.theme = theme;
		render(createVersions(OVERFLOW_VERSIONS));
		await openMenu();

		const background = getComputedStyle(menu()).backgroundColor;
		const texts = [
			...items(),
			...menu().querySelectorAll<HTMLElement>('.local-name')
		] as HTMLElement[];
		for (const text of texts) {
			const { color } = getComputedStyle(text);
			expect(contrast(color, background), text.textContent.trim()).toBeGreaterThanOrEqual(
				MINIMUM_CONTRAST
			);
		}
	});
});
