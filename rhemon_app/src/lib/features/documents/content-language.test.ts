// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { getContentDirection, readContentLanguage } from './content-language.ts';

describe('readContentLanguage', () => {
	it.each([
		['de', 'de'],
		['pt-BR', 'pt-BR'],
		['zh-Hant', 'zh-Hant'],
		['es-419', 'es-419']
	])('keeps %s', (value, language) => {
		expect(readContentLanguage(value)).toBe(language);
	});

	it.each([undefined, null, 7, '', 'und', 'und-Arab', '"><script>'])(
		'treats %s as unknown',
		(value) => {
			expect(readContentLanguage(value)).toBe('');
		}
	);
});

describe('getContentDirection', () => {
	it.each([
		'ar',
		'az-Arab',
		'ckb',
		'dv',
		'fa',
		'he',
		'ks',
		'lad',
		'nqo',
		'pa-Arab',
		'ps',
		'rhg',
		'sd',
		'syr',
		'ug',
		'ur',
		'yi'
	])('reads %s from right to left', (language) => {
		expect(getContentDirection(language)).toBe('rtl');
	});

	it.each(['de', 'en-GB', 'ja', 'ku', 'lad-Latn', 'nds', 'pa', 'sr-Cyrl', 'uz-Latn', 'zh-Hant'])(
		'reads %s from left to right',
		(language) => {
			expect(getContentDirection(language)).toBe('ltr');
		}
	);

	it.each([undefined, '', 'und', '"><script>'])('leaves the direction open for %s', (language) => {
		expect(getContentDirection(language)).toBeUndefined();
	});
});
