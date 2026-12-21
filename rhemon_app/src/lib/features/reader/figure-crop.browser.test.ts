// SPDX-License-Identifier: AGPL-3.0-only

import { mount, unmount } from 'svelte';
import { page } from 'vitest/browser';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { ArticleDocument, DocumentNode } from '#lib/features/documents/types.ts';
import { onEveryBreakpoint, query } from '#lib/testing/page-harness.ts';
import ArticleDocumentView from './ArticleDocument.svelte';
import type { ResolvedMedia } from './media.ts';

const ROOT = '0198f2d0-0000-7000-8000-000000000001';
const HEADING = '0198f2d0-0000-7000-8000-000000000002';
const FIGURE = '0198f2d0-0000-7000-8000-000000000003';
const MEDIA = '0198f2d0-0000-7000-8000-000000000004';
const ARTICLE_WIDTH = 1100;
const IMAGE_WIDTH = 400;
const IMAGE_HEIGHT = 200;
const FRAME = { x: 100, y: 100, width: 300, height: 300, z: 0 };
const CANVAS_UNIT = 1.1;
const PIXEL_TOLERANCE = 1.5;

const IMAGE_SOURCE =
	'data:image/svg+xml,' +
	encodeURIComponent(
		`<svg xmlns="http://www.w3.org/2000/svg" width="${IMAGE_WIDTH}" height="${IMAGE_HEIGHT}">` +
			'<rect width="200" height="200" fill="#ff0000"/><rect x="200" width="200" height="200" fill="#0000ff"/></svg>'
	);

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

const media: ResolvedMedia = { src: IMAGE_SOURCE, width: IMAGE_WIDTH, height: IMAGE_HEIGHT };

let mounted: ReturnType<typeof mount> | undefined;

function createDocument(figure: Partial<DocumentNode>, free: boolean): ArticleDocument {
	return {
		schema: 1,
		root: ROOT,
		nodes: {
			[ROOT]: {
				type: 'article',
				children: [HEADING, FIGURE],
				...(free ? { layouts: onEveryBreakpoint({ mode: 'free', width: 1000, height: 600 }) } : {})
			},
			[HEADING]: {
				type: 'heading',
				content: [{ type: 'text', text: 'Crops' }],
				...(free ? { frames: onEveryBreakpoint({ x: 0, y: 0, width: 400, height: 40, z: 0 }) } : {})
			},
			[FIGURE]: {
				type: 'figure',
				media: MEDIA,
				alt: 'Two squares',
				...(free ? { frames: onEveryBreakpoint(FRAME) } : {}),
				...figure
			}
		},
		sources: {}
	};
}

async function show(figure: Partial<DocumentNode>, free: boolean): Promise<void> {
	await page.viewport(ARTICLE_WIDTH, 900);
	const target = document.body.appendChild(document.createElement('div'));
	target.style.inlineSize = `${ARTICLE_WIDTH}px`;
	mounted = mount(ArticleDocumentView, {
		target,
		props: { document: createDocument(figure, free), resolveMedia: () => media }
	});
	await vi.waitFor(() => {
		const image = query('img') as HTMLImageElement;
		if (!image.complete) throw new Error('The image is loading');
	});
}

function readBoxes() {
	const image = query('img').getBoundingClientRect();
	const frame = query(`[data-node-id="${FIGURE}"]`);
	const box = frame.querySelector('.image-box')?.getBoundingClientRect() ?? image;
	return { image, box };
}

beforeEach(() => {
	document.body.replaceChildren();
});

afterEach(async () => {
	if (mounted) await unmount(mounted);
	mounted = undefined;
});

describe('cropped figures', () => {
	it('keeps the markup of an uncropped figure', async () => {
		await show({}, false);

		expect(query(`[data-node-id="${FIGURE}"]`).querySelector('.image-box')).toBeNull();
		expect(query('img').classList.contains('cropped-image')).toBe(false);
	});

	it('takes the aspect ratio of the crop and shows only the cropped region in the flow', async () => {
		await show({ crop: { x: 0.5, y: 0, width: 0.5, height: 1 } }, false);

		const { image, box } = readBoxes();
		expect(box.width / box.height).toBeCloseTo(1, 1);
		expect(image.width).toBeCloseTo(box.width * 2, 0);
		expect(image.left - box.left).toBeCloseTo(-box.width, 0);
		expect(image.top).toBeCloseTo(box.top, 0);
		expect(query('img').getAttribute('sizes')).toBeNull();
	});

	it('fills the frame and covers it with the crop', async () => {
		await show({ crop: { x: 0, y: 0, width: 0.5, height: 1 } }, true);

		const { image, box } = readBoxes();
		expect(box.width).toBeCloseTo(FRAME.width * CANVAS_UNIT, 0);
		expect(image.height).toBeGreaterThanOrEqual(box.height - PIXEL_TOLERANCE);
		expect(image.width / image.height).toBeCloseTo(IMAGE_WIDTH / IMAGE_HEIGHT, 2);
		expect(image.left).toBeLessThanOrEqual(box.left + PIXEL_TOLERANCE);
		expect(image.right).toBeGreaterThanOrEqual(box.right - PIXEL_TOLERANCE);
	});

	it('shows the whole image inside the frame when it is contained', async () => {
		await show({ fit: 'contain' }, true);

		const { image, box } = readBoxes();
		expect(image.width).toBeCloseTo(box.width, 0);
		expect(image.height).toBeCloseTo(box.width / 2, 0);
		expect(image.top - box.top).toBeCloseTo((box.height - image.height) / 2, 0);
	});

	it('hides the rest of the image when a cropped region is contained', async () => {
		await show({ crop: { x: 0.25, y: 0, width: 0.25, height: 1 }, fit: 'contain' }, true);

		const { image, box } = readBoxes();
		expect(image.width).toBeGreaterThan(box.width);
		expect(getComputedStyle(query('img')).clipPath).toBe('inset(0% 50% 0% 25%)');
	});
});
