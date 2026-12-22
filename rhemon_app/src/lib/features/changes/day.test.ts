// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { createChange, createChangeArticle } from '#lib/testing/changes.ts';
import { groupChangesByDay, repeatsPreviousArticle } from './day.ts';

describe('groupChangesByDay', () => {
	it('groups consecutive changes by their UTC day', () => {
		const days = groupChangesByDay([
			createChange({ id: 'a', createdAt: '2026-12-18T23:59:00Z' }),
			createChange({ id: 'b', createdAt: '2026-12-18T00:00:00Z' }),
			createChange({ id: 'c', createdAt: '2026-12-17T23:59:59Z' })
		]);

		expect(days.map(({ day, changes }) => [day, changes.map(({ id }) => id)])).toEqual([
			['2026-12-18', ['a', 'b']],
			['2026-12-17', ['c']]
		]);
	});

	it('uses the UTC day for times with another offset', () => {
		const [day] = groupChangesByDay([createChange({ createdAt: '2026-12-18T01:30:00+03:00' })]);

		expect(day.day).toBe('2026-12-17');
	});

	it('returns nothing for no changes', () => {
		expect(groupChangesByDay([])).toEqual([]);
	});
});

describe('repeatsPreviousArticle', () => {
	it('is true only directly after a change of the same article', () => {
		const changes = [
			createChange({ id: 'a' }),
			createChange({ id: 'b' }),
			createChange({ id: 'c', article: createChangeArticle({ id: 'other' }) }),
			createChange({ id: 'd' })
		];

		expect(changes.map((_, index) => repeatsPreviousArticle(changes, index))).toEqual([
			false,
			true,
			false,
			false
		]);
	});
});
