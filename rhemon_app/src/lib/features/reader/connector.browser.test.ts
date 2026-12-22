// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page } from 'vitest/browser';
import type {
	ArticleDocument,
	ConnectorNode,
	DocumentNode
} from '#lib/features/documents/types.ts';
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
const SOURCE = '0198f2d0-0000-7000-8000-000000000003';
const TARGET = '0198f2d0-0000-7000-8000-000000000004';
const CONNECTOR = '0198f2d0-0000-7000-8000-000000000005';
const CANVAS_WIDTH = 1000;
const CANVAS_HEIGHT = 600;
const DESCRIPTION = 'Rain feeds the river';

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

function createConnector(change: Partial<ConnectorNode> = {}): ConnectorNode {
	return {
		type: 'connector',
		from: { node: SOURCE, side: 'bottom' },
		to: { node: TARGET, side: 'bottom' },
		route: 'elbow',
		stroke: { color: '#1c1917', width: 4 },
		end: 'arrow',
		z: 3,
		...change
	};
}

function createDocument(connector: ConnectorNode, free = true): ArticleDocument {
	const place = (node: DocumentNode): DocumentNode =>
		free ? node : { ...node, frames: undefined };
	const root: DocumentNode = {
		type: 'article',
		children: [HEADING, SOURCE, TARGET, CONNECTOR]
	};
	if (free) {
		root.layouts = onEveryBreakpoint({ mode: 'free', width: CANVAS_WIDTH, height: CANVAS_HEIGHT });
	}
	return {
		schema: 1,
		root: ROOT,
		nodes: {
			[ROOT]: root,
			[HEADING]: place({
				type: 'heading',
				content: [{ type: 'text', text: 'Water cycle' }],
				frames: onEveryBreakpoint({ x: 0, y: 0, width: 400, height: 40, z: 0 })
			}),
			[SOURCE]: place(createShape('#93c5fd', { x: 100, y: 440, width: 200, height: 150, z: 1 })),
			[TARGET]: place(createShape('#fca5a5', { x: 600, y: 440, width: 200, height: 150, z: 2 })),
			[CONNECTOR]: connector
		},
		sources: {}
	};
}

async function openDocument(width: number, document: ArticleDocument): Promise<void> {
	const article = createArticle(document);
	await openPage(width, ArticlePage, {
		params: { slug: article.slug },
		data: { article, versions: null, media: {}, formulas: new Map() }
	});
}

function measureLineGeometry(path: SVGPathElement): DOMRect {
	const box = path.getBBox();
	const toScreen = path.getScreenCTM() ?? new DOMMatrix();
	const start = new DOMPoint(box.x, box.y).matrixTransform(toScreen);
	const end = new DOMPoint(box.x + box.width, box.y + box.height).matrixTransform(toScreen);
	return new DOMRect(start.x, start.y, end.x - start.x, end.y - start.y);
}

function listDrawnLines(): SVGPathElement[] {
	return [...document.querySelectorAll<SVGPathElement>('.frame-connector svg path')].filter(
		(path) => path.getBoundingClientRect().width > 0
	);
}

beforeEach(signInTestAccount);

afterEach(closePage);

describe.each(VIEWPORTS)('connectors at $width pixels', ({ width }) => {
	it('join both elements below the canvas edge without making the canvas taller', async () => {
		await openDocument(width, createDocument(createConnector()));

		const canvas = query('.article-document .canvas').getBoundingClientRect();
		const unit = canvas.width / CANVAS_WIDTH;
		const source = findNode(SOURCE).getBoundingClientRect();
		const target = findNode(TARGET).getBoundingClientRect();
		const [line] = listDrawnLines().map(measureLineGeometry);

		expect(canvas.height).toBeCloseTo(CANVAS_HEIGHT * unit, 0);
		expect(line.left).toBeCloseTo(source.left + source.width / 2, 0);
		expect(line.right).toBeCloseTo(target.left + target.width / 2, 0);
		expect(line.top).toBeCloseTo(source.bottom, 0);
		expect(line.bottom).toBeGreaterThan(canvas.bottom);
		expect(getComputedStyle(query('.frame-connector')).pointerEvents).toBe('none');
		expect(query('.frame-connector').getAttribute('aria-hidden')).toBe('true');
	});

	it('leave only their description in reader view', async () => {
		await openDocument(width, createDocument(createConnector({ alt: DESCRIPTION })));

		const image = page.getByRole('img', { name: DESCRIPTION });
		const text = page.getByText(DESCRIPTION, { exact: true });
		await expect.element(image).toBeVisible();
		expect(text.element().checkVisibility()).toBe(false);

		await page.getByRole('button', { name: 'Reader view' }).click();
		await expect.element(image).not.toBeInTheDocument();
		expect(text.element().checkVisibility()).toBe(true);
		expect(text.element().classList).toContain('visually-hidden');
	});
});

describe('connectors in the reading flow', () => {
	it('draw nothing and keep the description for screen readers', async () => {
		await openDocument(1280, createDocument(createConnector({ alt: DESCRIPTION }), false));
		expect(document.querySelector('.frame-connector')).toBeNull();
		await expect.element(page.getByText(DESCRIPTION, { exact: true })).toBeInTheDocument();
	});
});
