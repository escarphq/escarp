// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { ArticleDocument, DocumentNode } from '#lib/features/documents/types.ts';
import redactionMarkers from '#lib/fixtures/documents/redaction-markers.json' with { type: 'json' };
import {
	closePage,
	createArticle,
	findNode,
	onEveryBreakpoint,
	openPage,
	query,
	signInTestAccount,
	VIEWPORTS
} from '#lib/testing/page-harness.ts';
import ArticlePage from '../../../routes/articles/[[language=content_language]]/[slug]/+page.svelte';

const FIRST_REDACTED = '0198f2c1-0000-7000-8000-000000000004';
const SECOND_REDACTED = '0198f2c1-0000-7000-8000-000000000013';
const GROUPED_REDACTED = '0198f2c1-0000-7000-8000-000000000016';
const REMOVED_HEADING = '0198f2c1-0000-7000-8000-000000000011';
const COMPACT_WIDTH = 480;
const SECRET = 'SECRET-removed-content';

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

async function openDocument(width: number, document: ArticleDocument): Promise<void> {
	const article = createArticle(document);
	await openPage(width, ArticlePage, {
		params: { slug: article.slug },
		data: { article, versions: null, media: {}, formulas: new Map() }
	});
}

function readText(selector: string): string {
	return query(selector).textContent?.replace(/\s+/g, ' ').trim() ?? '';
}

function countOccurrences(text: string, part: string): number {
	return text.split(part).length - 1;
}

function createPoisonedDocument(): ArticleDocument {
	const inline = { type: 'redaction', text: SECRET, title: SECRET, href: SECRET };
	const nodes: Record<string, DocumentNode> = {
		root: { type: 'article', children: ['title', 'node', 'unknown-node', 'text', 'facts'] },
		title: { type: 'heading', content: [{ type: 'text', text: 'Poisoned' }] },
		node: {
			type: 'redacted',
			children: ['hidden'],
			content: [{ type: 'text', text: SECRET }],
			text: SECRET,
			alt: SECRET,
			caption: [{ type: 'text', text: SECRET }],
			frames: onEveryBreakpoint({ x: 0, y: 0, width: 300, height: 40, z: 1 })
		},
		hidden: { type: 'heading', content: [{ type: 'text', text: SECRET }] },
		'unknown-node': { type: 'redacted-v2', text: SECRET, content: SECRET },
		text: {
			type: 'text',
			blocks: [
				{
					type: 'paragraph',
					id: 'paragraph',
					content: [
						inline,
						{ type: 'redaction2', text: SECRET },
						{ type: 'citation', id: 'citation', sources: ['source'] }
					]
				}
			]
		},
		facts: {
			type: 'facts',
			entries: [{ id: 'entry', label: [inline], value: [inline] }]
		}
	};
	return {
		schema: 1,
		root: 'root',
		nodes,
		sources: { source: { redacted: true, csl: { title: SECRET } } }
	};
}

beforeEach(signInTestAccount);

afterEach(closePage);

describe.each(VIEWPORTS)('redaction markers at $width pixels', ({ width }) => {
	it('renders every marker of the fixture without removed content', async () => {
		await openDocument(width, redactionMarkers as unknown as ArticleDocument);

		const article = query('.article-document .article');
		expect(article.querySelectorAll('.frame')).not.toHaveLength(0);
		expect(readText('.article-document .canvas')).toContain('Content removed');
		expect(countOccurrences(readText('.article-document .canvas'), 'Content removed')).toBe(3);
		expect(readText(`[data-node-id="${REMOVED_HEADING}"] h2`)).toBe('[removed]');
		expect(readText('.canvas li')).toBe('Dense and dark[removed]');
		expect(readText('.canvas dt')).toBe('Silica[removed]');
		expect(query('.article-document .canvas dd').textContent?.trim()).toBe('[removed]');
		expect(readText('figcaption')).toBe('An outcrop [removed]');
	});

	it('numbers the removed source by its first citation', async () => {
		await openDocument(width, redactionMarkers as unknown as ArticleDocument);

		const references = [...document.querySelectorAll('h2#references + ol li')].map((item) =>
			item.textContent?.replace(/\s+/g, ' ').trim()
		);
		expect(references).toHaveLength(2);
		expect(references[0]).toContain('Igneous Rocks');
		expect(references[1]).toBe('Source removed');
		const further = [...document.querySelectorAll('h2#further-reading + ul li')].map((item) =>
			item.textContent?.replace(/\s+/g, ' ').trim()
		);
		expect(further).toHaveLength(2);
		expect(further).toContain('Source removed');
		expect(query('a[href$="0198f2c1-0000-7000-8000-000000000901"]').textContent).toContain('[2]');
	});

	it('lists a heading that was removed completely in the table of contents', async () => {
		await openDocument(width, redactionMarkers as unknown as ArticleDocument);

		const entries = [...document.querySelectorAll('.contents a')].map((link) =>
			link.textContent?.replace(/\s+/g, ' ').trim()
		);
		expect(entries).toContain('Heading removed');
		expect(entries).toContain('Properties');
	});

	it('keeps placeholders inside their frames', async () => {
		await openDocument(width, redactionMarkers as unknown as ArticleDocument);

		for (const id of [FIRST_REDACTED, SECOND_REDACTED]) {
			const frame = findNode(id);
			expect(frame.classList.contains('frame')).toBe(true);
			expect(frame.querySelector('.redacted')?.textContent).toBe('Content removed');
			expect(frame.children).toHaveLength(1);
		}
		expect(findNode(GROUPED_REDACTED).textContent).toContain('Content removed');
	});

	it('shows placeholders in reader view', async () => {
		await openDocument(width, redactionMarkers as unknown as ArticleDocument);
		query('.article-document .designed');
		const toggle = document.querySelector<HTMLElement>('.reader-view-toggle');
		toggle?.click();
		await vi.waitFor(() =>
			expect(document.querySelector('.article-document .designed')).toBeNull()
		);

		expect(countOccurrences(readText('.article-document .canvas'), 'Content removed')).toBe(3);
	});

	it('never discloses content behind poisoned markers', async () => {
		await openDocument(width, createPoisonedDocument());

		expect(document.body.innerHTML).not.toContain('SECRET');
		expect(readText('h2#references + ol li')).toBe('Source removed');
		expect(readText('.article-document .canvas')).toContain('Content removed');
		expect(readText('.article-document .canvas')).toContain('[removed]');
	});
});

describe('redaction markers in flow', () => {
	it('shows placeholders at a compact width', async () => {
		await openDocument(COMPACT_WIDTH, redactionMarkers as unknown as ArticleDocument);

		const canvas = query('.article-document .canvas').getBoundingClientRect();
		expect(findNode(FIRST_REDACTED).textContent).toContain('Content removed');
		const block = query('.redacted').getBoundingClientRect();
		expect(block.width).toBeGreaterThan(0);
		expect(block.right).toBeLessThanOrEqual(canvas.right + 1);
	});
});
