// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page, userEvent } from 'vitest/browser';
import type { ArticleDocument, Frame } from '#lib/features/documents/types.ts';
import {
	captureElement,
	closePage,
	createArticle,
	createShape,
	findNode,
	listBlockedControls,
	listPixelDifferences,
	listVisibleControls,
	onEveryBreakpoint,
	openPage,
	query,
	receivesPointerAtCenter,
	signInTestAccount,
	VIEWPORTS
} from '#lib/testing/page-harness.ts';
import ArticlePage from '../../../routes/articles/[[language=content_language]]/[slug]/+page.svelte';

const CANVAS_SIZE = 1000;

const OVERHANGING: Frame = { x: 0, y: -1500, width: 1000, height: 1800, z: 5 };
const ROTATED: Frame = { ...OVERHANGING, rotation: 20 };
const TURNED: Frame = {
	x: -1500,
	y: 0,
	width: 4000,
	height: 1000,
	z: 5,
	rotation: 90
};
const LOWER: Frame = { x: 100, y: 500, width: 400, height: 300, z: 1 };
const UPPER: Frame = { x: 300, y: 600, width: 400, height: 300, z: 2 };

const ROOT = '0198f2d0-0000-7000-8000-000000000001';
const HEADING = '0198f2d0-0000-7000-8000-000000000002';
const OVERHANGING_SHAPE = '0198f2d0-0000-7000-8000-000000000003';
const UPPER_SHAPE = '0198f2d0-0000-7000-8000-000000000004';
const LOWER_SHAPE = '0198f2d0-0000-7000-8000-000000000005';

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

function createDocument(overhanging: Frame): ArticleDocument {
	return {
		schema: 1,
		root: ROOT,
		nodes: {
			[ROOT]: {
				type: 'article',
				children: [HEADING, OVERHANGING_SHAPE, UPPER_SHAPE, LOWER_SHAPE],
				layouts: onEveryBreakpoint({ mode: 'free', width: CANVAS_SIZE, height: CANVAS_SIZE })
			},
			[HEADING]: {
				type: 'heading',
				content: [{ type: 'text', text: 'Overhanging shapes' }],
				frames: onEveryBreakpoint({ x: 0, y: 350, width: 900, height: 100, z: 3 })
			},
			[OVERHANGING_SHAPE]: createShape('#c2410c', overhanging),
			[UPPER_SHAPE]: createShape('#006697', UPPER),
			[LOWER_SHAPE]: createShape('#4d7c0f', LOWER)
		},
		sources: {}
	};
}

async function openUnboundedArticle(width: number, overhanging: Frame): Promise<void> {
	const article = createArticle(createDocument(overhanging));
	await openPage(width, ArticlePage, {
		params: { slug: article.slug },
		data: { article, versions: null, media: {}, formulas: new Map() }
	});
	query('.article-document .document-layout').style.overflow = 'visible';
	query('.article-document .canvas').style.clipPath = 'none';
}

beforeEach(signInTestAccount);

afterEach(closePage);

describe.each(VIEWPORTS)('site header above a $breakpoint article', ({ width }) => {
	it.each([
		['upright', OVERHANGING],
		['rotated', ROTATED]
	])('stays visible and clickable with an overhanging %s shape', async (_, frame) => {
		await openUnboundedArticle(width, frame);
		const header = query('.site-header');
		const shape = findNode(OVERHANGING_SHAPE);

		expect(shape.getBoundingClientRect().top).toBeLessThan(0);
		expect(listVisibleControls(header).length).toBeGreaterThan(1);
		expect(listBlockedControls(header)).toEqual([]);

		const covered = await captureElement(header);
		shape.style.visibility = 'hidden';
		const uncovered = await captureElement(header);
		expect(listPixelDifferences(covered, uncovered)).toEqual([]);
	});

	it('keeps overlaps of the article', async () => {
		await openUnboundedArticle(width, OVERHANGING);
		const upper = findNode(UPPER_SHAPE).getBoundingClientRect();
		const lower = findNode(LOWER_SHAPE).getBoundingClientRect();

		const overlap = document.elementFromPoint(
			(upper.left + lower.right) / 2,
			(upper.top + lower.bottom) / 2
		);

		expect(findNode(UPPER_SHAPE).contains(overlap)).toBe(true);
	});

	it('shows the focused skip link above the header', async () => {
		await openUnboundedArticle(width, OVERHANGING);

		await userEvent.keyboard('{Tab}');

		const skipLink = query('.skip-link');
		expect(document.activeElement).toBe(skipLink);
		expect(receivesPointerAtCenter(skipLink)).toBe(true);
	});
});

describe('account menu', () => {
	it('opens above an overhanging shape', async () => {
		await openUnboundedArticle(1280, OVERHANGING);

		await page.elementLocator(query('.account-menu .trigger')).click();

		const menu = query('[role="menu"]');
		await vi.waitFor(() => expect(listVisibleControls(menu)).toHaveLength(5));
		expect(listBlockedControls(menu)).toEqual([]);
	});
});

describe.each(VIEWPORTS)('language menu below a $breakpoint article', ({ width }) => {
	it('opens above a shape that reaches into the footer', async () => {
		await openUnboundedArticle(width, TURNED);
		findNode(OVERHANGING_SHAPE).style.translate = '0 100vh';

		await page.elementLocator(query('.language-menu .trigger')).click();

		const menu = query('.language-menu [role="menu"]');
		const shape = findNode(OVERHANGING_SHAPE).getBoundingClientRect();
		expect(shape.bottom).toBeGreaterThan(menu.getBoundingClientRect().bottom);
		expect(menu.querySelectorAll('[role="menuitemradio"]').length).toBeGreaterThan(1);
		expect(listBlockedControls(menu)).toEqual([]);
	});
});
