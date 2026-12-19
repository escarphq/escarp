// SPDX-License-Identifier: AGPL-3.0-only

import { afterAll, beforeEach, describe, expect, it, vi } from 'vitest';

const pseudoLocales = await vi.hoisted(async () => {
	const { compilePseudoLocales } = await import('./testing/pseudo-locales.ts');
	return compilePseudoLocales();
});

vi.mock('#lib/paraglide/runtime.js', () => pseudoLocales.load('runtime'));

const writtenCookies: string[] = [];
const reload = vi.fn();
const documentElement = { lang: 'de' };

vi.stubGlobal('document', {
	documentElement,
	get cookie() {
		return 'escarp-locale=ar';
	},
	set cookie(value: string) {
		writtenCookies.push(value);
	}
});
vi.stubGlobal('window', {
	location: { href: 'https://escarp.example/', protocol: 'https:', reload }
});

const { adoptDocumentLocale } = await import('./document-locale.ts');
const runtime = await import('#lib/paraglide/runtime.js');

beforeEach(() => {
	writtenCookies.length = 0;
	reload.mockClear();
	documentElement.lang = 'de';
});

afterAll(async () => {
	vi.unstubAllGlobals();
	await pseudoLocales.remove();
});

describe('adoptDocumentLocale', () => {
	it('hydrates in the language the server rendered', () => {
		adoptDocumentLocale();

		expect(runtime.getLocale()).toBe('de');
	});

	it('does not store the language without a choice', () => {
		adoptDocumentLocale();
		runtime.getLocale();

		expect(writtenCookies).toEqual([]);
	});

	it('falls back to english when the document names no supported language', () => {
		documentElement.lang = 'xx';

		adoptDocumentLocale();

		expect(runtime.getLocale()).toBe('en');
	});

	it('stores a chosen language and loads the page again', async () => {
		adoptDocumentLocale();

		await runtime.setLocale('en');

		expect(writtenCookies).toEqual([
			'escarp-locale=en; path=/; max-age=34560000; samesite=lax; secure'
		]);
		expect(reload).toHaveBeenCalledOnce();
	});
});
