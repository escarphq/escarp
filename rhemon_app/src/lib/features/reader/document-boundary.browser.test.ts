// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page } from 'vitest/browser';
import type { Licence } from '#lib/features/articles/licence.ts';
import type { ArticleDocument, DocumentNode } from '#lib/features/documents/types.ts';
import type { PublicProfile } from '#lib/features/profiles/api.ts';
import {
	ACCOUNT_NAME,
	captureElement,
	closePage,
	createArticle,
	createShape,
	findNode,
	listBlockedControls,
	listPixelDifferences,
	onEveryBreakpoint,
	openPage,
	query,
	signInTestAccount,
	VIEWPORTS
} from '#lib/testing/page-harness.ts';
import ProfilePage from '../../../routes/@[username]/+page.svelte';
import ArticlePage from '../../../routes/articles/[[language=content_language]]/[slug]/+page.svelte';
import RevisionPage from '../../../routes/articles/[[language=content_language]]/[slug]/revisions/[revision]/+page.svelte';

const BLOCK_MARGIN = 16;
const INLINE_MARGIN = 48;
const PROBE_DISTANCE = 12;
const FREE_LAYOUT = { mode: 'free', width: 1000, height: 500 };

const ROOT = '0198f2d0-0000-7000-8000-000000000001';
const HEADING = '0198f2d0-0000-7000-8000-000000000002';
const GROUP = '0198f2d0-0000-7000-8000-000000000003';
const UPWARD_SHAPE = '0198f2d0-0000-7000-8000-000000000004';
const DOWNWARD_SHAPE = '0198f2d0-0000-7000-8000-000000000005';
const TEXT = '0198f2d0-0000-7000-8000-000000000006';
const PARAGRAPH = '0198f2d0-0000-7000-8000-000000000007';
const SOURCE = '0198f2d0-0000-7000-8000-000000000008';

const SHAPES: Record<string, DocumentNode> = {
	[UPWARD_SHAPE]: createShape('#c2410c', { x: 0, y: -2500, width: 1000, height: 2700, z: 5 }),
	[DOWNWARD_SHAPE]: createShape('#006697', {
		x: -2000,
		y: 400,
		width: 5000,
		height: 400,
		rotation: 90,
		z: 6
	})
};

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

function createHeading(): DocumentNode {
	return {
		type: 'heading',
		content: [{ type: 'text', text: 'Overhanging shapes' }],
		frames: onEveryBreakpoint({ x: 0, y: 220, width: 900, height: 60, z: 1 })
	};
}

function createDocument(nodes: Record<string, DocumentNode>): ArticleDocument {
	return {
		schema: 1,
		root: ROOT,
		nodes,
		sources: { [SOURCE]: { csl: { id: SOURCE, type: 'book', title: 'A field guide to shapes' } } }
	};
}

function createFreeDocument(type: 'article' | 'profile'): ArticleDocument {
	return createDocument({
		[ROOT]: {
			type,
			children: [HEADING, UPWARD_SHAPE, DOWNWARD_SHAPE],
			layouts: onEveryBreakpoint(FREE_LAYOUT)
		},
		[HEADING]: createHeading(),
		...SHAPES
	});
}

function createFlowDocument(type: 'article' | 'profile'): ArticleDocument {
	return createDocument({
		[ROOT]: { type, children: [HEADING, GROUP] },
		[HEADING]: { type: 'heading', content: [{ type: 'text', text: 'Overhanging shapes' }] },
		[GROUP]: {
			type: 'group',
			children: [UPWARD_SHAPE, DOWNWARD_SHAPE],
			layouts: onEveryBreakpoint(FREE_LAYOUT)
		},
		...SHAPES
	});
}

function createProfile(): PublicProfile {
	return {
		username: ACCOUNT_NAME,
		displayName: 'Ada',
		biography: 'Collects shapes.',
		defaultAvatarColor: 0,
		avatar: null,
		registeredAt: '2026-12-01T12:00:00Z',
		badges: [
			{
				id: 'staff',
				name: 'Staff',
				description: 'Works on Rhemon.',
				category: 'official',
				shownWithName: true
			}
		]
	};
}

async function openArticle(width: number, document: ArticleDocument): Promise<void> {
	const article = createArticle(document);
	await openPage(width, ArticlePage, {
		params: { slug: article.slug },
		data: { article, versions: null, media: {}, formulas: new Map() }
	});
}

async function openRevision(width: number, document: ArticleDocument): Promise<void> {
	const article = createArticle(document);
	await openPage(width, RevisionPage, {
		params: { slug: article.slug, revision: article.revision.id },
		data: {
			article,
			media: {},
			formulas: new Map(),
			headRevisionId: '0198f2d0-0000-7000-8000-000000000099'
		}
	});
}

async function openProfile(
	width: number,
	document: ArticleDocument,
	licence: Licence | null = null
): Promise<void> {
	await openPage(width, ProfilePage, {
		params: { username: ACCOUNT_NAME },
		data: {
			profile: createProfile(),
			content: { status: 'published', document, language: 'en', licence },
			media: {},
			formulas: new Map()
		}
	});
	await vi.waitFor(() => query('.profile-header .actions a'));
}

const PAGES = [
	{
		name: 'article',
		open: openArticle,
		type: 'article',
		systemAreas: [
			'.article-tabs',
			'[aria-pressed]',
			'.source-list',
			'.article-footer',
			'.site-footer'
		]
	},
	{
		name: 'revision',
		open: openRevision,
		type: 'article',
		systemAreas: [
			'.article-tabs',
			'[aria-pressed]',
			'.revision-notice',
			'.source-list',
			'.site-footer'
		]
	},
	{
		name: 'profile',
		open: openProfile,
		type: 'profile',
		systemAreas: [
			'.profile-header',
			'.badge-mark',
			'[aria-pressed]',
			'.source-list',
			'.site-footer'
		]
	}
] as const;

const LAYOUTS = [
	{ layout: 'free', create: createFreeDocument },
	{ layout: 'flow', create: createFlowDocument }
];

const CASES = PAGES.flatMap((subject) => LAYOUTS.map((layout) => ({ ...subject, ...layout })));

function measureDocumentArea(): DOMRect {
	const canvas = query('.article-document .canvas').getBoundingClientRect();
	const left = Math.floor(canvas.left - INLINE_MARGIN);
	const top = Math.floor(canvas.top - BLOCK_MARGIN);
	const right = Math.ceil(canvas.right + INLINE_MARGIN);
	const bottom = Math.ceil(canvas.bottom + BLOCK_MARGIN);
	return new DOMRect(left, top, right - left, bottom - top);
}

function isOutside(area: DOMRect, x: number, y: number): boolean {
	return x < area.left || x >= area.right || y < area.top || y >= area.bottom;
}

function countDocumentHitsOutside(area: DOMRect): number {
	const canvas = query('.article-document .canvas');
	const { clientWidth, clientHeight } = document.documentElement;
	let hits = 0;
	for (let y = 0; y < clientHeight; y += PROBE_DISTANCE) {
		for (let x = 0; x < clientWidth; x += PROBE_DISTANCE) {
			if (isOutside(area, x, y) && canvas.contains(document.elementFromPoint(x, y))) hits += 1;
		}
	}
	return hits;
}

function hideShapes() {
	for (const id of Object.keys(SHAPES)) findNode(id).style.visibility = 'hidden';
}

beforeEach(signInTestAccount);

afterEach(closePage);

describe.each(VIEWPORTS)('document area at $width pixels', ({ width }) => {
	it.each(CASES)(
		'protects the $name page from a $layout layout',
		async ({ open, create, type, systemAreas }) => {
			await open(width, create(type));
			const area = measureDocumentArea();
			const upward = findNode(UPWARD_SHAPE).getBoundingClientRect();
			const downward = findNode(DOWNWARD_SHAPE).getBoundingClientRect();

			expect(upward.top).toBeLessThan(0);
			expect(downward.bottom).toBeLessThanOrEqual(area.bottom - BLOCK_MARGIN);
			for (const selector of systemAreas) {
				const { left, top, right, bottom } = query(selector).getBoundingClientRect();
				expect(bottom <= area.top || top >= area.bottom, selector).toBe(true);
				expect(right, selector).toBeGreaterThan(left);
			}
			expect(countDocumentHitsOutside(area)).toBe(0);

			const blocked = listBlockedControls(document.body);
			const covered = await captureElement(document.body);
			hideShapes();
			expect(blocked).toEqual(listBlockedControls(document.body));
			const uncovered = await captureElement(document.body);
			expect(
				listPixelDifferences(covered, uncovered, (x, y) => isOutside(area, x, y)),
				`outside ${JSON.stringify(area)}`
			).toEqual([]);
		}
	);

	it('keeps elements that reach slightly over the edge', async () => {
		await openArticle(width, createFreeDocument('article'));
		const {
			left,
			top,
			width: canvasWidth
		} = query('.article-document .canvas').getBoundingClientRect();

		const hit = document.elementFromPoint(left + canvasWidth / 4, top - BLOCK_MARGIN / 2);

		expect(findNode(UPWARD_SHAPE).contains(hit)).toBe(true);
	});

	it('keeps focus outlines at the edge', async () => {
		await openArticle(
			width,
			createDocument({
				[ROOT]: {
					type: 'article',
					children: [HEADING, TEXT],
					layouts: onEveryBreakpoint(FREE_LAYOUT)
				},
				[HEADING]: createHeading(),
				[TEXT]: {
					type: 'text',
					blocks: [
						{
							id: PARAGRAPH,
							type: 'paragraph',
							content: [
								{
									type: 'text',
									text: 'Link',
									marks: [{ type: 'link', href: 'https://rhemon.example/' }]
								}
							]
						}
					],
					frames: onEveryBreakpoint({ x: 100, y: -5, width: 400, height: 40, z: 2 })
				}
			})
		);
		const canvas = query('.article-document .canvas');
		canvas.querySelector('a')?.focus({ focusVisible: true });

		const bounded = await captureElement(document.body);
		canvas.style.clipPath = 'none';
		const unbounded = await captureElement(document.body);

		expect(document.activeElement?.textContent).toBe('Link');
		expect(listPixelDifferences(bounded, unbounded)).toEqual([]);
	});
});

describe('profile document', () => {
	it('is announced as designed by the person', async () => {
		await openProfile(1280, createFreeDocument('profile'));

		const region = page.getByRole('region', { name: 'Page designed by Ada' }).element();

		expect(region.contains(query('.article-document'))).toBe(true);
		expect(region.contains(query('.profile-header'))).toBe(false);
	});

	it('names the licence of the document outside the design', async () => {
		await openProfile(1280, createFreeDocument('profile'), {
			key: 'CC-BY-SA-4.0',
			termsVersion: '1'
		});

		const region = page.getByRole('region', { name: 'Page designed by Ada' }).element();
		const licence = query('footer .licence');
		const link = licence.querySelector('a');

		expect(region.contains(licence)).toBe(false);
		expect(licence.textContent).toContain(
			'The content of this profile page is available under CC BY-SA 4.0. The display name and biography are not included.'
		);
		expect(link?.getAttribute('href')).toBe('https://creativecommons.org/licenses/by-sa/4.0/');
		expect(link?.getAttribute('rel')).toContain('license');
	});

	it('shows no licence line for documents without a recorded licence', async () => {
		await openProfile(1280, createFreeDocument('profile'));

		expect(document.querySelector('.licence')).toBeNull();
	});
});
