// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { applyTransaction } from '#lib/features/documents/operations.ts';
import { article, heading, text } from './fixtures.ts';
import { countCitations, numberSources, planSourceRemoval } from './sources.ts';

const cite = (id: string, ...sources: string[]) => ({ type: 'citation', id, sources });

function createCitedArticle() {
	const document = article(['title', 'lead', 'picture', 'facts'], {
		title: heading('Granite'),
		lead: {
			type: 'text',
			blocks: [
				{ id: 'a', type: 'paragraph', content: [...text('One.'), cite('c1', 'book')] },
				{
					id: 'b',
					type: 'list',
					ordered: false,
					items: [{ id: 'c', content: [...text('Two.'), cite('c2', 'web', 'book')] }]
				}
			]
		},
		picture: { type: 'figure', media: 'm', alt: 'A rock', caption: [cite('c3', 'book')] },
		facts: {
			type: 'facts',
			entries: [{ id: 'f', label: text('Kind'), value: [cite('c4', 'web')] }]
		}
	});
	document.sources = {
		book: { csl: { type: 'book', title: 'Rocks' } },
		web: { csl: { type: 'webpage', title: 'Stones' } },
		gone: { redacted: true }
	};
	return document;
}

describe('removing a source', () => {
	it('removes its citations everywhere and leaves the others alone', () => {
		const document = createCitedArticle();
		expect(countCitations(document, 'book')).toBe(3);
		const operations = planSourceRemoval(document, 'book') ?? [];
		const { document: next, inverse } = applyTransaction(document, { label: '', operations });

		expect(Object.keys(next.sources)).toEqual(['web', 'gone']);
		expect(next.nodes.lead.blocks).toEqual([
			{ id: 'a', type: 'paragraph', content: text('One.') },
			{
				id: 'b',
				type: 'list',
				ordered: false,
				items: [{ id: 'c', content: [...text('Two.'), cite('c2', 'web')] }]
			}
		]);
		expect(next.nodes.picture.caption).toBeUndefined();
		expect(next.nodes.facts).toBe(document.nodes.facts);
		expect(applyTransaction(next, inverse).document).toEqual(document);
	});

	it('numbers sources in the order they are cited', () => {
		expect([...numberSources(createCitedArticle())]).toEqual([
			['book', 1],
			['web', 2]
		]);
	});
});
