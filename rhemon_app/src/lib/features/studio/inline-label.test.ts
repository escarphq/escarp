// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, describe, expect, it } from 'vitest';
import { baseLocale, overwriteGetLocale } from '#lib/paraglide/runtime.js';
import { toInlineLabel } from './inline-label.ts';

afterEach(() => overwriteGetLocale(() => baseLocale));

describe('toInlineLabel', () => {
	it('lowercases English labels and keeps German nouns capitalized', () => {
		overwriteGetLocale(() => 'en');
		expect(toInlineLabel('Change alt text')).toBe('change alt text');
		overwriteGetLocale(() => 'de');
		expect(toInlineLabel('Alternativtext ändern')).toBe('Alternativtext ändern');
	});
});
