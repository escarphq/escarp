// SPDX-License-Identifier: AGPL-3.0-only

import { render } from 'svelte/server';
import { describe, expect, it, vi } from 'vitest';
import { readRenderedMarkup } from '#lib/testing/rendered-text.ts';
import ArticleDocument from './ArticleDocument.svelte';

vi.mock('@lucide/svelte', () => ({ ImageOff: () => undefined }));

function renderTable(fields: Record<string, unknown>): string {
	const { body } = render(ArticleDocument, {
		props: {
			document: {
				schema: 1,
				root: 'root',
				nodes: {
					root: { type: 'article', children: ['title', 'table'] },
					title: { type: 'heading', content: [{ type: 'text', text: 'Rivers' }] },
					table: { type: 'table', ...fields }
				},
				sources: {}
			},
			resolveMedia: () => undefined
		}
	});
	return readRenderedMarkup(body).replaceAll(/ class="[^"]*"/g, '');
}

const TEXT = (text: string) => [{ type: 'text', text }];

describe('table in the reader', () => {
	it('renders caption, column widths, header scopes and spans', () => {
		const body = renderTable({
			caption: TEXT('Longest rivers'),
			columns: [{ width: 3 }, { width: 1 }],
			headerRows: 1,
			headerColumns: 1,
			rows: [
				{
					cells: [
						{ id: 'empty', content: [] },
						{ id: 'length', content: TEXT('Length') }
					]
				},
				{
					cells: [
						{ id: 'nile', content: TEXT('Nile') },
						{ id: 'km', content: TEXT('6,650') }
					]
				},
				{ cells: [{ id: 'note', content: TEXT('Estimated'), colspan: 2, align: 'end' }] }
			]
		});
		expect(body).toMatch(/<caption><span id="[^"]+">Longest rivers<\/span><\/caption>/);
		expect(body).toContain('<col style="inline-size: 75%;"/>');
		expect(body).toMatch(/<thead><tr><td data-cell-id="empty">/);
		expect(body).toMatch(/<th scope="col" data-cell-id="length">/);
		expect(body).toMatch(/<th scope="row" data-cell-id="nile">/);
		expect(body).toMatch(
			/<th scope="row" colspan="2" data-cell-id="note" style="text-align: end;">/
		);
	});

	it('ignores invalid values and never copies unknown fields into attributes', () => {
		const body = renderTable({
			columns: [{}],
			lines: { show: 'all', color: 'red;}', width: 'x' },
			rows: [
				{
					cells: [
						{ id: 'a', content: TEXT('<b>'), fill: 'url(x)', align: 'left', onclick: 'alert(1)' }
					]
				}
			]
		});
		expect(body).toContain('&lt;b>');
		expect(body).not.toMatch(/url\(|onclick|text-align|--table-line-color|--cell-fill/);
	});
});
