// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page } from 'vitest/browser';
import ArticleList from '#lib/features/articles/ArticleList.svelte';
import type { ArticleListEntry } from '#lib/features/articles/api.ts';
import type { ArticleDocument, DocumentNode } from '#lib/features/documents/types.ts';
import type { ArticleSearchResult } from '#lib/features/search/api.ts';
import SearchResultList from '#lib/features/search/SearchResultList.svelte';
import { setLocale } from '#lib/paraglide/runtime.js';
import {
	closePage,
	createArticle,
	openPage,
	query,
	signOutTestAccount
} from '#lib/testing/page-harness.ts';
import ArticlePage from '../../../routes/articles/[[language=content_language]]/[slug]/+page.svelte';

const WIDTH = 1000;
const CONTENTS_WIDTH = 1400;
const TITLE_ID = 'title';
const REMOVED_HEADING_ID = 'removed-heading';

vi.mock('$app/env/public', () => ({
	RHEMON_TERMS_URL: undefined,
	RHEMON_PRIVACY_URL: undefined,
	RHEMON_LEGAL_NOTICE_URL: undefined,
	RHEMON_SOURCE_CODE_URL: undefined,
	RHEMON_STUDIO_ENABLED: false
}));
vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));
vi.mock('$app/navigation', () => ({
	goto: vi.fn(() => Promise.resolve()),
	invalidateAll: vi.fn(() => Promise.resolve()),
	afterNavigate: () => {},
	beforeNavigate: () => {},
	onNavigate: () => {}
}));

const nodes: Record<string, DocumentNode> = {
	root: { type: 'article', children: [TITLE_ID, 'text', 'redacted', 'section', 'named-section'] },
	[TITLE_ID]: { type: 'heading', content: [{ type: 'text', text: 'Granite' }] },
	text: {
		type: 'text',
		blocks: [
			{
				type: 'paragraph',
				id: 'paragraph',
				content: [{ type: 'text', text: 'Dense ' }, { type: 'redaction' }]
			}
		]
	},
	redacted: { type: 'redacted' },
	section: { type: 'section', children: [REMOVED_HEADING_ID, 'section-text'] },
	'named-section': {
		type: 'section',
		children: ['named-heading', 'named-text']
	},
	'named-heading': { type: 'heading', content: [{ type: 'text', text: 'Minerals' }] },
	'named-text': {
		type: 'text',
		blocks: [{ id: 'named-paragraph', type: 'paragraph', content: [{ type: 'text', text: 'y' }] }]
	},
	[REMOVED_HEADING_ID]: { type: 'heading', content: [{ type: 'redaction' }] },
	'section-text': {
		type: 'text',
		blocks: [{ type: 'paragraph', id: 'section-paragraph', content: [{ type: 'text', text: 'x' }] }]
	}
};

const redactedDocument: ArticleDocument = {
	schema: 1,
	root: 'root',
	nodes,
	sources: {}
};

const entry: ArticleListEntry = {
	id: '01a28e00-0000-7000-8000-000000000001',
	slug: 'granite',
	language: 'ar',
	title: '',
	createdAt: '2026-12-18T10:00:00Z',
	updatedAt: '2026-12-18T10:00:00Z',
	revision: {
		id: '01a28e00-0000-7000-8000-000000000002',
		parentId: null,
		author: null,
		summary: '',
		createdAt: '2026-12-18T10:00:00Z'
	}
};

const hit: ArticleSearchResult = {
	id: '01a28e00-0000-7000-8000-000000000004',
	slug: 'basalt',
	language: 'ar',
	title: '',
	updatedAt: '2026-12-18T10:00:00Z',
	excerpt: []
};

async function openRedactedArticle(language: string, width = WIDTH): Promise<void> {
	const article = { ...createArticle(redactedDocument), language };
	await openPage(width, ArticlePage, {
		params: { slug: article.slug },
		data: { article, versions: null, media: {}, formulas: new Map() }
	});
}

function readCanvasPlaceholders(): HTMLElement[] {
	return [
		...query('.article-document .canvas').querySelectorAll<HTMLElement>('.redacted, .removed')
	];
}

beforeEach(signOutTestAccount);

afterEach(async () => {
	await closePage();
	await setLocale('en', { reload: false });
});

describe('placeholders inside content of another language', () => {
	it('carry the interface language inside right-to-left content', async () => {
		await openRedactedArticle('ar');

		expect(query('.article-document .canvas').getAttribute('lang')).toBe('ar');
		expect(query('.article-document .canvas').getAttribute('dir')).toBe('rtl');
		const placeholders = readCanvasPlaceholders();
		expect(placeholders).toHaveLength(3);
		for (const placeholder of placeholders) {
			expect(placeholder.getAttribute('lang')).toBe('en');
			expect(placeholder.getAttribute('dir')).toBe('ltr');
		}
	});

	it('carry the German interface language inside English content', async () => {
		await setLocale('de', { reload: false });
		await openRedactedArticle('en');

		const placeholders = readCanvasPlaceholders();
		expect(placeholders.map((placeholder) => placeholder.textContent.trim())).toEqual([
			'[entfernt]',
			'Inhalt entfernt',
			'[entfernt]'
		]);
		for (const placeholder of placeholders) {
			expect(placeholder.getAttribute('lang')).toBe('de');
			expect(placeholder.getAttribute('dir')).toBe('ltr');
		}
	});

	it('gives the table of contents entry the interface language', async () => {
		await openRedactedArticle('ar', CONTENTS_WIDTH);

		const link = page.getByRole('link', { name: 'Heading removed' });
		await expect.element(link).toBeVisible();
		expect(link.element().getAttribute('lang')).toBe('en');
		expect(link.element().getAttribute('dir')).toBe('ltr');
		const titleLink = page.getByRole('link', { name: 'Minerals' });
		expect(titleLink.element().getAttribute('lang')).toBe('ar');
	});
});

describe('headings that consist only of a redaction', () => {
	it('keeps the heading with its level and name', async () => {
		await openRedactedArticle('en');

		const heading = page.getByRole('heading', { level: 2, name: '[removed]' });
		await expect.element(heading).toBeVisible();
		expect(heading.element().id).toBe(REMOVED_HEADING_ID);
		expect(heading.element().textContent.trim()).toBe('[removed]');
	});

	it('names the table of contents entry in German', async () => {
		await setLocale('de', { reload: false });
		await openRedactedArticle('en', CONTENTS_WIDTH);

		await expect.element(page.getByRole('heading', { level: 2, name: '[entfernt]' })).toBeVisible();
		const link = page.getByRole('link', { name: 'Überschrift entfernt' });
		await expect.element(link).toBeVisible();
		expect(link.element().getAttribute('href')).toBe(`#${REMOVED_HEADING_ID}`);
	});
});

describe('placeholders carry no extra accessibility attributes', () => {
	it('adds no role or label to placeholders', async () => {
		await openRedactedArticle('en');

		for (const placeholder of readCanvasPlaceholders()) {
			expect(placeholder.hasAttribute('role')).toBe(false);
			expect(placeholder.hasAttribute('aria-label')).toBe(false);
			expect(placeholder.hasAttribute('title')).toBe(false);
			expect(placeholder.hasAttribute('aria-live')).toBe(false);
		}
	});
});

describe('links with a fallback title', () => {
	it('are named in the article list without a content language', async () => {
		await openPage(WIDTH, ArticleList, { articles: [entry] });

		const link = page.getByRole('link', { name: 'Untitled article' });
		await expect.element(link).toBeVisible();
		expect(link.element().hasAttribute('lang')).toBe(false);
		expect(link.element().getAttribute('dir') ?? '').toBe('');
	});

	it('are named in search results', async () => {
		await openPage(WIDTH, SearchResultList, { results: [hit] });

		await expect.element(page.getByRole('link', { name: 'Untitled article' })).toBeVisible();
		await expect
			.element(page.getByRole('heading', { level: 3, name: 'Untitled article' }))
			.toBeVisible();
	});

	it('are named in German', async () => {
		await setLocale('de', { reload: false });
		await openPage(WIDTH, ArticleList, { articles: [entry] });

		await expect.element(page.getByRole('link', { name: 'Artikel ohne Titel' })).toBeVisible();
	});
});
