// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import {
	buildApiSearch,
	buildPageSearch,
	hasActiveFilters,
	NO_FILTERS,
	readReportFilters
} from './filters.ts';

const CURSOR = '0198f2d0-0000-7000-8000-000000000001';

describe('readReportFilters', () => {
	it('reads the status', () => {
		expect(readReportFilters('?status=in_review', false).status).toBe('in_review');
	});

	it('drops an unknown status', () => {
		expect(readReportFilters('?status=archived', false)).toEqual(NO_FILTERS);
	});

	it('ignores the extended filters while the extended contract is off', () => {
		const filters = readReportFilters('?status=closed&category=privacy&assigned_to=me', false);
		expect(filters).toEqual({ ...NO_FILTERS, status: 'closed' });
	});

	it('reads the extended filters when enabled', () => {
		expect(
			readReportFilters('?category=privacy&urgency=urgent&assigned_to=none&target_type=media', true)
		).toEqual({
			status: null,
			category: 'privacy',
			urgency: 'urgent',
			assignedTo: 'none',
			targetType: 'media'
		});
	});

	it('rejects invalid extended values', () => {
		expect(
			readReportFilters('?category=x&urgency=y&assigned_to=a%20b&target_type=z', true)
		).toEqual(NO_FILTERS);
	});
});

describe('buildApiSearch', () => {
	it('sends the status, the cursor and the page size only', () => {
		const filters = { ...NO_FILTERS, status: 'decided' as const, category: 'privacy' as const };
		expect(buildApiSearch(filters, CURSOR, false)).toBe(
			`?status=decided&cursor=${CURSOR}&limit=50`
		);
	});

	it('sends no filter on the first page of an unfiltered list', () => {
		expect(buildApiSearch(NO_FILTERS, null, false)).toBe('?limit=50');
	});

	it('sends the extended filters under their contract names', () => {
		const filters = {
			status: null,
			category: 'copyright' as const,
			urgency: 'normal' as const,
			assignedTo: 'me',
			targetType: 'article' as const
		};
		expect(buildApiSearch(filters, null, true)).toBe(
			'?category=copyright&urgency=normal&assigned_to=me&target_type=article&limit=50'
		);
	});
});

describe('buildPageSearch', () => {
	it('is empty without filters', () => {
		expect(buildPageSearch(NO_FILTERS, true)).toBe('');
	});

	it('round-trips through the reader', () => {
		const filters = { ...NO_FILTERS, status: 'received' as const, assignedTo: 'ada' };
		expect(readReportFilters(buildPageSearch(filters, true), true)).toEqual(filters);
	});
});

describe('hasActiveFilters', () => {
	it('detects filters', () => {
		expect(hasActiveFilters(NO_FILTERS)).toBe(false);
		expect(hasActiveFilters({ ...NO_FILTERS, urgency: 'urgent' })).toBe(true);
	});
});
