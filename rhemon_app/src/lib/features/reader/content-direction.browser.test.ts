// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { ArticleDocument, DocumentNode } from '#lib/features/documents/types.ts';
import {
	ACCOUNT_NAME,
	closePage,
	createShape,
	findNode,
	onEveryBreakpoint,
	openPage,
	query,
	signInTestAccount,
	VIEWPORTS
} from '#lib/testing/page-harness.ts';
import ProfilePage from '../../../routes/@[username]/+page.svelte';

const ROOT = '0198f2d0-0000-7000-8000-000000000001';
const HEADING = '0198f2d0-0000-7000-8000-000000000002';
const SHAPE = '0198f2d0-0000-7000-8000-000000000003';
const FREE_GROUP = '0198f2d0-0000-7000-8000-000000000004';
const GROUPED_SHAPE = '0198f2d0-0000-7000-8000-000000000005';
const ROW = '0198f2d0-0000-7000-8000-000000000006';
const FIRST_TEXT = '0198f2d0-0000-7000-8000-000000000007';
const SECOND_TEXT = '0198f2d0-0000-7000-8000-000000000008';

const PLACED_NODES = [HEADING, SHAPE, FREE_GROUP, GROUPED_SHAPE, ROW];

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

function createText(blockId: string, text: string): DocumentNode {
	return {
		type: 'text',
		blocks: [{ id: blockId, type: 'paragraph', content: [{ type: 'text', text }] }]
	};
}

function createDocument(): ArticleDocument {
	return {
		schema: 1,
		root: ROOT,
		nodes: {
			[ROOT]: {
				type: 'profile',
				children: [HEADING, SHAPE, FREE_GROUP, ROW],
				layouts: onEveryBreakpoint({ mode: 'free', width: 1000, height: 800 })
			},
			[HEADING]: {
				type: 'heading',
				content: [{ type: 'text', text: 'مختبري' }],
				frames: onEveryBreakpoint({ x: 50, y: 20, width: 500, height: 80, z: 1 })
			},
			[SHAPE]: createShape('#c2410c', { x: 700, y: 20, width: 200, height: 100, z: 1 }),
			[FREE_GROUP]: {
				type: 'group',
				children: [GROUPED_SHAPE],
				layouts: onEveryBreakpoint({ mode: 'free', width: 600, height: 200 }),
				frames: onEveryBreakpoint({ x: 100, y: 200, width: 600, height: 200, z: 1 })
			},
			[GROUPED_SHAPE]: createShape('#006697', { x: 40, y: 30, width: 100, height: 80, z: 1 }),
			[ROW]: {
				type: 'group',
				children: [FIRST_TEXT, SECOND_TEXT],
				layouts: onEveryBreakpoint({
					mode: 'auto',
					direction: 'row',
					gap: 10,
					padding: 0,
					align: 'start'
				}),
				frames: onEveryBreakpoint({ x: 100, y: 500, width: 800, height: 100, z: 1 })
			},
			[FIRST_TEXT]: createText('0198f2d0-0000-7000-8000-000000000009', 'أ'),
			[SECOND_TEXT]: createText('0198f2d0-0000-7000-8000-000000000010', 'ب')
		},
		sources: {}
	};
}

async function openProfile(width: number, language: string): Promise<void> {
	await openPage(width, ProfilePage, {
		params: { username: ACCOUNT_NAME },
		data: {
			profile: {
				username: ACCOUNT_NAME,
				displayName: 'Ada',
				biography: '',
				defaultAvatarColor: 0,
				avatar: null,
				registeredAt: '2026-12-01T12:00:00Z',
				badges: []
			},
			content: { status: 'published', document: createDocument(), language, licence: null },
			media: {},
			formulas: new Map()
		}
	});
}

function measurePlacedNodes() {
	const canvas = query('.article-document .canvas').getBoundingClientRect();
	return PLACED_NODES.map((id) => {
		const { left, top, width } = findNode(id).getBoundingClientRect();
		return [left - canvas.left, top - canvas.top, width].map(Math.round);
	});
}

function measureTextLeft(nodeId: string): number {
	const text = document.createTreeWalker(findNode(nodeId), NodeFilter.SHOW_TEXT).nextNode();
	if (!text) throw new Error(`${nodeId} has no text`);
	const range = document.createRange();
	range.selectNodeContents(text);
	return range.getBoundingClientRect().left;
}

beforeEach(signInTestAccount);

afterEach(closePage);

describe.each(VIEWPORTS)('content direction at $width pixels', ({ width }) => {
	it('keeps freely placed elements where they were designed', async () => {
		await openProfile(width, 'de');
		const leftToRight = measurePlacedNodes();
		await closePage();
		signInTestAccount();
		await openProfile(width, 'ar');

		expect(getComputedStyle(query('.article-document .canvas')).direction).toBe('rtl');
		expect(measurePlacedNodes()).toEqual(leftToRight);
	});

	it('runs text and rows in the direction of the language', async () => {
		await openProfile(width, 'ar');
		const heading = findNode(HEADING).getBoundingClientRect();
		const canvas = query('.article-document .canvas');

		expect(canvas.lang).toBe('ar');
		expect(getComputedStyle(findNode(HEADING)).direction).toBe('rtl');
		expect(measureTextLeft(HEADING)).toBeGreaterThan(heading.left + 1);
		expect(findNode(FIRST_TEXT).getBoundingClientRect().left).toBeGreaterThan(
			findNode(SECOND_TEXT).getBoundingClientRect().left
		);
		expect(getComputedStyle(query('.profile-header')).direction).toBe('ltr');
	});
});
