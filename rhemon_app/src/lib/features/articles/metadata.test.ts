// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import type { ArticleDocument } from '#lib/features/documents/types.ts';
import { describeArticle } from './metadata.ts';

function paragraph(id: string, text: string) {
	return { id, type: 'paragraph', content: [{ type: 'text', text }] };
}

function documentWith(nodes: ArticleDocument['nodes'], children: string[]): ArticleDocument {
	return {
		schema: 1,
		root: 'root',
		nodes: { root: { type: 'article', children }, ...nodes },
		sources: {}
	};
}

describe('describeArticle', () => {
	it('uses the first paragraph in reading order', () => {
		const document = documentWith(
			{
				heading: { type: 'heading', content: [{ type: 'text', text: 'Title' }] },
				empty: { type: 'text', blocks: [paragraph('blank', '   ')] },
				body: {
					type: 'text',
					blocks: [
						{ id: 'list', type: 'list', ordered: false, items: [] },
						paragraph('first', 'Lake  Baikal is\na rift lake.'),
						paragraph('second', 'Second paragraph.')
					]
				}
			},
			['heading', 'empty', 'body']
		);

		expect(describeArticle(document)).toBe('Lake Baikal is a rift lake.');
	});

	it('shortens long paragraphs at a word boundary', () => {
		const text = `${'word '.repeat(40)}end.`;
		const document = documentWith({ body: { type: 'text', blocks: [paragraph('p', text)] } }, [
			'body'
		]);

		const description = describeArticle(document);

		expect(Array.from(description).length).toBeLessThanOrEqual(160);
		expect(description).toMatch(/word…$/);
	});

	it('returns an empty description without paragraphs', () => {
		expect(describeArticle(documentWith({}, []))).toBe('');
	});
});
