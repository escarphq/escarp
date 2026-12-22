// SPDX-License-Identifier: AGPL-3.0-only

import { render } from 'svelte/server';
import { describe, expect, it, vi } from 'vitest';
import fieldNotes from '#lib/fixtures/documents/field-notes-profile.json';
import granite from '#lib/fixtures/documents/granite.json';
import platonicSolids from '#lib/fixtures/documents/platonic-solids.json';
import { readRenderedMarkup } from '#lib/testing/rendered-text.ts';

import type { ArticleDocument as Document } from '#lib/features/documents/types.ts';
import {
	createFormulaResolver,
	renderDocumentFormulas
} from '#lib/features/formulas/document-formulas.ts';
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

	it.each([false, true])(
		'never renders layer names, locks, column grids or palettes, reader view %s',
		(readerView) => {
			const { body } = render(ArticleDocument, {
				props: { document: platonicSolids, resolveMedia: () => undefined, readerView }
			});

			for (const hidden of ['Introduction', 'Backdrop', 'Edge link', 'Paper', 'columnGrid']) {
				expect(body).not.toContain(hidden);
			}
			expect(body).not.toMatch(/locked|palette/);
		}
	);

	it('delivers finished formulas without scripts and names headings in plain text', async () => {
		const document: Document = {
			schema: 1,
			root: 'article',
			nodes: {
				article: { type: 'article', children: ['title', 'section', 'formula'] },
				title: { type: 'heading', content: [{ type: 'text', text: 'Roots' }] },
				section: { type: 'section', children: ['heading'] },
				heading: { type: 'heading', content: [{ type: 'math', tex: 'x^2', alt: 'x squared' }] },
				formula: { type: 'formula', tex: '\\sqrt{x}', alt: 'root "of" x' }
			},
			sources: {}
		};
		const resolveFormula = createFormulaResolver(await renderDocumentFormulas(document));
		const renderBody = (resolver?: typeof resolveFormula) =>
			readRenderedMarkup(
				render(ArticleDocument, {
					props: { document, resolveMedia: () => undefined, resolveFormula: resolver }
				}).body
			);

		const body = renderBody(resolveFormula);

		expect(body).toMatch(/<math[^>]* display="block" aria-label="root &quot;of&quot; x"/);
		expect(body).toMatch(/<msqrt><mrow><mi>x<\/mi>/);
		expect(body).toMatch(/<a href="#heading"[^>]*>\s*x squared\s*<\/a>/);
		expect(renderBody()).toContain('<code>\\sqrt{x}</code>');
	});
});
