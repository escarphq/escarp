// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { applyTransaction, type Operation } from '#lib/features/documents/operations.ts';
import { buildDocumentTree } from '#lib/features/documents/tree.ts';
import type { ArticleDocument } from '#lib/features/documents/types.ts';
import { article, createFlowArticle, heading, paragraphs, section } from './fixtures.ts';
import { listEditorRows } from './outline.ts';
import {
	canDelete,
	DocumentOutline,
	listProtectedNodes,
	planBlockMove,
	planDeletion,
	planHeadingRemoval,
	planSectionIndent,
	planSectionMove,
	planSectionOutdent
} from './structure.ts';

function apply(document: ArticleDocument, operations: Operation[] | undefined): ArticleDocument {
	if (!operations) throw new Error('The operation is not available');
	const { document: next, inverse } = applyTransaction(document, { label: '', operations });
	expect(applyTransaction(next, inverse).document).toEqual(document);
	return next;
}

function outline(document: ArticleDocument): DocumentOutline {
	return new DocumentOutline(document);
}

function listOrder(document: ArticleDocument): string[] {
	const { order } = buildDocumentTree(document);
	return order.filter((id) => document.nodes[id].type !== 'section' && id !== 'article');
}

function listLevels(document: ArticleDocument): string[] {
	return listEditorRows(document, buildDocumentTree(document)).flatMap((row) =>
		row.kind === 'heading' ? [`${row.id} ${row.level}`] : []
	);
}

describe('sections', () => {
	it('swaps a section with its neighbour and keeps its content', () => {
		const next = apply(
			createFlowArticle(),
			planSectionMove(outline(createFlowArticle()), 'use', 'up')
		);

		expect(next.nodes.article.children).toEqual(['title', 'lead', 'use', 'origin']);
		expect(planSectionMove(outline(next), 'use', 'up')).toBeUndefined();
		expect(
			apply(next, planSectionMove(outline(next), 'use', 'down')).nodes.article.children
		).toEqual(['title', 'lead', 'origin', 'use']);
	});

	it('indents a section into the one before it without changing the reading order', () => {
		const document = createFlowArticle();
		const next = apply(document, planSectionIndent(outline(document), 'use'));

		expect(listOrder(next)).toEqual(listOrder(document));
		expect(listLevels(next)).toContain('use-heading 3');
		expect(planSectionIndent(outline(document), 'origin')).toBeUndefined();
	});

	it('takes content between two sections along when it indents', () => {
		const document = createFlowArticle();
		document.nodes.between = paragraphs('between', 'Between.');
		document.nodes.article.children = ['title', 'lead', 'origin', 'between', 'use'];
		const next = apply(document, planSectionIndent(outline(document), 'use'));

		expect(next.nodes.origin.children).toEqual([
			'origin-heading',
			'origin-text',
			'depth',
			'age',
			'between',
			'use'
		]);
	});

	it('does not indent deeper than five levels', () => {
		const document = article(['title', 'a'], {
			title: heading('Title'),
			a: section('ah', 'b'),
			ah: heading('A'),
			b: section('bh', 'c'),
			bh: heading('B'),
			c: section('ch', 'd'),
			ch: heading('C'),
			d: section('dh', 'e', 'f'),
			dh: heading('D'),
			e: section('eh'),
			eh: heading('E'),
			f: section('fh'),
			fh: heading('F')
		});

		expect(planSectionIndent(outline(document), 'f')).toBeUndefined();
	});

	it('outdents a section and lets the following ones stay below it', () => {
		const document = createFlowArticle();
		const next = apply(document, planSectionOutdent(outline(document), 'depth'));

		expect(listOrder(next)).toEqual(listOrder(document));
		expect(next.nodes.article.children).toEqual(['title', 'lead', 'origin', 'depth', 'use']);
		expect(next.nodes.depth.children).toEqual(['depth-heading', 'depth-text', 'age']);
		expect(planSectionOutdent(outline(document), 'origin')).toBeUndefined();
	});

	it('removes a heading and keeps the content in place', () => {
		const document = createFlowArticle();
		const next = apply(document, planHeadingRemoval(outline(document), 'age'));

		expect(listOrder(next)).toEqual(listOrder(document).filter((id) => id !== 'age-heading'));
		expect(next.nodes.depth.children).toEqual(['depth-heading', 'depth-text', 'age-text']);

		const first = apply(document, planHeadingRemoval(outline(document), 'origin'));
		expect(first.nodes.article.children).toEqual([
			'title',
			'lead',
			'origin-text',
			'depth',
			'age',
			'use'
		]);
	});
});

describe('blocks', () => {
	it('moves a block across section borders in reading order', () => {
		const document = createFlowArticle();
		const up = apply(document, planBlockMove(outline(document), 'use-text', 'up'));

		expect(up.nodes.age.children).toEqual(['age-heading', 'age-text', 'use-text']);
		expect(up.nodes.use.children).toEqual(['use-heading']);

		const down = apply(document, planBlockMove(outline(document), 'lead', 'down'));
		expect(down.nodes.origin.children).toEqual([
			'origin-heading',
			'lead',
			'origin-text',
			'depth',
			'age'
		]);
	});

	it('never moves a block above the title or past the end', () => {
		const document = createFlowArticle();

		expect(planBlockMove(outline(document), 'lead', 'up')).toBeUndefined();
		expect(planBlockMove(outline(document), 'use-text', 'down')).toBeUndefined();
		expect(planBlockMove(outline(document), 'title', 'down')).toBeUndefined();
	});

	it('passes neighbouring uneditable elements in one step', () => {
		const document = article(['title', 'shape', 'chart', 'lead'], {
			title: heading('Title'),
			shape: { type: 'shape', shape: 'rectangle', fill: '#111111' },
			chart: { type: 'hologram' },
			lead: paragraphs('lead', 'Lead.')
		});
		const next = apply(document, planBlockMove(outline(document), 'lead', 'up'));

		expect(next.nodes.article.children).toEqual(['title', 'lead', 'shape', 'chart']);
	});

	it('leaves the content of groups where Studio put it', () => {
		const document = article(['title', 'group', 'lead'], {
			title: heading('Title'),
			group: { type: 'group', children: ['inner'] },
			inner: paragraphs('inner', 'Inner.'),
			lead: paragraphs('lead', 'Lead.')
		});

		expect(planBlockMove(outline(document), 'inner', 'down')).toBeUndefined();
		expect(
			apply(document, planBlockMove(outline(document), 'lead', 'up')).nodes.article.children
		).toEqual(['title', 'lead', 'group']);
	});
});

describe('deletion', () => {
	it('deletes a section with all of its content', () => {
		const document = createFlowArticle();
		const next = apply(document, planDeletion(outline(document), 'origin'));

		expect(Object.keys(next.nodes)).toEqual([
			'article',
			'title',
			'lead',
			'use',
			'use-heading',
			'use-text'
		]);
	});

	it.each([
		['an unknown element', { type: 'hologram' }],
		['a shape', { type: 'shape', shape: 'ellipse', fill: '#111111' }],
		['a group', { type: 'group', children: [] }],
		[
			'unknown text blocks',
			{ type: 'text', blocks: [{ id: 'poem', type: 'poem', verses: ['a'] }] }
		],
		[
			'unknown inline content',
			{
				type: 'text',
				blocks: [{ id: 'block', type: 'paragraph', content: [{ type: 'formula' }] }]
			}
		]
	])('refuses to delete a section that holds %s', (_name, node) => {
		const document = createFlowArticle();
		document.nodes.held = node;
		document.nodes.depth.children = ['depth-heading', 'depth-text', 'held'];

		expect(listProtectedNodes(outline(document), 'origin')).toEqual(['held']);
		expect(canDelete(outline(document), 'origin')).toBe(false);
		expect(canDelete(outline(document), 'held')).toBe(false);
		expect(canDelete(outline(document), 'use')).toBe(true);
	});

	it('never deletes the title or the heading of a section on its own', () => {
		const document = createFlowArticle();

		expect(canDelete(outline(document), 'title')).toBe(false);
		expect(canDelete(outline(document), 'use-heading')).toBe(false);
		expect(canDelete(outline(document), 'article')).toBe(false);
	});
});

describe('rows', () => {
	it('lists the elements in reading order and joins neighbouring uneditable ones', () => {
		const document = article(['title', 'shape', 'chart', 'group', 'use'], {
			title: heading('Title'),
			shape: { type: 'shape', shape: 'rectangle', fill: '#111111' },
			chart: { type: 'hologram' },
			group: { type: 'group', children: ['inner'] },
			inner: paragraphs('inner', 'Inner.'),
			use: section('use-heading', 'gone'),
			'use-heading': heading('Use'),
			gone: { type: 'redacted' }
		});

		expect(
			listEditorRows(document, buildDocumentTree(document)).map((row) => [
				row.kind,
				row.kind === 'uneditable' ? row.ids : row.id,
				row.grouped
			])
		).toEqual([
			['heading', 'title', false],
			['uneditable', ['shape', 'chart', 'group'], false],
			['text', 'inner', true],
			['heading', 'use-heading', false],
			['redacted', 'gone', false]
		]);
	});
});

describe('canvas locks', () => {
	function lock(document: ArticleDocument, id: string): ArticleDocument {
		return {
			...document,
			nodes: { ...document.nodes, [id]: { ...document.nodes[id], locked: true } }
		};
	}

	it('keeps locked units in place and undeletable but leaves their text editable', () => {
		const document = lock(createFlowArticle(), 'lead');
		const locked = outline(document);

		expect(planBlockMove(locked, 'lead', 'down')).toBeUndefined();
		expect(canDelete(locked, 'lead')).toBe(false);
		expect(planBlockMove(locked, 'origin-text', 'up')).toBeDefined();
		expect(listEditorRows(document, buildDocumentTree(document))[1]).toMatchObject({
			kind: 'text',
			id: 'lead'
		});
	});

	it('protects locked sections and sections that hold locked elements', () => {
		const sectionLocked = outline(lock(createFlowArticle(), 'use'));
		const childLocked = outline(lock(createFlowArticle(), 'age-text'));

		expect(planSectionMove(sectionLocked, 'use', 'up')).toBeUndefined();
		expect(planBlockMove(sectionLocked, 'use-text', 'up')).toBeUndefined();
		expect(canDelete(childLocked, 'origin')).toBe(false);
		expect(planHeadingRemoval(childLocked, 'age')).toBeUndefined();
		expect(planSectionIndent(sectionLocked, 'use')).toBeUndefined();
	});
});
