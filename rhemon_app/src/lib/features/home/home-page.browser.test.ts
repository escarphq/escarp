// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { ArticleListEntry, ArticleListImage } from '#lib/features/articles/api.ts';
import type { Change } from '#lib/features/changes/api.ts';
import { closePage, openPage, signOutTestAccount } from '#lib/testing/page-harness.ts';
import HomePage from '../../../routes/+page.svelte';
import type { ArticlePreview } from './previews.ts';

vi.mock('$app/state', async () => {
	const state = await import('#lib/testing/page-state.ts');
	return {
		...state,
		page: { ...state.page, route: { id: '/' }, url: new URL('https://rhemon.example/') }
	};
});
vi.mock('$app/navigation', () => ({
	goto: vi.fn(() => Promise.resolve()),
	invalidateAll: vi.fn(() => Promise.resolve()),
	afterNavigate: () => {},
	beforeNavigate: () => {},
	onNavigate: () => {}
}));

const WIDTHS = [320, 1280];

function entry(id: string, title: string): ArticleListEntry {
	return {
		id,
		slug: title.toLowerCase(),
		language: 'en',
		title,
		createdAt: '2026-12-20T10:00:00Z',
		updatedAt: '2026-12-20T10:00:00Z',
		revision: { id: `${id}-r`, parentId: null, author: null, summary: '', createdAt: '' }
	};
}

const GRANITE = entry('0198f2d0-0000-7000-8000-000000000101', 'Granite');
const BASALT = entry('0198f2d0-0000-7000-8000-000000000102', 'Basalt');

const TWO_SQUARES =
	'data:image/svg+xml,' +
	encodeURIComponent(
		'<svg xmlns="http://www.w3.org/2000/svg" width="400" height="200">' +
			'<rect width="200" height="200" fill="#ff0000"/><rect x="200" width="200" height="200" fill="#0000ff"/></svg>'
	);

function illustrated(
	article: ArticleListEntry,
	framing: Partial<ArticleListImage>
): ArticlePreview {
	return {
		article,
		excerpt: '',
		image: {
			alt: 'Two squares',
			fit: 'cover',
			media: {
				src: TWO_SQUARES,
				width: 400,
				height: 200,
				credit: { author: 'Ada', license: 'CC0 1.0' }
			},
			...framing
		}
	};
}

const CHANGE: Change = {
	id: '0198f2d0-0000-7000-8000-000000000201',
	kind: 'created',
	createdAt: '2026-12-20T10:00:00Z',
	article: {
		id: GRANITE.id,
		language: 'en',
		slug: 'granite',
		title: 'Granite',
		titleRedacted: false
	},
	actor: { id: '0198f2d0-0000-7000-8000-000000000301', username: 'ada', kind: 'user' },
	revision: null,
	details: null
};

function articleList(articles: ArticleListEntry[]) {
	return { ok: true as const, value: { articles, nextCursor: null } };
}

function changeList(changes: Change[]) {
	return { ok: true as const, value: { changes, nextCursor: null } };
}

async function openHome(
	width: number,
	articles: ArticleListEntry[],
	previews: ArticlePreview[],
	changes: Change[]
): Promise<void> {
	await openPage(width, HomePage, {
		params: {},
		form: null,
		data: { articles: articleList(articles), changes: changeList(changes), previews }
	});
}

function readSectionHeadings(): string[] {
	return [...document.querySelectorAll('main h2')].map((heading) => heading.textContent.trim());
}

function measureBox(image: HTMLImageElement): DOMRect {
	const box = image.parentElement;
	if (!box) throw new Error('The image has no box');
	return box.getBoundingClientRect();
}

function scrollsSideways(): boolean {
	return document.documentElement.scrollWidth > document.documentElement.clientWidth;
}

beforeEach(signOutTestAccount);

afterEach(closePage);

describe('home page', () => {
	it.each(WIDTHS)('shows few articles without images as text at %i px', async (width) => {
		await openHome(
			width,
			[GRANITE, BASALT],
			[
				{ article: GRANITE, excerpt: 'Granite is a coarse rock.' },
				{ article: BASALT, excerpt: 'Basalt is fine.' }
			],
			[CHANGE]
		);

		expect(readSectionHeadings()).toEqual([
			'Recently updated',
			'Discover',
			'More articles',
			'Recent changes',
			'Contribute'
		]);
		expect(document.querySelector('main img')).toBeNull();
		expect(document.querySelector('#lead')?.textContent).toContain('Granite is a coarse rock.');
		expect(document.querySelector('#recently-updated .plain')?.textContent).toContain('Basalt');
		expect(document.querySelector('#recently-updated .illustrated')).toBeNull();
		expect(scrollsSideways()).toBe(false);
	});

	it('offers all recently updated articles below a single lead article', async () => {
		await openHome(1280, [GRANITE], [{ article: GRANITE, excerpt: '' }], [CHANGE]);

		expect(readSectionHeadings()).toEqual([
			'Recently updated',
			'Discover',
			'Recent changes',
			'Contribute'
		]);
		expect(document.querySelector('#lead a[href="/articles"]')?.textContent).toBe(
			'All recently updated articles'
		);
	});

	it.each(WIDTHS)('invites contributions on an empty instance at %i px', async (width) => {
		await openHome(width, [], [], []);

		expect(readSectionHeadings()).toEqual(['Recently updated', 'Contribute']);
		expect(document.querySelector('main')?.textContent).toContain(
			'No articles have been published yet.'
		);
		expect(document.querySelector('main a[href="/random"]')).toBeNull();
		expect(scrollsSideways()).toBe(false);
	});

	it('keeps the recent changes when the articles cannot be loaded', async () => {
		await openPage(1280, HomePage, {
			params: {},
			form: null,
			data: {
				articles: { ok: false, failure: 'unavailable' },
				changes: changeList([CHANGE]),
				previews: []
			}
		});

		expect(document.querySelector('#recently-updated')?.textContent).toContain(
			'Recently updated articles could not be loaded right now.'
		);
		expect(document.querySelector('#recently-updated button')?.textContent).toContain('Try again');
		expect(document.querySelector('#recent-changes a[href="/articles/en/granite"]')).not.toBeNull();
	});

	it.each(WIDTHS)('shows crops and contained images at %i px', async (width) => {
		await openHome(
			width,
			[GRANITE, BASALT],
			[
				illustrated(GRANITE, { crop: { x: 0.5, y: 0, width: 0.5, height: 1 } }),
				illustrated(BASALT, { fit: 'contain' })
			],
			[CHANGE]
		);
		await vi.waitFor(() => {
			for (const image of document.querySelectorAll<HTMLImageElement>('main img')) {
				if (!image.complete) throw new Error('The image is loading');
			}
		});

		const [cropped, contained] = [...document.querySelectorAll<HTMLImageElement>('main img')];
		const croppedBox = measureBox(cropped);
		const croppedImage = cropped.getBoundingClientRect();
		const containedBox = measureBox(contained);
		const containedImage = contained.getBoundingClientRect();
		expect(croppedBox.width / croppedBox.height).toBeCloseTo(1.5, 1);
		expect(croppedImage.height).toBeGreaterThanOrEqual(croppedBox.height - 1);
		expect(croppedImage.left - croppedBox.left).toBeLessThan(0);
		expect(containedImage.width).toBeLessThanOrEqual(containedBox.width + 1);
		expect(containedImage.height).toBeLessThan(containedBox.height - 1);
		expect(scrollsSideways()).toBe(false);
	});
});
