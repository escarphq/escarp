// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { ArticleDocument, DocumentNode } from '#lib/features/documents/types.ts';
import {
	closePage,
	createArticle,
	findNode,
	onEveryBreakpoint,
	openPage,
	query,
	signOutTestAccount
} from '#lib/testing/page-harness.ts';
import ArticlePage from '../../../routes/articles/[[language=content_language]]/[slug]/+page.svelte';

const COMPACT_WIDTH = 390;
const WIDE_WIDTH = 1440;
const PARAGRAPH = 'Basalt is a fine-grained volcanic rock. '.repeat(20);

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

function createHeading(text: string): DocumentNode {
	return {
		type: 'heading',
		content: [{ type: 'text', text }],
		frames: onEveryBreakpoint({ x: 0, y: 0, width: 400, height: 40, z: 0 })
	};
}

const classicDocument: ArticleDocument = {
	schema: 1,
	root: 'root',
	nodes: {
		root: { type: 'article', children: ['title', 'facts', 'section'] },
		title: createHeading('Basalt'),
		facts: {
			type: 'facts',
			entries: [
				{
					id: 'entry',
					label: [{ type: 'text', text: 'Type' }],
					value: [{ type: 'text', text: 'Rock' }]
				}
			]
		},
		section: { type: 'section', children: ['heading', 'text', 'subsection'] },
		heading: createHeading('Structure'),
		text: {
			type: 'text',
			blocks: [{ id: 'block', type: 'paragraph', content: [{ type: 'text', text: PARAGRAPH }] }]
		},
		subsection: { type: 'section', children: ['subheading'] },
		subheading: createHeading('Columns')
	},
	sources: {}
};

const designedDocument: ArticleDocument = {
	schema: 1,
	root: 'root',
	nodes: {
		root: {
			type: 'article',
			children: ['title'],
			layouts: onEveryBreakpoint({ mode: 'free', width: 1000, height: 400 })
		},
		title: createHeading('Basalt')
	},
	sources: {}
};

function createLeadDocument(grouped: boolean): ArticleDocument {
	const lead = ['lead', 'facts'];
	return {
		...classicDocument,
		nodes: {
			...classicDocument.nodes,
			root: { type: 'article', children: ['title', ...(grouped ? ['group'] : lead), 'section'] },
			lead: {
				type: 'text',
				blocks: [
					{ id: 'lead-block', type: 'paragraph', content: [{ type: 'text', text: PARAGRAPH }] }
				]
			},
			...(grouped && { group: { type: 'group', children: lead } })
		}
	};
}

function measureNodes(ids: string[]): number[][] {
	return ids.map((id) => {
		const { left, top, width, height } = findNode(id).getBoundingClientRect();
		return [left, top, width, height];
	});
}

async function openArticle(width: number, document: ArticleDocument): Promise<void> {
	const article = createArticle(document);
	const versions = [
		{ articleId: article.id, language: 'en', slug: article.slug, title: article.title },
		{ articleId: 'german', language: 'de', slug: 'basalt', title: 'Basalt' }
	];
	await openPage(width, ArticlePage, {
		params: { slug: article.slug },
		data: { article, versions, media: {}, formulas: new Map() }
	});
}

function findDetails(): HTMLElement | null {
	return document.querySelector<HTMLElement>('.article-details');
}

beforeEach(signOutTestAccount);

afterEach(closePage);

describe('classic article', () => {
	it('places contents, text and facts next to each other on wide screens', async () => {
		await openArticle(WIDE_WIDTH, classicDocument);

		const contents = query('.contents').getBoundingClientRect();
		const text = findNode('text').getBoundingClientRect();
		const facts = findNode('facts').getBoundingClientRect();
		expect(contents.right).toBeLessThanOrEqual(text.left);
		expect(text.right).toBeLessThanOrEqual(facts.left);
		expect(findNode('title').getBoundingClientRect().left).toBe(text.left);
		expect(query('.article-footer').getBoundingClientRect().left).toBe(text.left);
		expect(query('.contents-below-title').checkVisibility()).toBe(false);
	});

	it('starts the facts beside the lead and the first section below it', async () => {
		await openArticle(WIDE_WIDTH, createLeadDocument(false));

		const lead = findNode('lead').getBoundingClientRect();
		const facts = findNode('facts').getBoundingClientRect();
		expect(lead.right).toBeLessThanOrEqual(facts.left);
		expect(facts.top).toBeLessThan(lead.top + lead.height / 4);
		expect(findNode('heading').getBoundingClientRect().top).toBeGreaterThanOrEqual(lead.bottom);
	});

	it.each([COMPACT_WIDTH, WIDE_WIDTH])(
		'arranges grouped content like ungrouped content at %i pixels',
		async (width) => {
			const ids = ['title', 'lead', 'facts', 'heading', 'text'];
			await openArticle(width, createLeadDocument(false));
			const ungrouped = measureNodes(ids);
			await closePage();

			await openArticle(width, createLeadDocument(true));
			expect(measureNodes(ids)).toEqual(ungrouped);
		}
	);

	it('nests subsections in the contents', async () => {
		await openArticle(WIDE_WIDTH, classicDocument);

		expect(query('.contents ol ol a').textContent.trim()).toBe('Columns');
	});

	it('links the other languages, the history and the shown version', async () => {
		await openArticle(WIDE_WIDTH, classicDocument);

		const paths = Array.from(findDetails()?.querySelectorAll('a') ?? []).map((link) =>
			link.getAttribute('href')
		);
		expect(paths).toEqual([
			'/articles/de/basalt',
			'/articles/en/overhanging-shapes/history',
			'/articles/en/overhanging-shapes/revisions/0198f2d0-0000-7000-8000-000000000020'
		]);
	});

	it('collapses the contents below the title on small screens', async () => {
		await openArticle(COMPACT_WIDTH, classicDocument);

		expect(query('.contents').checkVisibility()).toBe(false);
		const disclosure = query('.contents-below-title details');
		expect(disclosure.checkVisibility()).toBe(true);
		expect(disclosure.hasAttribute('open')).toBe(false);
		expect(findNode('facts').getBoundingClientRect().width).toBe(
			findNode('text').getBoundingClientRect().width
		);
	});
});

describe('designed article', () => {
	it('uses the classic edition only in reader view', async () => {
		await openArticle(WIDE_WIDTH, designedDocument);

		expect(document.querySelector('[data-edition="classic"]')).toBeNull();
		expect(findDetails()).toBeNull();

		query('.reader-view-toggle').click();

		await vi.waitFor(() => expect(query('.article-document').dataset.edition).toBe('classic'));
		expect(findDetails()?.checkVisibility()).toBe(true);
	});
});
