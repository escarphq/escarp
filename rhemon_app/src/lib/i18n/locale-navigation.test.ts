// SPDX-License-Identifier: AGPL-3.0-only

import { afterAll, beforeEach, describe, expect, it, vi } from 'vitest';

const pseudoLocales = await vi.hoisted(async () => {
	const { compilePseudoLocales } = await import('./testing/pseudo-locales.ts');
	return compilePseudoLocales();
});

vi.mock('#lib/paraglide/runtime.js', () => pseudoLocales.load('runtime'));

const ORIGIN = 'https://rhemon.example';

const page = { cookie: '', languages: ['en'] };

const location = {
	href: '',
	pathname: '',
	search: '',
	protocol: 'https:',
	reload: vi.fn(),
	replace: vi.fn(),
	assign: vi.fn()
};

vi.stubGlobal('document', {
	get cookie() {
		return page.cookie;
	},
	set cookie(value: string) {
		page.cookie = value.split(';')[0];
	}
});
vi.stubGlobal('navigator', {
	get languages() {
		return page.languages;
	}
});
vi.stubGlobal('window', { location });

const { chooseLocale, loadPageInOtherLocale, reloadRestoredPage } =
	await import('./locale-navigation.ts');
const { overwriteGetLocale } = await import('#lib/paraglide/runtime.js');

type Navigation = Parameters<typeof loadPageInOtherLocale>[0];

function openDocument(locale: 'en' | 'de', path: string) {
	const url = new URL(path, ORIGIN);
	Object.assign(location, { href: url.href, pathname: url.pathname, search: url.search });
	overwriteGetLocale(() => locale);
}

function navigate(from: string, to: string, type: 'link' | 'popstate' = 'link') {
	return loadPageInOtherLocale({
		from: { url: new URL(from, ORIGIN) },
		to: { url: new URL(to, ORIGIN) },
		type
	} as Navigation);
}

beforeEach(() => {
	page.cookie = '';
	page.languages = ['en'];
	location.reload.mockClear();
	location.replace.mockClear();
	location.assign.mockClear();
});

afterAll(async () => {
	vi.unstubAllGlobals();
	await pseudoLocales.remove();
});

describe('loadPageInOtherLocale', () => {
	it.each([
		['en', '/help', '/help/search'],
		['de', '/', '/articles/granite'],
		['de', '/', '/help/de'],
		['en', '/', '/studio'],
		['de', '/', '/studio/granite']
	] as const)('keeps client navigation within %s from %s to %s', (locale, from, to) => {
		page.cookie = `rhemon-locale=${locale}`;
		openDocument(locale, from);

		expect(navigate(from, to)).toBeUndefined();
		expect(location.replace).not.toHaveBeenCalled();
	});

	it.each([
		['de', '/', '/help'],
		['de', '/help/de', '/help'],
		['en', '/help', '/help/de']
	] as const)('loads pages with another fixed language (%s, %s to %s)', (locale, from, to) => {
		openDocument(locale, from);

		expect(navigate(from, to)).toBeInstanceOf(Promise);
		expect(location.replace).toHaveBeenCalledExactlyOnceWith(`${ORIGIN}${to}`);
	});

	it('returns to the chosen language after a page with a fixed language', () => {
		page.cookie = 'rhemon-locale=de';
		openDocument('en', '/help/article/create-an-account');

		expect(navigate('/help/article/create-an-account', '/articles/granite')).toBeInstanceOf(
			Promise
		);
	});

	it('uses the browser language when nothing was chosen', () => {
		page.languages = ['fr', 'de-AT'];
		openDocument('en', '/help');

		expect(navigate('/help', '/')).toBeInstanceOf(Promise);
	});

	it.each([
		['/help/de', 'popstate'],
		['/help/de/article/create-an-account#overview', 'link']
	] as const)('reloads %s in place after %s', (to, type) => {
		openDocument('en', '/help');

		expect(navigate('/help', to, type)).toBeInstanceOf(Promise);
		expect(location.reload).toHaveBeenCalledOnce();
		expect(location.replace).not.toHaveBeenCalled();
	});
});

describe('reloadRestoredPage', () => {
	it.each([
		['a page in the previous language', 'en', '/', 'de', true],
		['a page in the chosen language', 'de', '/', 'de', false],
		['a page without a chosen language', 'de', '/', '', false],
		['a page with a fixed language', 'en', '/help', 'de', false]
	] as const)('handles %s', (_, locale, path, choice, reloads) => {
		page.cookie = choice && `rhemon-locale=${choice}`;
		openDocument(locale, path);

		reloadRestoredPage({ persisted: true });

		expect(location.reload).toHaveBeenCalledTimes(reloads ? 1 : 0);
	});

	it('ignores pages that were loaded normally', () => {
		page.cookie = 'rhemon-locale=de';
		openDocument('en', '/');

		reloadRestoredPage({ persisted: false });

		expect(location.reload).not.toHaveBeenCalled();
	});
});

describe('chooseLocale', () => {
	it('stores the choice and reloads ordinary pages at the same address', async () => {
		openDocument('en', '/articles/granite');

		await chooseLocale('de');

		expect(page.cookie).toBe('rhemon-locale=de');
		expect(location.reload).toHaveBeenCalledOnce();
		expect(location.assign).not.toHaveBeenCalled();
	});

	it('opens help pages in the chosen language', async () => {
		openDocument('en', '/help/search?q=password');

		await chooseLocale('de');

		expect(location.assign).toHaveBeenCalledExactlyOnceWith('/help/de/search?q=password');
	});

	it('stores the language of the page without loading it again', async () => {
		openDocument('de', '/');

		await chooseLocale('de');

		expect(page.cookie).toBe('rhemon-locale=de');
		expect(location.reload).not.toHaveBeenCalled();
	});
});
