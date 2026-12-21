// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { closePage, openPage, query, signOutTestAccount } from '#lib/testing/page-harness.ts';
import HelpArticlePage from '../../../routes/help/[[lang=help_language]]/article/[slug]/+page.svelte';
import HelpSearchPage from '../../../routes/help/[[lang=help_language]]/search/+page.svelte';
import type { HelpDocument } from './types.ts';

const LONG_WORD = 'Bestätigungsnachrichtenzustellung';
const LONG_COMMAND = 'compose.yaml:/srv/rhemon/configuration/compose.production.yaml';
const SIZES: [number, string][] = [
	[320, '100%'],
	[320, '200%'],
	[390, '200%'],
	[1280, '100%']
];

const ROOT = '0198f2d0-0000-7000-8000-000000000001';
const HEADING = '0198f2d0-0000-7000-8000-000000000002';
const TEXT = '0198f2d0-0000-7000-8000-000000000003';
const PARAGRAPH = '0198f2d0-0000-7000-8000-000000000004';
const LIST = '0198f2d0-0000-7000-8000-000000000005';
const LIST_ITEM = '0198f2d0-0000-7000-8000-000000000006';

const COMMAND = [{ type: 'text', text: LONG_COMMAND, marks: [{ type: 'code' }] }];
const HELP_DOCUMENT: HelpDocument = {
	kind: 'article',
	slug: 'run-your-own-instance',
	title: 'Run your own instance',
	summary: '',
	category: 'self-hosting',
	draft: false,
	updatedAt: '2026-12-01',
	related: [],
	formulas: new Map(),
	document: {
		schema: 1,
		root: ROOT,
		nodes: {
			[ROOT]: { type: 'article', children: [HEADING, TEXT] },
			[HEADING]: { type: 'heading', content: [{ type: 'text', text: 'Run your own instance' }] },
			[TEXT]: {
				type: 'text',
				blocks: [
					{ id: PARAGRAPH, type: 'paragraph', content: COMMAND },
					{ id: LIST, type: 'list', ordered: false, items: [{ id: LIST_ITEM, content: COMMAND }] }
				]
			}
		},
		sources: {}
	}
};

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

beforeEach(signOutTestAccount);

afterEach(async () => {
	document.documentElement.style.fontSize = '';
	await closePage();
});

describe.each(SIZES)('help pages at %i px and a font size of %s', (width, fontSize) => {
	beforeEach(() => {
		document.documentElement.style.fontSize = fontSize;
	});

	it('wrap long commands of an article', async () => {
		await openPage(width, HelpArticlePage, {
			params: { slug: HELP_DOCUMENT.slug },
			data: { helpDocument: HELP_DOCUMENT },
			form: null
		});

		expect(query('.article-document .list').textContent).toContain(LONG_COMMAND);
		expect(document.documentElement.scrollWidth).toBe(width);
	});

	it('wrap a long search heading', async () => {
		await openPage(width, HelpSearchPage, {
			params: {},
			data: { query: '', results: [] },
			form: null
		});

		query('.search-page h1').textContent = LONG_WORD;

		expect(document.documentElement.scrollWidth).toBe(width);
	});
});
