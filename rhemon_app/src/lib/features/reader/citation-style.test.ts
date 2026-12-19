// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import type { CslItem } from '#lib/features/documents/types.ts';
import { formatCitation, type CitationSegment } from './citation-style.ts';

function toText(segments: CitationSegment[]): string {
	return segments
		.map((segment) => (segment.kind === 'title' ? `_${segment.text}_` : segment.text))
		.join('');
}

describe('formatCitation', () => {
	it('formats a book with authors, year, place and publisher', () => {
		const item: CslItem = {
			type: 'book',
			title: 'Lake Baikal: Evolution and Biodiversity',
			author: [
				{ family: 'Kozhova', given: 'O. M.' },
				{ family: 'Izmest’eva', given: 'L. R.' }
			],
			issued: { 'date-parts': [[1998]] },
			publisher: 'Backhuys Publishers',
			'publisher-place': 'Leiden'
		};

		expect(toText(formatCitation(item))).toBe(
			'Kozhova, O. M.; Izmest’eva, L. R. (1998). _Lake Baikal: Evolution and Biodiversity_. Leiden: Backhuys Publishers.'
		);
	});

	it('quotes titles inside a container and links the DOI', () => {
		const segments = formatCitation({
			title: 'Two contrasting granite types: 25 years later',
			author: [{ family: 'Chappell', given: 'B. W.' }, { literal: 'White Research Group' }],
			'container-title': 'Australian Journal of Earth Sciences',
			volume: 48,
			issue: '4',
			page: '489–499',
			issued: { 'date-parts': [['2001', 5]] },
			DOI: 'https://doi.org/10.1046/j.1440-0952.2001.00882.x',
			URL: 'https://example.org/ignored'
		});

		expect(toText(segments)).toBe(
			'Chappell, B. W.; White Research Group (2001). “Two contrasting granite types: 25 years later”. _Australian Journal of Earth Sciences_, 48(4), 489–499. https://doi.org/10.1046/j.1440-0952.2001.00882.x.'
		);
		expect(segments).toContainEqual({
			kind: 'link',
			text: 'https://doi.org/10.1046/j.1440-0952.2001.00882.x',
			href: 'https://doi.org/10.1046/j.1440-0952.2001.00882.x'
		});
	});

	it('starts with the title when there are no authors and adds the access date', () => {
		expect(
			toText(
				formatCitation({
					title: 'Lake Baikal',
					'container-title': 'UNESCO World Heritage Centre',
					URL: 'https://whc.unesco.org/en/list/754',
					accessed: { 'date-parts': [[2026, 3, 7]] }
				})
			)
		).toBe(
			'“Lake Baikal”. _UNESCO World Heritage Centre_. https://whc.unesco.org/en/list/754 (accessed 2026-03-07).'
		);
	});

	it('marks editors and does not repeat sentence punctuation', () => {
		expect(
			toText(
				formatCitation({
					title: 'Is granite unique?',
					editor: [{ family: 'Le Maitre', given: 'R. W.' }, { family: 'Streckeisen' }],
					publisher: 'Cambridge University Press'
				})
			)
		).toBe(
			'Le Maitre, R. W.; Streckeisen (eds.). _Is granite unique?_ Cambridge University Press.'
		);
	});

	it('renders unsafe URLs as plain text', () => {
		const segments = formatCitation({ title: 'Notes', URL: 'javascript:alert(1)' });

		expect(segments.some((segment) => segment.kind === 'link')).toBe(false);
		expect(toText(segments)).toBe('_Notes_. javascript:alert(1).');
	});

	it('handles missing and malformed fields', () => {
		expect(formatCitation({})).toEqual([]);
		expect(
			toText(
				formatCitation({
					issued: { literal: 'circa 1850' },
					author: 'Anonymous'
				} as unknown as CslItem)
			)
		).toBe('circa 1850.');
		expect(toText(formatCitation({ title: '  ', 'container-title': 'Journal', page: 12 }))).toBe(
			'_Journal_, 12.'
		);
	});
});
