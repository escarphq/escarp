// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import type { CslItem } from '#lib/features/documents/types.ts';
import {
	applySourceForm,
	createSourceItem,
	findSourceProblems,
	readSourceForm
} from './source-form.ts';

describe('the source form', () => {
	const item: CslItem = {
		type: 'article-journal',
		title: 'On granite',
		author: [{ family: 'Curie', given: 'Marie', suffix: 'Dr' }, { literal: 'Rock Society' }],
		issued: { 'date-parts': [['2020', 4]], season: 2 },
		volume: 12,
		note: 'kept'
	};

	it('returns the same item when nothing changes', () => {
		expect(applySourceForm(item, 'article-journal', readSourceForm(item))).toEqual(item);
	});

	it('changes only the edited fields', () => {
		const values = { ...readSourceForm(item), page: ' 3–9 ', doi: 'https://doi.org/10.1000/abc' };
		values.authors += '\nHopper, Grace';

		expect(applySourceForm(item, 'article-journal', values)).toEqual({
			...item,
			author: [...(item.author ?? []), { family: 'Hopper', given: 'Grace' }],
			page: '3–9',
			DOI: '10.1000/abc'
		});
	});

	it('reads complete dates, partial dates and free text', () => {
		const issue = (issued: string) =>
			applySourceForm({ type: 'book' }, 'book', { ...readSourceForm({}), issued }).issued;

		expect(issue('2024-05-17')).toEqual({ 'date-parts': [[2024, 5, 17]] });
		expect(issue('2024')).toEqual({ 'date-parts': [[2024]] });
		expect(issue('Spring 2020')).toEqual({ literal: 'Spring 2020' });
		expect(issue('')).toBeUndefined();
	});

	it('names every field that cannot be used', () => {
		const values = {
			...readSourceForm({}),
			issued: '2024-02-30',
			url: 'javascript:alert(1)',
			doi: 'abc',
			isbn: '123'
		};

		expect(findSourceProblems({}, 'book', values)).toEqual({
			title: 'title-missing',
			issued: 'date-invalid',
			url: 'url-invalid',
			doi: 'doi-invalid',
			isbn: 'isbn-invalid'
		});
		expect(findSourceProblems(item, 'article-journal', readSourceForm(item))).toEqual({});
	});

	it('starts a web page with the date of access', () => {
		expect(createSourceItem('webpage', new Date(2026, 11, 21))).toEqual({
			type: 'webpage',
			accessed: { 'date-parts': [[2026, 12, 21]] }
		});
	});
});
