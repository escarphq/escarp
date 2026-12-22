// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import type { RevisionInfo } from './api.ts';
import { groupRevisionsByMonth } from './revision-months.ts';

function createRevision(id: string, createdAt: string): RevisionInfo {
	return { id, parentId: null, author: null, summary: '', createdAt };
}

describe('groupRevisionsByMonth', () => {
	it('groups revisions by their month in UTC and keeps the order', () => {
		const months = groupRevisionsByMonth([
			createRevision('c', '2027-01-01T00:30:00+01:00'),
			createRevision('b', '2026-12-01T00:00:00Z'),
			createRevision('a', '2025-12-31T23:59:59Z')
		]);

		expect(months.map(({ month, revisions }) => [month, revisions.map(({ id }) => id)])).toEqual([
			['2026-12', ['c', 'b']],
			['2025-12', ['a']]
		]);
	});
});
