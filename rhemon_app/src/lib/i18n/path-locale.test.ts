// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { findPathLocale, localizePathname } from './path-locale.ts';

describe('findPathLocale', () => {
	it.each([
		['/help', 'en'],
		['/help/article/create-an-account', 'en'],
		['/help/de', 'de'],
		['/help/de/article/create-an-account', 'de'],
		['/help/xx', 'en'],
		['/studio', 'en'],
		['/studio/granite', 'en']
	])('reads the language of %s from its address', (pathname, locale) => {
		expect(findPathLocale(pathname)).toBe(locale);
	});

	it.each([
		'/',
		'/articles/help',
		'/articles/de',
		'/edit/granite',
		'/helpful',
		'/studios',
		'/settings/preferences'
	])('leaves the language of %s to the reader', (pathname) => {
		expect(findPathLocale(pathname)).toBeUndefined();
	});
});

describe('localizePathname', () => {
	it.each([
		['/help', '/help/de'],
		['/help/search', '/help/de/search'],
		['/help/article/create-an-account', '/help/de/article/create-an-account']
	])('keeps the help page when switching between %s and %s', (english, german) => {
		expect(localizePathname(english, 'de')).toBe(german);
		expect(localizePathname(german, 'en')).toBe(english);
		expect(localizePathname(german, 'de')).toBe(german);
		expect(localizePathname(english, 'en')).toBe(english);
	});

	it('never adds a language to other addresses', () => {
		expect(localizePathname('/articles/granite', 'de')).toBe('/articles/granite');
		expect(localizePathname('/', 'de')).toBe('/');
	});
});
