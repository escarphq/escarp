// SPDX-License-Identifier: AGPL-3.0-only

import { createRawSnippet, mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page, userEvent } from 'vitest/browser';
import type { PublishedArticle } from '#lib/features/articles/api.ts';
import type { ArticleDocument, Breakpoint, Frame, Frames } from '#lib/features/documents/types.ts';
import ArticlePage from '../../../routes/articles/[slug]/+page.svelte';
import RootLayout from '../../../routes/+layout.svelte';

const VIEWPORTS: { breakpoint: Breakpoint; width: number }[] = [
	{ breakpoint: 'compact', width: 320 },
	{ breakpoint: 'medium', width: 800 },
	{ breakpoint: 'wide', width: 1280 }
];
const VIEWPORT_HEIGHT = 1600;
const CANVAS_SIZE = 1000;
const RASTER_TOLERANCE = 2;
const REVISION_ID = '0198f2d0-0000-7000-8000-000000000020';

const OVERHANGING: Frame = { x: 0, y: -1500, width: 1000, height: 1800, z: 5 };
const ROTATED: Frame = { ...OVERHANGING, rotation: 20 };
const LOWER: Frame = { x: 100, y: 500, width: 400, height: 300, z: 1 };
const UPPER: Frame = { x: 300, y: 600, width: 400, height: 300, z: 2 };

const ROOT = '0198f2d0-0000-7000-8000-000000000001';
const HEADING = '0198f2d0-0000-7000-8000-000000000002';
const OVERHANGING_SHAPE = '0198f2d0-0000-7000-8000-000000000003';
const UPPER_SHAPE = '0198f2d0-0000-7000-8000-000000000004';
const LOWER_SHAPE = '0198f2d0-0000-7000-8000-000000000005';

vi.mock('$app/state', async (importOriginal) => ({
	...(await importOriginal<typeof import('$app/state')>()),
	page: {
		data: {},
		error: null,
		form: null,
		params: { slug: 'overhanging-shapes' },
		route: { id: '/articles/[slug]' },
		state: {},
		status: 200,
		url: new URL('https://rhemon.example/articles/overhanging-shapes')
	}
}));

let mounted: Record<string, unknown> | undefined;

function onEveryBreakpoint<Value>(value: Value): Record<Breakpoint, Value> {
	return { compact: value, medium: value, wide: value };
}

function createDocument(overhanging: Frame): ArticleDocument {
	const shape = (fill: string, frame: Frame) => ({
		type: 'shape' as const,
		shape: 'rectangle' as const,
		fill,
		frames: onEveryBreakpoint(frame) satisfies Frames
	});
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
			[OVERHANGING_SHAPE]: shape('#c2410c', overhanging),
			[UPPER_SHAPE]: shape('#006697', UPPER),
			[LOWER_SHAPE]: shape('#4d7c0f', LOWER)
		},
		sources: {}
	};
}

async function openArticle(width: number, overhanging: Frame): Promise<void> {
	await page.viewport(width, VIEWPORT_HEIGHT);
	const article: PublishedArticle = {
		id: '0198f2d0-0000-7000-8000-000000000010',
		slug: 'overhanging-shapes',
		title: 'Overhanging shapes',
		revision: {
			id: REVISION_ID,
			parentId: null,
			author: null,
			summary: '',
			createdAt: '2026-12-01T12:00:00Z'
		},
		document: createDocument(overhanging)
	};
	const children = createRawSnippet(() => ({
		render: () => '<div></div>',
		setup: (element) => {
			const articlePage = mount(ArticlePage, {
				target: element,
				props: { params: { slug: article.slug }, data: { article, media: {} } }
			});
			return () => void unmount(articlePage);
		}
	}));
	mounted = mount(RootLayout, {
		target: document.body,
		props: { params: {}, data: {}, children }
	});
	await vi.waitFor(() => query('.account-menu'));
	await document.fonts.ready;
}

function query(selector: string): HTMLElement {
	const element = document.querySelector<HTMLElement>(selector);
	if (!element) throw new Error(`${selector} is missing`);
	return element;
}

function shapeOf(nodeId: string): HTMLElement {
	return query(`[data-node-id="${nodeId}"]`);
}

function listVisibleControls(container: HTMLElement): HTMLElement[] {
	return Array.from(
		container.querySelectorAll<HTMLElement>('a[href], button, input, [role="menuitem"]')
	).filter((control) => control.checkVisibility() && control.getBoundingClientRect().width > 0);
}

function receivesPointerAtCenter(element: HTMLElement): boolean {
	const { left, top, width, height } = element.getBoundingClientRect();
	const hit = document.elementFromPoint(left + width / 2, top + height / 2);
	return element.contains(hit);
}

function describeControl(control: HTMLElement): string {
	return control.getAttribute('aria-label') ?? control.textContent.trim();
}

function listBlockedControls(container: HTMLElement): string[] {
	return listVisibleControls(container)
		.filter((control) => !receivesPointerAtCenter(control))
		.map(describeControl);
}

async function captureHeaderPixels(): Promise<Uint8ClampedArray> {
	const screenshot = await page.screenshot({
		element: query('.site-header'),
		animations: 'disabled',
		save: false
	});
	const image = new Image();
	image.src = `data:image/png;base64,${screenshot}`;
	await image.decode();
	const context = new OffscreenCanvas(image.width, image.height).getContext('2d');
	if (!context) throw new Error('The screenshot could not be decoded');
	context.drawImage(image, 0, 0);
	return context.getImageData(0, 0, image.width, image.height).data;
}

function findLargestDifference(first: Uint8ClampedArray, second: Uint8ClampedArray): number {
	expect(first).toHaveLength(second.length);
	return first.reduce(
		(largest, value, index) => Math.max(largest, Math.abs(value - second[index])),
		0
	);
}

beforeEach(() => {
	vi.stubGlobal('fetch', () =>
		Promise.resolve(
			Response.json({
				account: {
					id: '0198f2d0-0000-7000-8000-000000000030',
					username: 'ada',
					display_name: 'Ada'
				}
			})
		)
	);
});

afterEach(async () => {
	if (mounted) await unmount(mounted);
	mounted = undefined;
	vi.unstubAllGlobals();
});

describe.each(VIEWPORTS)('site header above a $breakpoint article', ({ width }) => {
	it.each([
		['upright', OVERHANGING],
		['rotated', ROTATED]
	])('stays visible and clickable with an overhanging %s shape', async (_, frame) => {
		await openArticle(width, frame);
		const header = query('.site-header');
		const shape = shapeOf(OVERHANGING_SHAPE);

		expect(shape.getBoundingClientRect().top).toBeLessThan(0);
		expect(listVisibleControls(header).length).toBeGreaterThan(1);
		expect(listBlockedControls(header)).toEqual([]);

		const covered = await captureHeaderPixels();
		shape.style.visibility = 'hidden';
		const uncovered = await captureHeaderPixels();
		expect(findLargestDifference(covered, uncovered)).toBeLessThanOrEqual(RASTER_TOLERANCE);
	});

	it('keeps overlaps and overhangs of the article', async () => {
		await openArticle(width, OVERHANGING);
		const header = query('.site-header').getBoundingClientRect();
		const upper = shapeOf(UPPER_SHAPE).getBoundingClientRect();
		const lower = shapeOf(LOWER_SHAPE).getBoundingClientRect();
		const canvas = query('.article-document .canvas').getBoundingClientRect();

		const overlap = document.elementFromPoint(
			(upper.left + lower.right) / 2,
			(upper.top + lower.bottom) / 2
		);
		const overhang = document.elementFromPoint(canvas.left + canvas.width / 2, header.bottom + 2);

		expect(shapeOf(UPPER_SHAPE).contains(overlap)).toBe(true);
		expect(shapeOf(OVERHANGING_SHAPE).contains(overhang)).toBe(true);
	});

	it('shows the focused skip link above the header', async () => {
		await openArticle(width, OVERHANGING);

		await userEvent.keyboard('{Tab}');

		const skipLink = query('.skip-link');
		expect(document.activeElement).toBe(skipLink);
		expect(receivesPointerAtCenter(skipLink)).toBe(true);
	});
});

describe('account menu', () => {
	it('opens above an overhanging shape', async () => {
		await openArticle(1280, OVERHANGING);

		await page.elementLocator(query('.account-menu .trigger')).click();

		const menu = query('[role="menu"]');
		expect(listVisibleControls(menu)).toHaveLength(3);
		expect(listBlockedControls(menu)).toEqual([]);
	});
});
