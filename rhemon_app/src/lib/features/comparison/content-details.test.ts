// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import {
	createChangeBody,
	createComparisonBody,
	createTextFragment
} from '#lib/testing/comparison-fixtures.ts';
import { readComparison } from './api.ts';
import { describeContentDetails } from './content-details.ts';

const SAME_TEXT = [{ operation: 'equal', kind: 'text', text: 'Granite' }];

function describeChange(before: unknown, after: unknown, text: unknown = SAME_TEXT) {
	const body = createComparisonBody([createChangeBody({ before, after, text })]);
	const change = readComparison(body)?.changes[0];
	if (!change) throw new Error('The change is invalid');
	return describeContentDetails(change);
}

function createCitedFragment(...sources: string[]) {
	const content = sources.map((source) => ({ type: 'citation', id: source, sources: [source] }));
	return { type: 'text', blocks: [{ type: 'paragraph', id: 'block', content }] };
}

describe('describeContentDetails', () => {
	it('recognizes a change of formatting only', () => {
		const details = describeChange(
			createTextFragment('Granite'),
			createTextFragment('Granite', [{ type: 'strong' }])
		);

		expect(details.onlyFormatting).toBe(true);
	});

	it('names changed link targets instead of calling them formatting', () => {
		const details = describeChange(
			createTextFragment('Granite', [{ type: 'link', href: 'https://good.example/' }]),
			createTextFragment('Granite', [{ type: 'link', href: 'https://spam.example/' }])
		);

		expect(details).toMatchObject({
			addedLinks: ['https://spam.example/'],
			removedLinks: ['https://good.example/'],
			onlyFormatting: false
		});
	});

	it('lists added and removed citations once per use', () => {
		const details = describeChange(createCitedFragment('a', 'b'), createCitedFragment('b', 'b'));

		expect(details.addedCitations.map(({ sources }) => sources)).toEqual([['b']]);
		expect(details.removedCitations.map(({ sources }) => sources)).toEqual([['a']]);
	});

	it('states what changed about an image', () => {
		const details = describeChange(
			{ type: 'figure', media: 'old', alt: 'Granite' },
			{ type: 'figure', media: 'new', alt: 'Granite' }
		);

		expect(details).toMatchObject({
			imageReplaced: true,
			altChanged: false,
			captionChanged: false,
			onlyFormatting: false,
			onlyOther: false
		});
	});
});
