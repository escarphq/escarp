// SPDX-License-Identifier: AGPL-3.0-only

import { isRecord } from '#lib/api/client.ts';
import type { LocalDraft } from './local-drafts.ts';

const KEY_PREFIX = 'escarp-studio-unload';

type CopyStorage = Pick<Storage, 'length' | 'key' | 'getItem' | 'setItem' | 'removeItem'>;

function parseCopy(text: string | null): LocalDraft | undefined {
	if (text === null) return undefined;
	try {
		const value: unknown = JSON.parse(text);
		const valid =
			isRecord(value) &&
			typeof value.accountId === 'string' &&
			typeof value.key === 'string' &&
			typeof value.writer === 'string' &&
			typeof value.updatedAt === 'number' &&
			(value.pending === null || isRecord(value.pending));
		return valid ? (value as unknown as LocalDraft) : undefined;
	} catch {
		return undefined;
	}
}

export class UnloadCopies {
	readonly #open: () => CopyStorage;

	constructor(open: () => CopyStorage) {
		this.#open = open;
	}

	find(accountId: string, key: string): LocalDraft | undefined {
		return this.#use((storage) => parseCopy(storage.getItem(this.#name(accountId, key))));
	}

	list(accountId: string): LocalDraft[] {
		const copies = this.#use((storage) =>
			Array.from({ length: storage.length }, (_, index) => storage.key(index))
				.filter((name) => name?.startsWith(this.#name(accountId, '')))
				.map((name) => (name === null ? undefined : parseCopy(storage.getItem(name))))
		);
		return (copies ?? []).filter((copy) => copy !== undefined);
	}

	put(draft: LocalDraft) {
		this.#use((storage) =>
			storage.setItem(this.#name(draft.accountId, draft.key), JSON.stringify(draft))
		);
	}

	remove(accountId: string, key: string) {
		this.#use((storage) => storage.removeItem(this.#name(accountId, key)));
	}

	removeOlder({ accountId, key, updatedAt }: LocalDraft) {
		const copy = this.find(accountId, key);
		if (copy && copy.updatedAt < updatedAt) this.remove(accountId, key);
	}

	#name(accountId: string, key: string): string {
		return `${KEY_PREFIX}:${accountId}:${key}`;
	}

	#use<T>(run: (storage: CopyStorage) => T): T | undefined {
		try {
			return run(this.#open());
		} catch (error) {
			console.warn('The copy for leaving Studio could not be used.', error);
			return undefined;
		}
	}
}
