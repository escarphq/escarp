// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page, userEvent } from 'vitest/browser';
import type { ArticleDocument as Document } from '#lib/features/documents/types.ts';
import { closePage, openPage, query, signInTestAccount } from '#lib/testing/page-harness.ts';
import ArticleDocument from '../ArticleDocument.svelte';

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

const MIN_READABLE_FONT_SIZE = 12;
const CATEGORIES = ['Berlin', 'Hamburg', 'München', 'Köln', 'Frankfurt am Main', 'Stuttgart'];

function createDocument(): Document {
	return {
		schema: 1,
		root: 'article',
		nodes: {
			article: {
				type: 'article',
				children: ['title', 'chart'],
				layouts: { wide: { mode: 'free', width: 1200, height: 700 } }
			},
			title: {
				type: 'heading',
				content: [{ type: 'text', text: 'Cities' }],
				frames: { wide: { x: 40, y: 20, width: 600, height: 60, z: 0 } }
			},
			chart: {
				type: 'chart',
				chart: 'bar',
				title: 'Population',
				unit: 'million',
				categories: CATEGORIES,
				series: [{ name: '', values: [3.7, 1.9, 1.5, 1.1, 0.77, null] }],
				frames: { wide: { x: 40, y: 120, width: 500, height: 300, z: 1 } }
			}
		},
		sources: {}
	};
}

async function openChart(width: number) {
	await openPage(width, ArticleDocument, {
		document: createDocument(),
		language: 'en',
		resolveMedia: () => undefined
	});
}

beforeEach(signInTestAccount);

afterEach(closePage);

describe('chart in an article', () => {
	it('fills its frame in a free layout without outgrowing it', async () => {
		await openChart(1280);

		const frame = query('[data-node-id="chart"]').getBoundingClientRect();
		const chart = query('.chart').getBoundingClientRect();
		const plot = query('.chart .plot').getBoundingClientRect();
		expect(frame.height / frame.width).toBeCloseTo(300 / 500, 1);
		expect(chart.height).toBeCloseTo(frame.height, 0);
		expect(plot.height).toBeGreaterThan(frame.height * 0.35);
	});

	it('keeps every label readable on a phone', async () => {
		await openChart(320);

		const labels = [...document.querySelectorAll('.category-axis .text')];
		expect(labels.map((label) => label.textContent)).toEqual(CATEGORIES);
		for (const label of labels) {
			expect(parseFloat(getComputedStyle(label).fontSize)).toBeGreaterThanOrEqual(
				MIN_READABLE_FONT_SIZE
			);
			expect(label.scrollHeight).toBeLessThanOrEqual(label.clientHeight + 1);
		}
		expect(document.documentElement.scrollWidth).toBeLessThanOrEqual(320);
	});

	it('reads values out with the keyboard', async () => {
		await openChart(800);

		const probe = page.getByRole('slider');
		(probe.element() as HTMLElement).focus();
		await userEvent.keyboard('{ArrowRight}');

		await expect.element(probe).toHaveAttribute('aria-valuetext', 'Hamburg: 1.9\u00a0million');
		expect(query('.readout').textContent).toContain('1.9');
	});
});
