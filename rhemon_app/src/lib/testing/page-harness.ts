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

const INITIAL_VIEWPORT_HEIGHT = 600;

let mounted: Record<string, unknown> | undefined;

export function signInTestAccount(): void {
	vi.stubGlobal('fetch', () =>
		Promise.resolve(
			Response.json({
				account: {
					id: '0198f2d0-0000-7000-8000-000000000030',
					username: ACCOUNT_NAME,
					display_name: 'Ada'
				}
			})
		)
	);
}

export async function openPage<Props extends Record<string, unknown>>(
	width: number,
	Page: Component<Props>,
	props: Props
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
		props: { params: {}, data: {}, children }
	});
	await vi.waitFor(() => query('.account-menu'));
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
		title: 'Overhanging shapes',
		revision: {
			id: '0198f2d0-0000-7000-8000-000000000020',
			parentId: null,
			author: null,
			summary: '',
			createdAt: '2026-12-01T12:00:00Z'
		},
		document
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

export function findLargestDifference(
	first: ImageData,
	second: ImageData,
	isCompared: (x: number, y: number) => boolean = () => true
): number {
	expect([first.width, first.height]).toEqual([second.width, second.height]);
	const channels = first.data.length / (first.width * first.height);
	return first.data.reduce((largest, value, index) => {
		const pixel = Math.floor(index / channels);
		return isCompared(pixel % first.width, Math.floor(pixel / first.width))
			? Math.max(largest, Math.abs(value - second.data[index]))
			: largest;
	}, 0);
}
