// SPDX-License-Identifier: AGPL-3.0-only

import { mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page, userEvent } from 'vitest/browser';
import type { ArticleDocument as DocumentModel } from '#lib/features/documents/types.ts';
import ArticleDocument from '#lib/features/reader/ArticleDocument.svelte';
import DesignedEdition from '#lib/features/reader/DesignedEdition.svelte';
import columnarJointing from '#lib/fixtures/documents/columnar-jointing.json';
import granite from '#lib/fixtures/documents/granite.json';
import leafShapes from '#lib/fixtures/documents/leaf-shapes.json';
import tiltedStrata from '#lib/fixtures/documents/tilted-strata.json';
import {
	closePage,
	createArticle,
	onEveryBreakpoint,
	openPage,
	query,
	signInTestAccount
} from '#lib/testing/page-harness.ts';
import ArticlePage from '../../../routes/articles/[[language=content_language]]/[slug]/+page.svelte';

const FIXTURES = [
	{ name: 'columnar jointing', document: columnarJointing as unknown as DocumentModel },
	{ name: 'granite', document: granite as unknown as DocumentModel },
	{ name: 'leaf shapes', document: leafShapes as unknown as DocumentModel },
	{ name: 'tilted strata', document: tiltedStrata as unknown as DocumentModel }
];
const CONTAINER_WIDTHS = [340, 760, 1100];
const COMPARED_STYLES = [
	'font-size',
	'line-height',
	'letter-spacing',
	'border-radius',
	'padding',
	'margin'
];
const POSITION_DIGITS = 2;

const ROOT = '0198f2d0-0000-7000-8000-000000000001';
const TITLE = '0198f2d0-0000-7000-8000-000000000002';
const SECTION = '0198f2d0-0000-7000-8000-000000000003';
const SECTION_HEADING = '0198f2d0-0000-7000-8000-000000000004';
const TEXT = '0198f2d0-0000-7000-8000-000000000005';
const PARAGRAPH = '0198f2d0-0000-7000-8000-000000000006';
const CITATION = '0198f2d0-0000-7000-8000-000000000007';
const SOURCE = '0198f2d0-0000-7000-8000-000000000008';

const FRAME_WIDTH = 1296;
const DESIGN_WIDTH = 1600;

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

function createDocument(designWidth?: number): DocumentModel {
	return {
		schema: 1,
		root: ROOT,
		nodes: {
			[ROOT]: {
				type: 'article',
				children: [TITLE, SECTION],
				...(designWidth === undefined
					? {}
					: { layouts: onEveryBreakpoint({ mode: 'free', width: designWidth, height: 600 }) })
			},
			[TITLE]: {
				type: 'heading',
				content: [{ type: 'text', text: 'Granite' }],
				...(designWidth && {
					frames: onEveryBreakpoint({ x: 0, y: 0, width: 600, height: 60, z: 0 })
				})
			},
			[SECTION]: { type: 'section', children: [SECTION_HEADING, TEXT] },
			[SECTION_HEADING]: {
				type: 'heading',
				content: [{ type: 'text', text: 'Origin' }],
				...(designWidth && {
					frames: onEveryBreakpoint({ x: 0, y: 200, width: 600, height: 40, z: 0 })
				})
			},
			[TEXT]: {
				type: 'text',
				blocks: [
					{
						id: PARAGRAPH,
						type: 'paragraph',
						content: [
							{ type: 'text', text: 'Granite cools slowly.' },
							{ type: 'citation', id: CITATION, sources: [SOURCE] }
						]
					}
				],
				...(designWidth && {
					frames: onEveryBreakpoint({ x: 0, y: 260, width: 600, height: 80, z: 0 })
				})
			}
		},
		sources: { [SOURCE]: { csl: { id: SOURCE, type: 'book', title: 'Rocks' } } }
	};
}

function measureCanvas(container: HTMLElement): string[] {
	const canvas = container.querySelector('.canvas');
	if (!canvas) throw new Error('The canvas is missing');
	const origin = canvas.getBoundingClientRect();
	return [canvas, ...canvas.querySelectorAll('*')].map((element) => {
		const { x, y, width, height } = element.getBoundingClientRect();
		const box = [x - origin.x, y - origin.y, width, height].map((value) =>
			value.toFixed(POSITION_DIGITS)
		);
		const style = getComputedStyle(element);
		const values = COMPARED_STYLES.map((name) => style.getPropertyValue(name));
		return [element.localName, ...box, ...values].join(' | ');
	});
}

async function measureEdition(
	component: typeof ArticleDocument,
	document_: DocumentModel,
	width: number,
	area?: string
): Promise<string[]> {
	const container = document.createElement('div');
	container.style.width = `${width}px`;
	if (area) container.dataset.area = area;
	document.body.append(container);
	const edition = mount(component, {
		target: container,
		props: { document: document_, resolveMedia: () => undefined }
	});
	await document.fonts.ready;
	const measured = measureCanvas(container);
	await unmount(edition);
	container.remove();
	return measured;
}

async function openArticle(width: number, document_: DocumentModel): Promise<void> {
	const article = createArticle(document_);
	await openPage(width, ArticlePage, {
		params: { slug: article.slug },
		data: { article, versions: null, media: {}, formulas: new Map() }
	});
}

function measure(selector: string): DOMRect {
	return query(selector).getBoundingClientRect();
}

function findContentsButton(): HTMLElement {
	return page.getByRole('button', { name: 'Contents' }).element() as HTMLElement;
}

describe.each(FIXTURES)('design of $name', ({ document: fixture }) => {
	it.each(CONTAINER_WIDTHS)(
		'keeps its geometry in the encyclopedia at %i pixels',
		async (width) => {
			await page.viewport(1280, 900);

			const before = await measureEdition(ArticleDocument, fixture, width);
			const after = await measureEdition(DesignedEdition, fixture, width, 'encyclopedia');

			expect(before.length).toBeGreaterThan(1);
			expect(after).toEqual(before);
		}
	);
});

describe('page around a designed article', () => {
	beforeEach(signInTestAccount);
	afterEach(closePage);

	it.each([
		{ viewport: 1920, designWidth: DESIGN_WIDTH, expected: DESIGN_WIDTH },
		{ viewport: 1600, designWidth: DESIGN_WIDTH, expected: 1600 - 48 },
		{ viewport: 1440, designWidth: DESIGN_WIDTH, expected: FRAME_WIDTH },
		{ viewport: 1920, designWidth: 1000, expected: FRAME_WIDTH },
		{ viewport: 1200, designWidth: DESIGN_WIDTH, expected: 1200 - 48 }
	])(
		'shows a design of $designWidth pixels at $expected pixels in a window of $viewport',
		async ({ viewport, designWidth, expected }) => {
			await openArticle(viewport, createDocument(designWidth));

			const canvas = measure('.article-document .canvas');
			const references = measure('.source-list');
			const facts = measure('.article-footer');

			expect(canvas.width).toBeCloseTo(expected, 0);
			expect(canvas.left + canvas.right).toBeCloseTo(document.documentElement.clientWidth, 0);
			expect(references.width).toBeCloseTo(Math.min(FRAME_WIDTH, viewport - 48), 0);
			expect(references.left).toBeCloseTo(facts.left, 0);
			expect(document.documentElement.scrollWidth).toBe(document.documentElement.clientWidth);
		}
	);

	it('lists the sections and the references behind a button', async () => {
		await openArticle(1280, createDocument(1000));
		const button = findContentsButton();
		expect(button.getAttribute('aria-expanded')).toBe('false');

		await userEvent.click(button);
		const contents = page.getByRole('navigation', { name: 'Contents' }).element();
		const links = Array.from(contents.querySelectorAll('a'));

		expect(button.getAttribute('aria-expanded')).toBe('true');
		expect(links.map((link) => link.textContent.trim())).toEqual(['Origin', 'References']);
		for (const link of links) query(`[id="${link.hash.slice(1)}"]`);
	});

	it('returns to the button with Escape and closes when focus leaves', async () => {
		await openArticle(1280, createDocument(1000));
		const button = findContentsButton();

		button.focus();
		await userEvent.keyboard('{Enter}{Tab}');
		expect(document.activeElement?.textContent.trim()).toBe('Origin');
		await userEvent.keyboard('{Escape}');
		expect(document.activeElement).toBe(button);
		expect(button.getAttribute('aria-expanded')).toBe('false');

		await userEvent.keyboard('{Enter}{Tab}{Tab}{Tab}');
		expect(document.activeElement?.textContent.trim()).toBe('Reader view');
		expect(button.getAttribute('aria-expanded')).toBe('false');
	});

	it.each([320, 800])('keeps the open contents inside a window of %i pixels', async (width) => {
		await openArticle(width, createDocument(1000));

		await userEvent.click(findContentsButton());
		const panel = page
			.getByRole('navigation', { name: 'Contents' })
			.element()
			.getBoundingClientRect();

		expect(panel.left).toBeGreaterThanOrEqual(0);
		expect(panel.right).toBeLessThanOrEqual(document.documentElement.clientWidth);
	});

	it.each([320, 800, 1920])(
		'switches to the reader view without moving the tools at %i pixels',
		async (width) => {
			await openArticle(width, createDocument(DESIGN_WIDTH));
			const toggle = page.getByRole('button', { name: 'Reader view' }).element() as HTMLElement;
			const before = toggle.getBoundingClientRect();

			await userEvent.click(toggle);

			expect(document.querySelector('[data-edition="designed"]')).toBeNull();
			expect(toggle.getBoundingClientRect()).toEqual(before);

			await userEvent.click(toggle);

			query('[data-edition="designed"]');
			expect(toggle.getBoundingClientRect()).toEqual(before);
		}
	);

	it('leaves articles without a design as they are', async () => {
		await openArticle(1280, createDocument());

		expect(document.querySelector('[data-edition="designed"]')).toBeNull();
		expect(document.querySelector('.contents-disclosure')).toBeNull();
		expect(document.querySelector('[aria-pressed]')).toBeNull();
	});
});
