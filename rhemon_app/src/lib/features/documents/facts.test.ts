// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import {
	insertFactEntry,
	moveFactEntry,
	readFactEntries,
	removeFactEntry,
	replaceFactPart
} from './facts.ts';
import type { FactEntry } from './types.ts';

function entry(id: string, extra: Record<string, unknown> = {}): FactEntry {
	return { id, label: [{ type: 'text', text: id }], value: [], ...extra };
}

const ENTRIES = [entry('a'), entry('b', { note: { kept: true } }), entry('c')];

function listIds(entries: readonly FactEntry[]): string[] {
	return entries.map(({ id }) => id);
}

describe('fact entries', () => {
	it('reads entries only from fact boxes', () => {
		expect(readFactEntries({ type: 'facts', entries: ENTRIES })).toBe(ENTRIES);
		expect(readFactEntries({ type: 'text', blocks: [] })).toEqual([]);
		expect(readFactEntries(undefined)).toEqual([]);
	});

	it('inserts after a given entry or at the end', () => {
		expect(listIds(insertFactEntry(ENTRIES, entry('n'), 'a'))).toEqual(['a', 'n', 'b', 'c']);
		expect(listIds(insertFactEntry(ENTRIES, entry('n')))).toEqual(['a', 'b', 'c', 'n']);
		expect(listIds(insertFactEntry(ENTRIES, entry('n'), 'missing'))).toEqual(['a', 'b', 'c', 'n']);
	});

	it('removes one entry', () => {
		expect(listIds(removeFactEntry(ENTRIES, 'b'))).toEqual(['a', 'c']);
	});

	it('moves an entry one step and stays put at the edges', () => {
		expect(listIds(moveFactEntry(ENTRIES, 'b', 'up'))).toEqual(['b', 'a', 'c']);
		expect(listIds(moveFactEntry(ENTRIES, 'b', 'down'))).toEqual(['a', 'c', 'b']);
		expect(listIds(moveFactEntry(ENTRIES, 'a', 'up'))).toEqual(['a', 'b', 'c']);
		expect(listIds(moveFactEntry(ENTRIES, 'c', 'down'))).toEqual(['a', 'b', 'c']);
	});

	it('replaces one part and keeps unknown fields of the entry', () => {
		const value = [{ type: 'text', text: 'new' }];
		const [, changed] = replaceFactPart(ENTRIES, 'b', 'value', value);
		expect(changed).toEqual({ ...ENTRIES[1], value });
		expect(changed.note).toEqual({ kept: true });
	});
});
