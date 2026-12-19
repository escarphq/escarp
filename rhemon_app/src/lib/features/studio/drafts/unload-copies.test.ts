// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { chooseLatestDraft, type LocalDraft } from './local-drafts.ts';
import { UnloadCopies } from './unload-copies.ts';

class FakeStorage {
	readonly entries = new Map<string, string>();
	full = false;

	get length() {
		return this.entries.size;
	}

	key(index: number) {
		return [...this.entries.keys()][index] ?? null;
	}

	getItem(name: string) {
		return this.entries.get(name) ?? null;
	}

	setItem(name: string, value: string) {
		if (this.full) throw new Error('The quota is exceeded.');
		this.entries.set(name, value);
	}

	removeItem(name: string) {
		this.entries.delete(name);
	}
}

function createDraft(changes: Partial<LocalDraft> = {}): LocalDraft {
	return {
		accountId: 'ada',
		key: 'article:1',
		writer: 'tab-1',
		updatedAt: 10,
		pending: null,
		...changes
	};
}

let storage: FakeStorage;
let copies: UnloadCopies;

beforeEach(() => {
	vi.spyOn(console, 'warn').mockImplementation(() => undefined);
	storage = new FakeStorage();
	copies = new UnloadCopies(() => storage);
});

afterEach(() => {
	vi.restoreAllMocks();
});

describe('unload copies', () => {
	it('keeps one copy per account and document', () => {
		const draft = createDraft();
		copies.put(draft);
		copies.put(createDraft({ accountId: 'ben' }));
		copies.put(createDraft({ key: 'draft:2' }));
		expect(copies.find('ada', 'article:1')).toEqual(draft);
		expect(copies.list('ada').map(({ key }) => key)).toEqual(['article:1', 'draft:2']);
		copies.remove('ada', 'article:1');
		expect(copies.find('ada', 'article:1')).toBeUndefined();
		expect(copies.list('ben')).toHaveLength(1);
	});

	it('removes a copy only once something newer is stored', () => {
		copies.put(createDraft({ updatedAt: 10 }));
		copies.removeOlder(createDraft({ updatedAt: 10 }));
		expect(copies.list('ada')).toHaveLength(1);
		copies.removeOlder(createDraft({ updatedAt: 11 }));
		expect(copies.list('ada')).toHaveLength(0);
	});

	it('ignores damaged copies and a full storage', () => {
		copies.put(createDraft());
		const [name] = storage.entries.keys();
		storage.entries.set(name, '{"accountId":"ada"');
		expect(copies.find('ada', 'article:1')).toBeUndefined();
		expect(copies.list('ada')).toEqual([]);
		storage.full = true;
		expect(() => copies.put(createDraft())).not.toThrow();
	});
});

describe('chooseLatestDraft', () => {
	it.each([
		['a newer copy', 10, 11, 'copy'],
		['an equally old copy', 10, 10, 'copy'],
		['a newer stored draft', 11, 10, 'stored']
	])('prefers %s', (_, storedAt, copiedAt, expected) => {
		const stored = createDraft({ updatedAt: storedAt });
		const copy = createDraft({ updatedAt: copiedAt });
		expect(chooseLatestDraft(stored, copy)).toBe(expected === 'copy' ? copy : stored);
	});

	it('uses a copy when nothing was stored', () => {
		const copy = createDraft();
		expect(chooseLatestDraft(undefined, copy)).toBe(copy);
		expect(chooseLatestDraft(undefined, undefined)).toBeUndefined();
	});

	it('ignores the copy of a tab that no longer owns the draft', () => {
		const stored = createDraft({ writer: 'tab-2' });
		expect(chooseLatestDraft(stored, createDraft({ updatedAt: 99 }))).toBe(stored);
	});
});
