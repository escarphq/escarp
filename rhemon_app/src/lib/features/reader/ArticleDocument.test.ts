// SPDX-License-Identifier: AGPL-3.0-only

import { render } from 'svelte/server';
import { describe, expect, it, vi } from 'vitest';
import fieldNotes from '#lib/fixtures/documents/field-notes-profile.json';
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

		expect(body).toMatch(/<div class="canvas[^"]*" lang="en" dir="ltr">/);
		expect(body).toMatch(/lang="de" aria-label="Einzelnachweis 1"/);
		expect(body).toContain('>Einzelnachweise</h2>');
		expect(body).toMatch(/<a href="#references"(?![^>]* lang=)/);
		expect(body).toMatch(/<p lang="de"[^>]*>Bild nicht verfügbar</);
	});

	it.each([false, true])('renders a profile like an article, reader view %s', (readerView) => {
		const article = structuredClone(fieldNotes);
		article.nodes[fieldNotes.root as '0198f2d0-0000-7000-8000-000000000001'].type = 'article';
		const [profileBody, articleBody] = [fieldNotes, article].map(
			(document) =>
				render(ArticleDocument, { props: { document, resolveMedia: () => undefined, readerView } })
					.body
		);

		expect(profileBody).toMatch(/<h1[^>]*>.*Field notes from the Alps/);
		expect(/class="document-layout[^"]* free-wide designed/.test(profileBody)).toBe(!readerView);
		expect(profileBody).toBe(articleBody);
	});
});
