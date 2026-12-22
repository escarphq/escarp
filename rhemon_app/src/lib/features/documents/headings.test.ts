// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { deriveHeadingLevels, findArticleTitle, listContents } from './headings.ts';
import { buildDocumentTree } from './tree.ts';
import type { ArticleDocument, DocumentNode } from './types.ts';

function createDocument(nodes: Record<string, DocumentNode>): ArticleDocument {
	return { schema: 1, root: 'article', nodes, sources: {} };
}

function heading(text: string): DocumentNode {
	return { type: 'heading', content: [{ type: 'text', text }] };
}

function nestedSections(depth: number): Record<string, DocumentNode> {
	const nodes: Record<string, DocumentNode> = {};
	for (let level = 1; level <= depth; level++) {
		const children = [`heading-${level}`];
		if (level < depth) children.push(`section-${level + 1}`);
		nodes[`section-${level}`] = { type: 'section', children };
		nodes[`heading-${level}`] = heading(`Level ${level}`);
	}
	return nodes;
}

describe('deriveHeadingLevels', () => {
	it('makes the title h1 and derives section levels from their depth', () => {
		const document = createDocument({
			article: { type: 'article', children: ['title', 'section-1'] },
			title: heading('Title'),
			...nestedSections(3)
		});

		const levels = deriveHeadingLevels(document, buildDocumentTree(document));

		expect(Object.fromEntries(levels)).toEqual({
			title: 1,
			'heading-1': 2,
			'heading-2': 3,
			'heading-3': 4
		});
	});

	it('never goes below h6', () => {
		const document = createDocument({
			article: { type: 'article', children: ['title', 'section-1'] },
			title: heading('Title'),
			...nestedSections(6)
		});

		const levels = deriveHeadingLevels(document, buildDocumentTree(document));

		expect(levels.get('heading-5')).toBe(6);
		expect(levels.get('heading-6')).toBe(6);
	});

	it('keeps a single h1 and ignores unknown containers when counting depth', () => {
		const document = createDocument({
			article: { type: 'article', children: ['title', 'stray', 'group'] },
			title: heading('Title'),
			stray: heading('Stray'),
			group: { type: 'group', children: ['section'] },
			section: { type: 'section', children: ['section-heading'] },
			'section-heading': heading('Section')
		});

		const levels = deriveHeadingLevels(document, buildDocumentTree(document));

		expect(levels.get('title')).toBe(1);
		expect(levels.get('stray')).toBe(2);
		expect(levels.get('section-heading')).toBe(2);
	});
});

describe('listContents', () => {
	it('lists top-level sections with their plain heading text', () => {
		const document = createDocument({
			article: { type: 'article', children: ['title', 'group', 'section-1'] },
			title: heading('Title'),
			group: { type: 'group', children: ['wrapped'] },
			wrapped: { type: 'section', children: ['wrapped-heading'] },
			'wrapped-heading': {
				type: 'heading',
				content: [
					{ type: 'text', text: 'Wrapped ' },
					{ type: 'text', text: 'section', marks: [{ type: 'emphasis' }] }
				]
			},
			...nestedSections(2)
		});

		const contents = listContents(document, buildDocumentTree(document));

		expect(contents).toEqual([
			{ headingId: 'wrapped-heading', title: 'Wrapped section', removed: false },
			{ headingId: 'heading-1', title: 'Level 1', removed: false }
		]);
	});

	it('lists subsections in reading order down to the requested depth', () => {
		const document = createDocument({
			article: { type: 'article', children: ['title', 'section-1'] },
			title: heading('Title'),
			...nestedSections(3)
		});

		const contents = listContents(document, buildDocumentTree(document), 2);

		expect(contents.map(({ headingId }) => headingId)).toEqual(['heading-1', 'heading-2']);
	});

	it('marks headings that consist only of a redaction as removed', () => {
		const document = createDocument({
			article: { type: 'article', children: ['title', 'only', 'partial', 'blank'] },
			title: heading('Title'),
			only: { type: 'section', children: ['only-heading'] },
			'only-heading': { type: 'heading', content: [{ type: 'redaction' }] },
			partial: { type: 'section', children: ['partial-heading'] },
			'partial-heading': {
				type: 'heading',
				content: [{ type: 'text', text: 'Kept ' }, { type: 'redaction' }]
			},
			blank: { type: 'section', children: ['blank-heading'] },
			'blank-heading': { type: 'heading', content: [{ type: 'text', text: ' ' }] }
		});

		const contents = listContents(document, buildDocumentTree(document));

		expect(contents).toEqual([
			{ headingId: 'only-heading', title: '', removed: true },
			{ headingId: 'partial-heading', title: 'Kept', removed: false },
			{ headingId: 'blank-heading', title: '', removed: false }
		]);
	});
});

describe('findArticleTitle', () => {
	it('reads the plain text of the root heading', () => {
		const document = createDocument({
			article: { type: 'article', children: ['title', 'text'] },
			title: heading('Granite'),
			text: { type: 'text', blocks: [] }
		});

		expect(findArticleTitle(document, buildDocumentTree(document))).toBe('Granite');
	});

	it('returns an empty title when the article does not start with a heading', () => {
		const document = createDocument({
			article: { type: 'article', children: ['text'] },
			text: { type: 'text', blocks: [] }
		});

		expect(findArticleTitle(document, buildDocumentTree(document))).toBe('');
	});
});
