// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { applyTransaction } from '#lib/features/documents/operations.ts';
import { buildDocumentTree } from '#lib/features/documents/tree.ts';
import type { ArticleDocument, Frame } from '#lib/features/documents/types.ts';
import {
	article,
	createCounter,
	createFlowArticle,
	heading,
	paragraphs,
	section
} from './fixtures.ts';
import {
	canInsertSubsection,
	createFactsInsertion,
	createTextInsertion,
	isEmptyText,
	planInsertion,
	planJoin,
	planSectionInsertion,
	type InsertionPlan
} from './insertion.ts';

function apply(document: ArticleDocument, plan: InsertionPlan | undefined): ArticleDocument {
	if (!plan) throw new Error('Nothing was planned');
	const { operations } = plan;
	const { document: next, inverse } = applyTransaction(document, { label: '', operations });
	expect(applyTransaction(next, inverse).document).toEqual(document);
	return next;
}

function listTexts(document: ArticleDocument): string[] {
	return buildDocumentTree(document).order.flatMap((id) => {
		const node = document.nodes[id];
		if (node.type === 'heading') return [`# ${JSON.stringify(node.content)}`];
		if (node.type !== 'text') return [];
		return (node.blocks as { content: { text: string }[] }[]).map(
			({ content }) => content[0]?.text ?? ''
		);
	});
}

const frame = (y: number, z: number): Frame => ({ x: 64, y, width: 600, height: 80, z });

function createDesignedArticle(): ArticleDocument {
	return article(
		['title', 'lead', 'use'],
		{
			title: heading('Granite', { wide: frame(64, 0), compact: frame(10, 0) }),
			lead: {
				...paragraphs('lead', 'One.', 'Two.'),
				frames: { wide: frame(200, 1), compact: frame(100, 1) }
			},
			use: section('use-heading', 'use-text'),
			'use-heading': heading('Use', { wide: frame(300, 2), compact: frame(200, 2) }),
			'use-text': {
				...paragraphs('use-text', 'Text.'),
				frames: { wide: frame(400, 3), compact: frame(300, 3) }
			}
		},
		{
			layouts: {
				wide: { mode: 'free', width: 1200, height: 800 },
				compact: { mode: 'free', width: 400, height: 800 }
			}
		}
	);
}

describe('inserting an element', () => {
	it('splits the text after the current paragraph', () => {
		const document = createFlowArticle();
		const createId = createCounter();
		const insertion = createFactsInsertion('Insert', createId);
		const next = apply(
			document,
			planInsertion(document, insertion, { rowId: 'lead', blockIndex: 0 }, createId)
		);
		const [title, lead, facts, rest] = next.nodes.article.children as string[];

		expect([title, lead]).toEqual(['title', 'lead']);
		expect(next.nodes[facts].type).toBe('facts');
		expect(next.nodes.lead.blocks).toEqual((document.nodes.lead.blocks as unknown[]).slice(0, 1));
		expect(next.nodes[rest].blocks).toEqual((document.nodes.lead.blocks as unknown[]).slice(1));
	});

	it('keeps a text whole when a part of it cannot move to another element', () => {
		const document = createFlowArticle();
		const blocks = document.nodes.lead.blocks as unknown[];
		blocks[2] = { id: 'poem', type: 'poem', verses: ['a'] };
		const createId = createCounter();
		const insertion = createFactsInsertion('Insert', createId);
		const next = apply(
			document,
			planInsertion(document, insertion, { rowId: 'lead', blockIndex: 0 }, createId)
		);

		expect(next.nodes.lead).toBe(document.nodes.lead);
		expect(next.nodes.article.children).toEqual([
			'title',
			'lead',
			insertion.nodeId,
			'origin',
			'use'
		]);
	});

	it('goes below the title, below a heading and to the end of the last section', () => {
		const document = createFlowArticle();
		const insertAt = (rowId: string | undefined) => {
			const createId = createCounter();
			const insertion = createTextInsertion('Insert', createId);
			return apply(document, planInsertion(document, insertion, { rowId }, createId));
		};

		expect((insertAt('title').nodes.article.children as string[])[1]).toBe('new-1');
		expect((insertAt('use-heading').nodes.use.children as string[])[1]).toBe('new-1');
		expect((insertAt(undefined).nodes.use.children as string[]).at(-1)).toBe('new-1');
	});

	it('goes after the outermost group, never into it', () => {
		const document = article(['title', 'group'], {
			title: heading('Title'),
			group: { type: 'group', children: ['inner'] },
			inner: paragraphs('inner', 'Inner.')
		});
		const createId = createCounter();
		const insertion = createTextInsertion('Insert', createId);
		const next = apply(
			document,
			planInsertion(document, insertion, { rowId: 'inner', blockIndex: 0 }, createId)
		);

		expect(next.nodes.article.children).toEqual(['title', 'group', insertion.nodeId]);
		expect(next.nodes.inner).toBe(document.nodes.inner);
	});

	it('gives new elements a frame in every free layout and moves nothing', () => {
		const document = createDesignedArticle();
		const createId = createCounter();
		const insertion = createFactsInsertion('Insert', createId);
		const next = apply(
			document,
			planInsertion(document, insertion, { rowId: 'lead', blockIndex: 0 }, createId)
		);
		const { frames } = next.nodes[insertion.nodeId] as { frames: Record<string, Frame> };

		expect(Object.keys(frames).sort()).toEqual(['compact', 'wide']);
		expect(frames.wide.y).toBeGreaterThanOrEqual(480);
		expect(frames.compact.y).toBeGreaterThanOrEqual(380);
		expect(next.nodes.article.children).toEqual(['title', 'lead', insertion.nodeId, 'use']);
		for (const id of ['title', 'lead', 'use-heading', 'use-text']) {
			expect(next.nodes[id]).toBe(document.nodes[id]);
		}
	});
});

describe('inserting a section', () => {
	it('takes over the content that follows, like a heading in a text', () => {
		const document = createFlowArticle();
		const plan = planSectionInsertion(
			document,
			'Insert',
			'section',
			{ rowId: 'lead', blockIndex: 1 },
			createCounter()
		);
		const next = apply(document, plan);

		expect(next.nodes.article.children).toEqual(['title', 'lead', plan?.nodeId, 'origin', 'use']);
		expect(listTexts(next).filter((entry) => !entry.startsWith('#'))).toEqual(
			listTexts(document).filter((entry) => !entry.startsWith('#'))
		);
	});

	it('splits a section into two of the same level', () => {
		const document = createFlowArticle();
		const plan = planSectionInsertion(
			document,
			'Insert',
			'section',
			{ rowId: 'origin-text' },
			createCounter()
		);
		const next = apply(document, plan);
		const id = plan?.nodeId ?? '';

		expect(next.nodes.article.children).toEqual(['title', 'lead', 'origin', id, 'use']);
		expect(next.nodes.origin.children).toEqual(['origin-heading', 'origin-text']);
		expect((next.nodes[id].children as string[]).slice(1)).toEqual(['depth', 'age']);
	});

	it('nests a subsection and gives it a paragraph to start with', () => {
		const document = createFlowArticle();
		const plan = planSectionInsertion(
			document,
			'Insert',
			'subsection',
			{ rowId: 'use-text' },
			createCounter()
		);
		const next = apply(document, plan);
		const id = plan?.nodeId ?? '';
		const [headingId, textId] = next.nodes[id].children as string[];

		expect(next.nodes.use.children).toEqual(['use-heading', 'use-text', id]);
		expect(next.nodes[headingId]).toEqual({ type: 'heading', content: [] });
		expect(isEmptyText(next.nodes[textId])).toBe(true);
	});

	it('gives the heading and the paragraph frames in a designed article', () => {
		const document = createDesignedArticle();
		const plan = planSectionInsertion(
			document,
			'Insert',
			'section',
			{ rowId: 'use-text' },
			createCounter()
		);
		const next = apply(document, plan);

		for (const id of next.nodes[plan?.nodeId ?? ''].children as string[]) {
			expect(Object.keys(next.nodes[id].frames as object).sort()).toEqual(['compact', 'wide']);
		}
		expect(next.nodes.lead).toBe(document.nodes.lead);
	});

	it('offers subsections only inside sections that may nest further', () => {
		const document = createFlowArticle();

		expect(canInsertSubsection(document, { rowId: 'lead' }, 5)).toBe(false);
		expect(canInsertSubsection(document, { rowId: 'use-text' }, 5)).toBe(true);
		expect(canInsertSubsection(document, { rowId: 'depth-text' }, 2)).toBe(false);
	});
});

describe('joining texts', () => {
	it('joins two neighbouring texts of a flowing article', () => {
		const document = createFlowArticle();
		document.nodes.more = paragraphs('more', 'More.');
		document.nodes.article.children = ['title', 'lead', 'more', 'origin', 'use'];
		const operations = planJoin(document, 'more');
		const next = apply(document, operations && { operations, nodeId: 'lead' });

		expect(next.nodes.article.children).toEqual(['title', 'lead', 'origin', 'use']);
		expect(next.nodes.lead.blocks).toHaveLength(4);
		expect(planJoin(document, 'lead')).toBeUndefined();
	});
});
