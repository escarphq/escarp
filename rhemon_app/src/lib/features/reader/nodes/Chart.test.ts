// SPDX-License-Identifier: AGPL-3.0-only

import { render } from 'svelte/server';
import { afterEach, describe, expect, it } from 'vitest';
import type { ArticleDocument as Document } from '#lib/features/documents/types.ts';
import { overwriteGetLocale } from '#lib/paraglide/runtime.js';
import ArticleDocument from '../ArticleDocument.svelte';

function renderChart(fields: Record<string, unknown>): string {
	const document: Document = {
		schema: 1,
		root: 'article',
		nodes: {
			article: { type: 'article', children: ['title', 'chart'] },
			title: { type: 'heading', content: [{ type: 'text', text: 'Climate' }] },
			chart: {
				type: 'chart',
				chart: 'bar',
				title: 'Rainfall',
				unit: 'mm',
				categories: ['2020', '2021', '2022'],
				series: [
					{ name: 'North', values: [1200.5, null, 0] },
					{ name: 'South', values: [800, 900, 1000] }
				],
				...fields
			}
		},
		sources: {}
	};
	return render(ArticleDocument, {
		props: { document, language: 'en', resolveMedia: () => undefined }
	}).body;
}

function countMatches(body: string, pattern: RegExp): number {
	return [...body.matchAll(pattern)].length;
}

afterEach(() => overwriteGetLocale(() => 'en'));

describe('chart rendering on the server', () => {
	it('names the picture, draws every value and offers the data as a table', () => {
		const body = renderChart({});

		expect(body).toMatch(/<svg[^>]*role="img"[^>]*aria-label="Rainfall\. [^"]*2 series[^"]*"/);
		expect(countMatches(body, /<rect[^>]*class="bar /g)).toBe(5);
		expect(body).toMatch(/<th scope="row"[^>]*>2020<\/th>/);
		expect(body).toContain('North (mm)');
		expect(body).toContain('1,200.5');
		expect(body).toContain('No value');
	});

	it('uses the description as the name and formats numbers for the interface language', () => {
		overwriteGetLocale(() => 'de');

		const body = renderChart({ description: 'Rain is getting rarer.' });

		expect(body).toContain('aria-label="Rainfall. Rain is getting rarer."');
		expect(body).toContain('1.200,5');
	});

	it.each([
		['noData', { series: [] }],
		['pieSeries', { chart: 'pie' }],
		['kind', { chart: 'radar' }]
	])('shows a notice instead of a picture: %s', (problem, fields) => {
		const body = renderChart(fields);

		expect(body).toContain(`data-chart-problem="${problem}"`);
		expect(body).not.toContain('role="img"');
		expect(body.includes('<table')).toBe(problem !== 'noData');
	});

	it('survives malformed charts and never repeats their colors unchecked', () => {
		const body = renderChart({
			title: 5,
			categories: 'none',
			series: [{ name: null, color: 'red;background:url(x)', values: 'none' }, 7],
			yAxis: [],
			caption: {}
		});

		expect(body).toContain('data-chart-problem="noData"');
		expect(body).not.toContain('url(x)');
	});
});
