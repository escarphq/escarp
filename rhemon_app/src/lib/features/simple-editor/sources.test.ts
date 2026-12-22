// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { article, heading, text } from './fixtures.ts';
import { numberSources } from './sources.ts';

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

describe('source numbers', () => {
	it('numbers sources in the order they are cited', () => {
		expect([...numberSources(createCitedArticle())]).toEqual([
			['book', 1],
			['web', 2]
		]);
	});
});
