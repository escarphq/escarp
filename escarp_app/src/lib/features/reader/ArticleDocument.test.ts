// SPDX-License-Identifier: AGPL-3.0-only

import { render } from 'svelte/server';
import { describe, expect, it, vi } from 'vitest';
import granite from '#lib/fixtures/documents/granite.json';

import { overwriteGetLocale } from '#lib/paraglide/runtime.js';
import ArticleDocument from './ArticleDocument.svelte';

vi.mock('@lucide/svelte', () => ({ ImageOff: () => undefined }));

describe('ArticleDocument', () => {
	it('keeps the language of the article inside a german interface', () => {
		overwriteGetLocale(() => 'de');

		const { body } = render(ArticleDocument, {
			props: {
				document: granite,
				language: 'en',
				resolveMedia: () => undefined
			}
		});

		expect(body).toMatch(/<div class="canvas[^"]*" lang="en">/);
		expect(body).toMatch(/lang="de" aria-label="Einzelnachweis 1"/);
		expect(body).toContain('>Einzelnachweise</h2>');
		expect(body).toMatch(/<a href="#references"(?![^>]* lang=)/);
		expect(body).toMatch(/<p lang="de"[^>]*>Bild nicht verfügbar</);
	});
});
