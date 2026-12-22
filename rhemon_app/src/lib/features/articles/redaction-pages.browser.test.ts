// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page } from 'vitest/browser';
import type { ArticleDocument, DocumentNode } from '#lib/features/documents/types.ts';
import redactionMarkers from '#lib/fixtures/documents/redaction-markers.json' with { type: 'json' };
import ArticleDocumentView from '#lib/features/reader/ArticleDocument.svelte';
import type { PublicProfile } from '#lib/features/profiles/api.ts';
import { setLocale } from '#lib/paraglide/runtime.js';
import {
	ACCOUNT_NAME,
	closePage,
	createArticle,
	openPage,
	query,
	signOutTestAccount,
	VIEWPORTS
} from '#lib/testing/page-harness.ts';
import ProfilePage from '../../../routes/@[username]/+page.svelte';
import ArticlePage from '../../../routes/articles/[[language=content_language]]/[slug]/+page.svelte';
import RevisionPage from '../../../routes/articles/[[language=content_language]]/[slug]/revisions/[revision]/+page.svelte';
import type { PublishedArticle } from './api.ts';

const SECRET = 'SECRET-removed-content';
const REMOVED_AT = '2026-12-19T08:00:00Z';
const HEAD_REVISION_ID = '0198f2d0-0000-7000-8000-000000000099';
const MARKER_ROOT = '0198f2c1-0000-7000-8000-000000000001';
const BLOCK_PLACEHOLDER = 'Content removed';
const INLINE_PLACEHOLDER = '[removed]';
const SOURCE_PLACEHOLDER = 'Source removed';
const HEADING_PLACEHOLDER = 'Heading removed';
const NOTICE = 'Parts of this version were removed.';
const PLACEHOLDERS = [
	BLOCK_PLACEHOLDER,
	INLINE_PLACEHOLDER,
	SOURCE_PLACEHOLDER,
	HEADING_PLACEHOLDER
];

vi.mock('$app/env/public', () => ({
	RHEMON_TERMS_URL: undefined,
	RHEMON_PRIVACY_URL: undefined,
	RHEMON_LEGAL_NOTICE_URL: undefined,
	RHEMON_SOURCE_CODE_URL: undefined,
	RHEMON_STUDIO_ENABLED: true
}));
vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));
vi.mock('$app/navigation', () => ({
	goto: vi.fn(() => Promise.resolve()),
	invalidateAll: vi.fn(() => Promise.resolve()),
	afterNavigate: () => {},
	beforeNavigate: () => {},
	onNavigate: () => {}
}));

const markers = redactionMarkers as unknown as ArticleDocument;

function readText(element: Element): string {
	return (element.textContent ?? '').replaceAll(/\s+/g, ' ').trim();
}

function countOccurrences(text: string, part: string): number {
	return text.split(part).length - 1;
}

function createParagraph(id: string, ...content: object[]): DocumentNode {
	return { type: 'text', blocks: [{ id, type: 'paragraph', content }] };
}

function createFlowDocument(
	type: 'article' | 'profile',
	nodes: Record<string, DocumentNode>,
	children: string[],
	sources: ArticleDocument['sources'] = {}
): ArticleDocument {
	return {
		schema: 1,
		root: 'root',
		nodes: {
			root: { type, children: ['title', ...children] },
			title: { type: 'heading', content: [{ type: 'text', text: 'Subject' }] },
			...nodes
		},
		sources
	};
}

function createMarkedDocument(type: 'article' | 'profile' = 'article'): ArticleDocument {
	return createFlowDocument(
		type,
		{
			first: createParagraph('first-block', { type: 'text', text: 'First paragraph' }),
			gone: { type: 'redacted' },
			second: createParagraph(
				'second-block',
				{ type: 'text', text: 'Second paragraph ' },
				{ type: 'redaction' }
			)
		},
		['first', 'gone', 'second']
	);
}

function createMultipleRemovalsDocument(): ArticleDocument {
	const cite = (id: string, source: string) => ({ type: 'citation', id, sources: [source] });
	return createFlowDocument(
		'article',
		{
			first: { type: 'redacted' },
			second: { type: 'redacted' },
			third: { type: 'redacted' },
			prose: createParagraph(
				'prose-block',
				{ type: 'text', text: 'Alpha ' },
				{ type: 'redaction' },
				{ type: 'text', text: ' beta ' },
				{ type: 'redaction' },
				cite('cite-one', 'source-one'),
				{ type: 'text', text: ' gamma' },
				cite('cite-two', 'source-two'),
				cite('cite-three', 'source-three')
			)
		},
		['first', 'second', 'prose', 'third'],
		{
			'source-one': { redacted: true },
			'source-two': { csl: { id: 'source-two', type: 'book', title: 'A visible book' } },
			'source-three': { redacted: true }
		}
	);
}

function createPoisonedDocument(type: 'article' | 'profile' = 'article'): ArticleDocument {
	const inline = { type: 'redaction', text: SECRET, title: SECRET, href: SECRET };
	return createFlowDocument(
		type,
		{
			node: {
				type: 'redacted',
				children: ['hidden'],
				content: [{ type: 'text', text: SECRET }],
				text: SECRET,
				alt: SECRET,
				caption: [{ type: 'text', text: SECRET }]
			},
			hidden: { type: 'heading', content: [{ type: 'text', text: SECRET }] },
			unknown: { type: 'redacted-v2', text: SECRET, content: SECRET },
			prose: createParagraph(
				'poison-block',
				inline,
				{ type: 'redaction2', text: SECRET },
				{ type: 'citation', id: 'poison-citation', sources: ['source'] }
			),
			facts: {
				type: 'facts',
				entries: [{ id: 'entry', label: [inline], value: [inline] }]
			}
		},
		['node', 'unknown', 'prose', 'facts'],
		{ source: { redacted: true, csl: { title: SECRET } } }
	);
}

function createPublishedArticle(
	document: ArticleDocument,
	overrides: Partial<PublishedArticle> = {}
): PublishedArticle {
	const article = createArticle(document);
	return { ...article, ...overrides };
}

async function openArticle(
	width: number,
	document: ArticleDocument,
	overrides: Partial<PublishedArticle> = {},
	revisionOverrides: Partial<PublishedArticle['revision']> = {}
): Promise<void> {
	const article = createPublishedArticle(document, overrides);
	await openPage(width, ArticlePage, {
		params: { slug: article.slug },
		data: {
			article: { ...article, revision: { ...article.revision, ...revisionOverrides } },
			versions: null,
			media: {},
			formulas: new Map()
		}
	});
}

async function openRevision(
	width: number,
	document: ArticleDocument,
	revisionOverrides: Partial<PublishedArticle['revision']> = {}
): Promise<void> {
	const article = createPublishedArticle(document);
	await openPage(width, RevisionPage, {
		params: { slug: article.slug, revision: article.revision.id },
		data: {
			article: { ...article, revision: { ...article.revision, ...revisionOverrides } },
			media: {},
			formulas: new Map(),
			headRevisionId: HEAD_REVISION_ID
		}
	});
}

function createProfile(): PublicProfile {
	return {
		username: ACCOUNT_NAME,
		displayName: 'Ada',
		biography: 'Collects shapes.',
		defaultAvatarColor: 0,
		avatar: null,
		registeredAt: '2026-12-01T12:00:00Z',
		badges: []
	};
}

async function openProfile(width: number, document: ArticleDocument): Promise<void> {
	await openPage(width, ProfilePage, {
		params: { username: ACCOUNT_NAME },
		data: {
			profile: createProfile(),
			content: { status: 'published', document, language: 'en', licence: null },
			media: {},
			formulas: new Map()
		}
	});
}

function readCanvas(): string {
	return readText(query('.article-document .canvas'));
}

function listExpectedNodeOrder(document: ArticleDocument): string[] {
	const order: string[] = [];
	const visit = (id: string) => {
		order.push(id);
		const node = document.nodes[id] as { children?: string[] };
		for (const child of node.children ?? []) visit(child);
	};
	visit(document.root);
	return order;
}

function listRenderedNodeOrder(): string[] {
	return Array.from(
		document.querySelectorAll<HTMLElement>('.article-document .canvas [data-node-id]')
	).map((element) => element.dataset.nodeId ?? '');
}

function listMetaContents(): string {
	return Array.from(document.head.querySelectorAll('meta'))
		.map((meta) => meta.getAttribute('content') ?? '')
		.join(' ');
}

beforeEach(signOutTestAccount);

afterEach(async () => {
	await closePage();
	await setLocale('en', { reload: false });
	document.head.querySelectorAll('meta[name="robots"]').forEach((meta) => meta.remove());
});

describe('current article with removed parts', () => {
	it('shows placeholders inside the article and the notice outside of it', async () => {
		await openArticle(1000, createMarkedDocument(), {}, { redactedAt: REMOVED_AT });

		const canvas = readCanvas();
		expect(countOccurrences(canvas, BLOCK_PLACEHOLDER)).toBe(1);
		expect(countOccurrences(canvas, INLINE_PLACEHOLDER)).toBe(1);
		const notice = page.getByText(NOTICE).element();
		expect(query('.article-document').contains(notice)).toBe(false);
		expect(countOccurrences(document.body.textContent ?? '', NOTICE)).toBe(1);
	});

	it('leaves the text kind and the licence line unaffected', async () => {
		await openArticle(
			1000,
			createMarkedDocument(),
			{ textKind: 'essay' },
			{ redactedAt: REMOVED_AT, licence: { key: 'CC-BY-SA-4.0', termsVersion: '1' } }
		);

		expect(readText(query('.text-kind-label'))).toContain('Essay');
		expect(query('.article-document').contains(query('.text-kind-label'))).toBe(false);
		const licence = query('.article-footer .licence');
		expect(licence.textContent).toContain('CC BY-SA 4.0');
		expect(query('.article-document').contains(licence)).toBe(false);
		expect(page.getByText(NOTICE).element()).toBeInstanceOf(HTMLElement);
	});

	it('shows no notice when the head revision was not redacted', async () => {
		await openArticle(1000, createMarkedDocument());

		expect(document.body.textContent).not.toContain(NOTICE);
		expect(readCanvas()).toContain(BLOCK_PLACEHOLDER);
	});
});

describe('older revision with removed parts', () => {
	it('shows the notice, the removed summary and the placeholders', async () => {
		await openRevision(1000, createMarkedDocument(), {
			redactedAt: REMOVED_AT,
			summaryRedacted: true
		});

		const notice = query('.revision-notice');
		expect(readText(notice)).toContain(NOTICE);
		expect(readText(notice)).toContain('Summary removed');
		expect(query('.article-document').contains(notice)).toBe(false);
		expect(readCanvas()).toContain(BLOCK_PLACEHOLDER);
		expect(readCanvas()).toContain(INLINE_PLACEHOLDER);
	});

	it('does not invent an edit summary', async () => {
		await openRevision(1000, createMarkedDocument(), {
			redactedAt: REMOVED_AT,
			summaryRedacted: true,
			summary: ''
		});

		expect(readText(query('.revision-notice'))).not.toContain('Edit summary');
	});
});

describe('translations', () => {
	it('renders placeholders in the interface language inside a content-language canvas', async () => {
		await openArticle(
			1000,
			createMarkedDocument(),
			{
				language: 'de',
				slug: 'granit',
				translationSource: {
					articleId: '0198f2d0-0000-7000-8000-000000000011',
					revisionId: '0198f2d0-0000-7000-8000-000000000021',
					language: 'en',
					slug: 'granite',
					title: 'Granite',
					createdAt: '2026-12-01T12:00:00Z'
				}
			},
			{ redactedAt: REMOVED_AT }
		);

		const canvas = query('.article-document .canvas');
		expect(canvas.getAttribute('lang')).toBe('de');
		expect(readText(canvas)).toContain(BLOCK_PLACEHOLDER);
		expect(readText(canvas)).toContain(INLINE_PLACEHOLDER);
		const block = query('.redacted');
		const inline = query('.article-document .canvas span.removed');
		expect(block.closest('[lang]')?.getAttribute('lang')).toBe('en');
		expect(inline.closest('[lang]')?.getAttribute('lang')).toBe('en');
		expect(document.body.textContent).toContain(NOTICE);
	});
});

describe('multiple removals', () => {
	it('numbers references in citation order and marks removed sources', async () => {
		await openArticle(1000, createMultipleRemovalsDocument());

		const canvas = readCanvas();
		expect(countOccurrences(canvas, BLOCK_PLACEHOLDER)).toBe(3);
		expect(countOccurrences(canvas, INLINE_PLACEHOLDER)).toBe(2);
		const references = Array.from(document.querySelectorAll('h2#references + ol li')).map(readText);
		expect(references).toHaveLength(3);
		expect(references[0]).toBe(SOURCE_PLACEHOLDER);
		expect(references[1]).toContain('A visible book');
		expect(references[2]).toBe(SOURCE_PLACEHOLDER);
		const citations = Array.from(
			document.querySelectorAll('.article-document .canvas .citation a')
		).map(readText);
		expect(citations).toEqual(['[1]', '[2]', '[3]']);
	});
});

describe('non-disclosure', () => {
	it('keeps removed content out of the whole article page', async () => {
		await openArticle(
			1000,
			createPoisonedDocument(),
			{},
			{ redactedAt: REMOVED_AT, summaryRedacted: true }
		);

		expect(document.documentElement.outerHTML).not.toContain('SECRET');
		expect(listMetaContents()).not.toContain('SECRET');
		expect(document.title).not.toContain('SECRET');
		expect(readCanvas()).toContain(BLOCK_PLACEHOLDER);
		expect(readCanvas()).toContain(INLINE_PLACEHOLDER);
		expect(readText(query('h2#references + ol li'))).toBe(SOURCE_PLACEHOLDER);
	});

	it('keeps removed content out of the revision page', async () => {
		await openRevision(1000, createPoisonedDocument(), { redactedAt: REMOVED_AT });

		expect(document.documentElement.outerHTML).not.toContain('SECRET');
	});

	it('keeps removed content out of the profile page', async () => {
		await openProfile(1000, createPoisonedDocument('profile'));

		expect(document.documentElement.outerHTML).not.toContain('SECRET');
	});
});

describe.each(VIEWPORTS)('reading order at $width pixels', ({ width }) => {
	it('keeps the placeholders in tree order', async () => {
		await openArticle(width, markers);

		const expected = listExpectedNodeOrder(markers);
		const rendered = listRenderedNodeOrder();
		expect(rendered).toEqual(expected.filter((id) => rendered.includes(id)));
		for (const [id, node] of Object.entries(markers.nodes)) {
			if (node.type === 'redacted') expect(rendered).toContain(id);
		}
		expect(countOccurrences(readCanvas(), BLOCK_PLACEHOLDER)).toBe(3);
		expect(rendered.indexOf('0198f2c1-0000-7000-8000-000000000004')).toBeLessThan(
			rendered.indexOf('0198f2c1-0000-7000-8000-000000000013')
		);
		expect(listExpectedNodeOrder(markers)[0]).toBe(MARKER_ROOT);
	});

	it('keeps the placeholders in tree order in reader view', async () => {
		await openArticle(width, markers);
		await page.getByRole('button', { name: 'Reader view' }).click();
		await vi.waitFor(() =>
			expect(document.querySelector('.article-document .designed')).toBeNull()
		);

		const expected = listExpectedNodeOrder(markers);
		const rendered = listRenderedNodeOrder();
		expect(rendered).toEqual(expected.filter((id) => rendered.includes(id)));
		expect(countOccurrences(readCanvas(), BLOCK_PLACEHOLDER)).toBe(3);
		expect(countOccurrences(readCanvas(), INLINE_PLACEHOLDER)).toBeGreaterThanOrEqual(4);
	});
});

describe('reader view toggle', () => {
	it('is pressed after activation and keeps every placeholder', async () => {
		await openArticle(1280, markers);
		const toggle = page.getByRole('button', { name: 'Reader view' });

		await toggle.click();

		await vi.waitFor(() => expect(toggle.element().getAttribute('aria-pressed')).toBe('true'));
		expect(countOccurrences(readCanvas(), BLOCK_PLACEHOLDER)).toBe(3);
	});
});

describe('profile page', () => {
	it('renders the placeholders of a profile document', async () => {
		await openProfile(1000, createMarkedDocument('profile'));

		const canvas = readCanvas();
		expect(countOccurrences(canvas, BLOCK_PLACEHOLDER)).toBe(1);
		expect(countOccurrences(canvas, INLINE_PLACEHOLDER)).toBe(1);
	});
});

describe('German interface', () => {
	it('reads the placeholders and the notice in German', async () => {
		await setLocale('de', { reload: false });
		await openArticle(1280, markers, {}, { redactedAt: REMOVED_AT });

		const canvas = readCanvas();
		expect(countOccurrences(canvas, 'Inhalt entfernt')).toBe(3);
		expect(canvas).toContain('[entfernt]');
		expect(canvas).not.toContain(BLOCK_PLACEHOLDER);
		expect(canvas).not.toContain(INLINE_PLACEHOLDER);
		const references = Array.from(document.querySelectorAll('h2#references + ol li')).map(readText);
		expect(references).toContain('Quelle entfernt');
		const entries = Array.from(document.querySelectorAll('.contents a')).map(readText);
		expect(entries).toContain('Überschrift entfernt');
		expect(document.body.textContent).toContain('Teile dieser Version wurden entfernt.');
		expect(document.body.textContent).not.toContain(NOTICE);
	});

	it('names an article without a title in German', async () => {
		await setLocale('de', { reload: false });
		await openArticle(1000, createMarkedDocument(), { title: '', titleRedacted: true });

		expect(document.title).toContain('Artikel ohne Titel');
	});
});

describe('articles without a title', () => {
	it('shows the fallback title and asks search engines to skip the page', async () => {
		await openArticle(1000, createMarkedDocument(), { title: '', titleRedacted: true });

		expect(document.title).toContain('Untitled article');
		expect(document.head.querySelector('meta[name="robots"]')?.getAttribute('content')).toBe(
			'noindex'
		);
	});

	it('keeps a normal article indexable', async () => {
		await openArticle(1000, createMarkedDocument());

		expect(document.title).toContain('Overhanging shapes');
		expect(document.head.querySelector('meta[name="robots"]')).toBeNull();
	});
});

describe('documents without removals', () => {
	const fixtures = import.meta.glob<ArticleDocument>(
		[
			'/src/lib/fixtures/documents/*.json',
			'!/src/lib/fixtures/documents/*.contract.json',
			'!/src/lib/fixtures/documents/redaction-*.json'
		],
		{ eager: true, import: 'default' }
	);
	const cases = Object.entries(fixtures).map(([path, fixture]) => ({
		name: path.split('/').pop() ?? path,
		document: fixture
	}));

	it('finds the fixtures', () => {
		expect(cases.length).toBeGreaterThanOrEqual(5);
	});

	it.each(cases)('shows no placeholder for $name', async ({ document: fixture }) => {
		await openPage(1280, ArticleDocumentView, {
			document: fixture,
			language: 'en',
			resolveMedia: () => undefined
		});

		const text = readCanvas();
		for (const placeholder of PLACEHOLDERS) expect(text).not.toContain(placeholder);
		expect(document.body.textContent).not.toContain(HEADING_PLACEHOLDER);
		expect(document.body.textContent).not.toContain(SOURCE_PLACEHOLDER);
	});
});
