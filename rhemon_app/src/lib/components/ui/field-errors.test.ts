// SPDX-License-Identifier: AGPL-3.0-only

import { render } from 'svelte/server';
import { afterEach, describe, expect, it } from 'vitest';
import { baseLocale, overwriteGetLocale } from '#lib/paraglide/runtime.js';
import TextArea from './TextArea.svelte';
import TextField from './TextField.svelte';

const props = { label: 'Name', error: 'x' };

afterEach(() => overwriteGetLocale(() => baseLocale));

describe.each([
	['en', 'Error:'],
	['de', 'Fehler:']
] as const)('field errors in the interface language %s', (locale, cue) => {
	it.each([
		['TextField', () => render(TextField, { props }).body],
		['TextArea', () => render(TextArea, { props }).body]
	])('introduce the message in %s', (_, renderField) => {
		overwriteGetLocale(() => locale);

		expect(renderField()).toMatch(new RegExp(`<span class="error-cue[^"]*">${cue}</span> x</p>`));
	});
});
