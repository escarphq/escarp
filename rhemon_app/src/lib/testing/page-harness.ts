// SPDX-License-Identifier: AGPL-3.0-only

import { createRawSnippet, getAllContexts, mount, unmount, type Component } from 'svelte';
import { expect, vi } from 'vitest';
import { page } from 'vitest/browser';
import type { PublishedArticle } from '#lib/features/articles/api.ts';
import type {
	ArticleDocument,
	Breakpoint,
	Frame,
	ShapeNode
} from '#lib/features/documents/types.ts';
import RootLayout from '../../routes/+layout.svelte';

export const VIEWPORTS: { breakpoint: Breakpoint; width: number }[] = [
	{ breakpoint: 'compact', width: 320 },
	{ breakpoint: 'medium', width: 800 },
	{ breakpoint: 'wide', width: 1280 }
];
export const ACCOUNT_NAME = 'ada';
export const TEST_AVATAR_COLOR = 5;

const INITIAL_VIEWPORT_HEIGHT = 600;
const CHANNELS_PER_PIXEL = 4;
const RASTER_TOLERANCE = 2;
const MAX_LISTED_DIFFERENCES = 20;

const SIGNED_IN_CONTROL = '.account-menu';
const SIGNED_OUT_CONTROL = '.account-links:not(.pending) .sign-in';

let mounted: Record<string, unknown> | undefined;
let expectedAccountControl = SIGNED_IN_CONTROL;

export function signInTestAccount(): void {
	signInAs(ACCOUNT_NAME);
}

export function signInAs(username: string): void {
	expectedAccountControl = SIGNED_IN_CONTROL;
	vi.stubGlobal('fetch', () =>
		Promise.resolve(
			Response.json({
				account: {
					id: '0198f2d0-0000-7000-8000-000000000030',
					username,
					display_name: 'Ada',
					default_avatar_color: TEST_AVATAR_COLOR
				}
			})
		)
	);
}

export function signOutTestAccount(): void {
	expectedAccountControl = SIGNED_OUT_CONTROL;
	vi.stubGlobal('fetch', () =>
		Promise.resolve(
			Response.json({ error: { code: 'unauthenticated', message: '' } }, { status: 401 })
		)
	);
}

export interface LayoutOptions {
	data: Record<string, unknown>;
	readySelector: string;
}

export async function openPage<Props extends Record<string, unknown>>(
	width: number,
	Page: Component<Props>,
	props: Props,
	layout?: LayoutOptions
): Promise<void> {
	await page.viewport(width, INITIAL_VIEWPORT_HEIGHT);
	const children = createRawSnippet(() => {
		const context = getAllContexts();
		return {
			render: () => '<div></div>',
			setup: (element) => {
				const content = mount(Page, { target: element, props, context });
				return () => void unmount(content);
			}
		};
	});
	mounted = mount(RootLayout, {
		target: document.body,
		props: { params: {}, data: layout?.data ?? {}, children }
	});
	await vi.waitFor(() => query(layout?.readySelector ?? expectedAccountControl));
	await document.fonts.ready;
	await page.viewport(width, query('.shell').offsetHeight);
}

export async function closePage(): Promise<void> {
	if (mounted) await unmount(mounted);
	mounted = undefined;
	vi.unstubAllGlobals();
}

export function createArticle(document: ArticleDocument): PublishedArticle {
	return {
		id: '0198f2d0-0000-7000-8000-000000000010',
		slug: 'overhanging-shapes',
		language: 'en',
		title: 'Overhanging shapes',
		revision: {
			id: '0198f2d0-0000-7000-8000-000000000020',
			parentId: null,
			author: null,
			summary: '',
			createdAt: '2026-12-01T12:00:00Z'
		},
		document,
		redactionGeneration: 0,
		translationSource: null
	};
}

export function onEveryBreakpoint<Value>(value: Value): Record<Breakpoint, Value> {
	return { compact: value, medium: value, wide: value };
}

export function createShape(fill: string, frame: Frame): ShapeNode {
	return { type: 'shape', shape: 'rectangle', fill, frames: onEveryBreakpoint(frame) };
}

export function query(selector: string): HTMLElement {
	const element = document.querySelector<HTMLElement>(selector);
	if (!element) throw new Error(`${selector} is missing`);
	return element;
}

export function findNode(nodeId: string): HTMLElement {
	return query(`[data-node-id="${nodeId}"]`);
}

export function listVisibleControls(container: HTMLElement): HTMLElement[] {
	return Array.from(
		container.querySelectorAll<HTMLElement>('a[href], button, input, [role="menuitem"]')
	).filter((control) => control.checkVisibility() && control.getBoundingClientRect().width > 0);
}

export function receivesPointerAtCenter(element: HTMLElement): boolean {
	const { left, top, width, height } = element.getBoundingClientRect();
	return element.contains(document.elementFromPoint(left + width / 2, top + height / 2));
}

export function listBlockedControls(container: HTMLElement): string[] {
	return listVisibleControls(container)
		.filter((control) => !receivesPointerAtCenter(control))
		.map((control) => control.getAttribute('aria-label') ?? control.textContent.trim());
}

export async function captureElement(element: HTMLElement): Promise<ImageData> {
	const screenshot = await page.screenshot({ element, animations: 'disabled', save: false });
	const image = new Image();
	image.src = `data:image/png;base64,${screenshot}`;
	await image.decode();
	const context = new OffscreenCanvas(image.width, image.height).getContext('2d');
	if (!context) throw new Error('The screenshot could not be decoded');
	context.drawImage(image, 0, 0);
	return context.getImageData(0, 0, image.width, image.height);
}

function readPixel(image: ImageData, x: number, y: number): number[] {
	const start = (y * image.width + x) * CHANNELS_PER_PIXEL;
	return Array.from(image.data.subarray(start, start + CHANNELS_PER_PIXEL));
}

export function listPixelDifferences(
	first: ImageData,
	second: ImageData,
	isCompared: (x: number, y: number) => boolean = () => true
): string[] {
	expect([first.width, first.height]).toEqual([second.width, second.height]);
	const differences: string[] = [];
	for (let y = 0; y < first.height; y += 1) {
		for (let x = 0; x < first.width; x += 1) {
			if (!isCompared(x, y)) continue;
			const before = readPixel(first, x, y);
			const after = readPixel(second, x, y);
			if (before.every((value, channel) => Math.abs(value - after[channel]) <= RASTER_TOLERANCE)) {
				continue;
			}
			differences.push(`(${x}, ${y}): ${before.join(' ')} / ${after.join(' ')}`);
			if (differences.length === MAX_LISTED_DIFFERENCES) return differences;
		}
	}
	return differences;
}
