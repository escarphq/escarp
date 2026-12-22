// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { ArticleDocument } from '#lib/features/documents/types.ts';
import {
	closePage,
	createArticle,
	createShape,
	onEveryBreakpoint,
	openPage,
	query,
	signInTestAccount
} from '#lib/testing/page-harness.ts';
import ArticlePage from '../../../routes/articles/[[language=content_language]]/[slug]/+page.svelte';
import AddressHistory from './AddressHistory.svelte';
import type { TextKind } from './text-kind.ts';

const WIDTH = 1280;
const ROOT = '0198f2d0-0000-7000-8000-000000000001';
const HEADING = '0198f2d0-0000-7000-8000-000000000002';
const SHAPE = '0198f2d0-0000-7000-8000-000000000003';

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));
vi.mock('$app/navigation', () => ({
	goto: vi.fn(() => Promise.resolve()),
	invalidateAll: vi.fn(() => Promise.resolve()),
	afterNavigate: () => {},
	beforeNavigate: () => {},
	onNavigate: () => {}
}));

const designedDocument: ArticleDocument = {
	schema: 1,
	root: ROOT,
	nodes: {
		[ROOT]: {
			type: 'article',
			children: [HEADING, SHAPE],
			layouts: onEveryBreakpoint({ mode: 'free', width: 1000, height: 400 })
		},
		[HEADING]: {
			type: 'heading',
			content: [{ type: 'text', text: 'Granite' }],
			frames: onEveryBreakpoint({ x: 0, y: 0, width: 400, height: 40, z: 0 })
		},
		[SHAPE]: createShape('#112233', { x: 0, y: 100, width: 300, height: 200, z: 1 })
	},
	sources: {}
};

async function openArticle(textKind: TextKind | undefined): Promise<void> {
	const article = { ...createArticle(designedDocument), textKind };
	await openPage(WIDTH, ArticlePage, {
		params: { slug: article.slug },
		data: { article, versions: null, media: {}, formulas: new Map() }
	});
}

function findLabel(): HTMLElement | null {
	return document.querySelector<HTMLElement>('.text-kind-label');
}

function toggleReaderView(): void {
	query('.reader-view-toggle').click();
}

beforeEach(signInTestAccount);

afterEach(closePage);

describe('text kind label', () => {
	it.each([
		['essay', 'Essay'],
		['curatorial', 'Curatorial text'],
		['interpretation', 'Interpretation'],
		['fiction', 'Fiction']
	] as const)('shows %s outside the document in both views', async (kind, name) => {
		await openArticle(kind);

		const label = query('.text-kind-label');
		expect(label.checkVisibility()).toBe(true);
		expect(label.textContent.replaceAll(/\s+/g, ' ').trim()).toBe(`Text type: ${name}`);
		expect(label.closest('.article-document')).toBeNull();
		expect(document.querySelector('.article-document .designed')).not.toBeNull();

		toggleReaderView();

		await vi.waitFor(() =>
			expect(document.querySelector('.article-document .designed')).toBeNull()
		);
		expect(query('.text-kind-label').checkVisibility()).toBe(true);
	});

	it.each([['article' as const], [undefined]])('shows nothing for %j', async (kind) => {
		await openArticle(kind);

		expect(findLabel()).toBeNull();
	});
});

describe('text kind history entry', () => {
	it('shows the change with both kinds', async () => {
		const id = '0198f2d0-0000-7000-8000-000000000040';
		await openPage(WIDTH, AddressHistory, {
			address: { slug: 'granite' },
			isFirstPage: true,
			page: {
				nextCursor: null,
				changes: [
					{
						id,
						kind: 'text_kind' as const,
						previousTextKind: 'article' as const,
						textKind: 'essay' as const,
						changedBy: { id, username: 'ada', kind: 'user' as const },
						createdAt: '2026-12-17T14:08:00Z'
					}
				]
			}
		});

		const entry = query('main li');
		expect(entry.checkVisibility()).toBe(true);
		expect(entry.textContent).toContain('Text type changed from Article to Essay');
	});
});
