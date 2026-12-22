// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { ArticleDocument, DocumentNode, Frame } from '#lib/features/documents/types.ts';
import tiltedStrata from '#lib/fixtures/documents/tilted-strata.json' with { type: 'json' };
import contract from '#lib/fixtures/documents/tilted-strata.contract.json' with { type: 'json' };
import {
	closePage,
	createArticle,
	createShape,
	findNode,
	onEveryBreakpoint,
	openPage,
	query,
	signInTestAccount,
	VIEWPORTS
} from '#lib/testing/page-harness.ts';
import ArticlePage from '../../../routes/articles/[[language=content_language]]/[slug]/+page.svelte';

const ROOT = '0198f2d0-0000-7000-8000-000000000001';
const HEADING = '0198f2d0-0000-7000-8000-000000000002';
const ELEMENT = '0198f2d0-0000-7000-8000-000000000003';
const PARAGRAPH = '0198f2d0-0000-7000-8000-000000000004';
const CANVAS_WIDTH = 1000;
const STORED_HEIGHT = 200;
const BOTTOM_PADDING = 50;
const ROUNDING = 1;

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

function createDocument(element: DocumentNode): ArticleDocument {
	return {
		schema: 1,
		root: ROOT,
		nodes: {
			[ROOT]: {
				type: 'article',
				children: [HEADING, ELEMENT],
				layouts: onEveryBreakpoint({
					mode: 'free',
					width: CANVAS_WIDTH,
					height: STORED_HEIGHT,
					paddingBottom: BOTTOM_PADDING
				})
			},
			[HEADING]: {
				type: 'heading',
				content: [{ type: 'text', text: 'Heights' }],
				frames: onEveryBreakpoint({ x: 0, y: 0, width: 400, height: 40, z: 0 })
			},
			[ELEMENT]: element
		},
		sources: {}
	};
}

function createText(frame: Frame): DocumentNode {
	return {
		type: 'text',
		blocks: [
			{
				id: PARAGRAPH,
				type: 'paragraph',
				content: [{ type: 'text', text: 'Layers of sand and clay. '.repeat(40) }]
			}
		],
		frames: onEveryBreakpoint(frame)
	};
}

async function openDocument(width: number, document: ArticleDocument): Promise<void> {
	const article = createArticle(document);
	await openPage(width, ArticlePage, {
		params: { slug: article.slug },
		data: { article, versions: null, media: {}, formulas: new Map() }
	});
}

function measureCanvas(): { top: number; bottom: number; unit: number; height: number } {
	const { top, bottom, width, height } = query('.article-document .canvas').getBoundingClientRect();
	return { top, bottom, unit: width / CANVAS_WIDTH, height };
}

function expectPageToEndWithTheFooter(): void {
	const footer = query('.site-footer').getBoundingClientRect();
	const { scrollHeight } = document.documentElement;
	expect(scrollHeight - (footer.bottom + window.scrollY)).toBeLessThanOrEqual(ROUNDING);
}

beforeEach(signInTestAccount);

afterEach(closePage);

describe.each(VIEWPORTS)('canvas height at $width pixels', ({ breakpoint, width }) => {
	it('contains turned elements and groups', async () => {
		const strata = tiltedStrata as unknown as ArticleDocument;
		await openDocument(width, strata);

		const heights: Record<string, Partial<Record<string, number>>> = contract.canvasHeights;
		const expected = heights[strata.root][breakpoint];
		const canvas = query('.article-document .canvas').getBoundingClientRect();
		if (expected !== undefined) {
			expect(canvas.height).toBeCloseTo((expected * canvas.width) / 1200, 0);
		}
		for (const element of document.querySelectorAll('.canvas .frame')) {
			expect(element.getBoundingClientRect().bottom).toBeLessThanOrEqual(canvas.bottom + ROUNDING);
		}
		expectPageToEndWithTheFooter();
	});

	it('ends below the visible bottom of an element turned on its side', async () => {
		const frame = { x: 100, y: 300, width: 40, height: 600, rotation: 90, z: 1 };
		await openDocument(width, createDocument(createShape('#112233', frame)));

		const { bottom, unit, height } = measureCanvas();
		const element = findNode(ELEMENT).getBoundingClientRect();

		expect(height).toBeCloseTo((620 + BOTTOM_PADDING) * unit, 0);
		expect(bottom - element.bottom).toBeCloseTo(BOTTOM_PADDING * unit, 0);
		expectPageToEndWithTheFooter();
	});

	it('ends flush with an element over the full width', async () => {
		const frame = { x: 0, y: 300, width: CANVAS_WIDTH, height: 600, z: 1 };
		await openDocument(width, createDocument(createShape('#112233', frame)));

		const { bottom } = measureCanvas();

		expect(bottom).toBeCloseTo(findNode(ELEMENT).getBoundingClientRect().bottom, 0);
	});

	it('keeps the space below text that outgrows its frame', async () => {
		await openDocument(
			width,
			createDocument(createText({ x: 0, y: 100, width: 400, height: 40, z: 1 }))
		);

		const { bottom, unit } = measureCanvas();
		const text = findNode(ELEMENT).getBoundingClientRect();

		expect(text.height).toBeGreaterThan(STORED_HEIGHT * unit);
		expect(bottom - text.bottom).toBeCloseTo(BOTTOM_PADDING * unit, 0);
	});

	it('contains turned text that outgrows its frame', async () => {
		await openDocument(
			width,
			createDocument(createText({ x: 100, y: 150, width: 900, height: 20, rotation: 80, z: 1 }))
		);

		const { bottom } = measureCanvas();
		expect(findNode(ELEMENT).offsetHeight).toBeGreaterThan(20);
		expect(findNode(ELEMENT).getBoundingClientRect().bottom).toBeLessThanOrEqual(bottom + ROUNDING);

		expectPageToEndWithTheFooter();
	});
});
