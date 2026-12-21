// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { createListAddress, createWizardAddress, readCaseReferenceFilter } from './list-address.ts';

const ARTICLE_ID = '0198f2d0-0000-7000-8000-000000000010';

describe('the address of the removal list', () => {
	it('reads a valid and an invalid case reference', () => {
		expect(readCaseReferenceFilter(new URLSearchParams(''))).toBeNull();
		expect(readCaseReferenceFilter(new URLSearchParams('case_reference=%20'))).toBeNull();
		expect(readCaseReferenceFilter(new URLSearchParams('case_reference=2026-000042'))).toEqual({
			text: '2026-000042',
			valid: true
		});
		expect(readCaseReferenceFilter(new URLSearchParams('case_reference=a%20b'))).toEqual({
			text: 'a b',
			valid: false
		});
	});

	it('keeps the case reference when paging', () => {
		expect(createListAddress(null, null)).toBe('/console/redactions');
		expect(createListAddress('CASE-7', 'cursor')).toBe(
			'/console/redactions?case_reference=CASE-7&before=cursor'
		);
	});

	it('prefills the removal wizard only with a valid case reference', () => {
		expect(createWizardAddress(ARTICLE_ID, '2026-000042')).toBe(
			`/console/redactions/new?article=${ARTICLE_ID}&case_reference=2026-000042`
		);
		expect(createWizardAddress(ARTICLE_ID, 'not valid')).toBe(
			`/console/redactions/new?article=${ARTICLE_ID}`
		);
		expect(createWizardAddress(ARTICLE_ID, null)).toBe(
			`/console/redactions/new?article=${ARTICLE_ID}`
		);
	});
});
