// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page } from 'vitest/browser';
import type { ArticleDocument, TableNode } from '#lib/features/documents/types.ts';
import {
	closePage,
	createArticle,
	openPage,
	query,
	signInTestAccount
} from '#lib/testing/page-harness.ts';
import ArticlePage from '../../../routes/articles/[[language=content_language]]/[slug]/+page.svelte';

const ROOT = '0198f2d0-0000-7000-8000-000000000001';
const HEADING = '0198f2d0-0000-7000-8000-000000000002';
const TABLE = '0198f2d0-0000-7000-8000-000000000003';
const NARROW = 320;
const WIDE = 1280;
const COLUMNS = 8;
const ROWS = 6;
const ROUNDING = 1;

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

function createTable(): TableNode {
	return {
		type: 'table',
		caption: [{ type: 'text', text: 'Highest mountains' }],
		columns: Array.from({ length: COLUMNS }, () => ({})),
		rows: Array.from({ length: ROWS }, (_, row) => ({
			cells: Array.from({ length: COLUMNS }, (_, column) => ({
				id: `0198f2d0-0000-7000-8001-0000000${row}${column}000`,
				content: [{ type: 'text', text: `Mountain ${row}.${column}` }]
			}))
		})),
		headerRows: 1,
		frames: { wide: { x: 100, y: 100, width: 800, height: 60, z: 0 } }
	};
}

async function openTable(width: number) {
	const document: ArticleDocument = {
		schema: 1,
		root: ROOT,
		nodes: {
			[ROOT]: {
				type: 'article',
				children: [HEADING, TABLE],
				layouts: { wide: { mode: 'free', width: 1000, height: 200 } }
			},
			[HEADING]: {
				type: 'heading',
				content: [{ type: 'text', text: 'Mountains' }],
				frames: { wide: { x: 0, y: 0, width: 400, height: 40, z: 0 } }
			},
			[TABLE]: createTable()
		},
		sources: {}
	};
	const article = createArticle(document);
	await openPage(width, ArticlePage, {
		params: { slug: article.slug },
		data: { article, versions: null, media: {}, formulas: new Map() }
	});
}

beforeEach(() => signInTestAccount());

afterEach(() => closePage());

describe('table layout', () => {
	it('scrolls inside a labelled region when the screen is too narrow', async () => {
		await openTable(NARROW);
		const region = page.getByRole('region', { name: 'Highest mountains' });
		await expect.element(region).toHaveAttribute('tabindex', '0');
		expect(document.documentElement.scrollWidth).toBeLessThanOrEqual(NARROW);
	});

	it('grows beyond its frame so that caption and rows stay visible', async () => {
		await openTable(WIDE);
		const region = query('.table-region');
		const lastRow = query('.table-region tr:last-child').getBoundingClientRect();
		expect(region.scrollHeight).toBeLessThanOrEqual(region.clientHeight);
		expect(lastRow.bottom).toBeLessThanOrEqual(region.getBoundingClientRect().bottom + ROUNDING);
		expect(region.hasAttribute('tabindex')).toBe(false);
	});
});
