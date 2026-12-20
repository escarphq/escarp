// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, describe, expect, it } from 'vitest';
import { baseLocale, overwriteGetLocale } from '#lib/paraglide/runtime.js';
import { formatLanguageName } from './language-name.ts';

afterEach(() => overwriteGetLocale(() => baseLocale));

describe('formatLanguageName', () => {
	it.each([
		['de', 'German', 'Deutsch'],
		['en-GB', 'British English', 'Englisch (Vereinigtes Königreich)'],
		['tw', 'Twi', 'Twi'],
		['aae', 'Arbëresh', 'Arbëresh'],
		['qaa', 'qaa', 'qaa'],
		['', 'Not specified', 'Nicht angegeben']
	])('names %j in the interface language', (language, english, german) => {
		expect(formatLanguageName(language)).toBe(english);

		overwriteGetLocale(() => 'de');
		expect(formatLanguageName(language)).toBe(german);
	});
});
