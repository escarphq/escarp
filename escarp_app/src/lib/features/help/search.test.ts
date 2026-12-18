// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import type { ArticleDocument } from '#lib/features/documents/types.ts';
import { findMatchingDocuments } from './search.ts';

function createDocument(title: string, text: string): { title: string; document: ArticleDocument } {
	return {
		title,
		document: {
			schema: 1,
			root: 'root',
			nodes: {
				root: { type: 'article', children: ['title', 'text'] },
				title: { type: 'heading', content: [{ type: 'text', text: title }] },
				text: {
					type: 'text',
					blocks: [
						{
							id: 'list',
							type: 'list',
							ordered: false,
							items: [{ id: 'item', content: [{ type: 'text', text }] }]
						}
					]
				}
			},
			sources: {}
		}
	};
}

const DOCUMENTS = [
	createDocument('Create an account', 'Choose a password and confirm your e-mail.'),
	createDocument('Change your password', 'Open the Café settings.')
];

function searchTitles(query: string): string[] {
	return findMatchingDocuments(DOCUMENTS, query).map(({ title }) => title);
}

describe('findMatchingDocuments', () => {
	it('ranks title matches before matches in the text', () => {
		expect(searchTitles('password')).toEqual(['Change your password', 'Create an account']);
	});

	it('requires every term', () => {
		expect(searchTitles('password account')).toEqual(['Create an account']);
		expect(searchTitles('password unknown')).toEqual([]);
	});

	it('ignores case, accents and punctuation', () => {
		expect(searchTitles('CAFE')).toEqual(['Change your password']);
		expect(searchTitles('“e-mail”')).toEqual(['Create an account']);
	});

	it('finds nothing without a search term', () => {
		expect(searchTitles('')).toEqual([]);
		expect(searchTitles(' ?! ')).toEqual([]);
	});
});
