// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import type { ArticleDocument } from '#lib/features/documents/types.ts';
import { findMatchingDocuments } from './search.ts';

interface HelpDocumentFixture {
	title: string;
	document: ArticleDocument;
}

function createDocument(title: string, heading: string, text: string): HelpDocumentFixture {
	return {
		title,
		document: {
			schema: 1,
			root: 'root',
			nodes: {
				root: { type: 'article', children: ['title', 'section'] },
				title: { type: 'heading', content: [{ type: 'text', text: title }] },
				section: { type: 'section', children: ['heading', 'text'] },
				heading: { type: 'heading', content: [{ type: 'text', text: heading }] },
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
	createDocument('Create an account', 'Sign up', 'Choose a password and confirm your e-mail.'),
	createDocument('Change your password', 'Settings', 'Open the Café settings.')
];

function searchTitles(query: string, documents = DOCUMENTS): string[] {
	return findMatchingDocuments(documents, query, 'en').map(({ title }) => title);
}

describe('findMatchingDocuments', () => {
	it('ranks titles before headings and headings before text', () => {
		const documents = [
			createDocument('Accounts', 'Sign up', 'Choose a license.'),
			createDocument('Images', 'Choose a license', 'Credit the creator.'),
			createDocument('The license of an article', 'Reuse', 'Credit the authors.')
		];

		expect(searchTitles('license', documents)).toEqual([
			'The license of an article',
			'Images',
			'Accounts'
		]);
	});

	it('orders equally relevant documents by title regardless of their input order', () => {
		const documents = [
			createDocument('Über sessions', 'Sessions', 'Sessions'),
			createDocument('Zones', 'Sessions', 'Text'),
			createDocument('account sessions', 'Overview', 'Text'),
			createDocument('Browsers', 'Sessions', 'Sessions')
		];
		const expected = ['account sessions', 'Über sessions', 'Browsers', 'Zones'];

		expect(searchTitles('sessions', documents)).toEqual(expected);
		expect(searchTitles('sessions', documents.toReversed())).toEqual(expected);
	});

	it('rates every search term by its best match', () => {
		const documents = [
			createDocument('Accounts', 'Password', 'Reset your password.'),
			createDocument('Browsers', 'Reset a password', 'Text'),
			createDocument('Password', 'Overview', 'Reset it.'),
			createDocument('Passwords', 'Reset', 'Text'),
			createDocument('Reset a password', 'Overview', 'Text')
		];

		expect(searchTitles('reset password', documents)).toEqual([
			'Reset a password',
			'Passwords',
			'Password',
			'Browsers',
			'Accounts'
		]);
	});

	it('requires every term', () => {
		expect(searchTitles('password account')).toEqual(['Create an account']);
		expect(searchTitles('password unknown')).toEqual([]);
	});

	it('ignores case, accents and punctuation', () => {
		expect(searchTitles('CAFE')).toEqual(['Change your password']);
		expect(searchTitles('“e-mail”')).toEqual(['Create an account']);
	});

	it('treats ß like ss', () => {
		const documents = [createDocument('Schließen', 'Überblick', 'Text')];

		expect(searchTitles('schliessen', documents)).toEqual(['Schließen']);
		expect(searchTitles('SCHLIEẞEN', documents)).toEqual(['Schließen']);
	});

	it('finds nothing without a search term', () => {
		expect(searchTitles('')).toEqual([]);
		expect(searchTitles(' ?! ')).toEqual([]);
	});
});
