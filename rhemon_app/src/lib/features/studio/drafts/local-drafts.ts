// SPDX-License-Identifier: AGPL-3.0-only

import type { DraftMetadata, DraftTarget } from '#lib/features/drafts/api.ts';
import type { ArticleDocument } from '#lib/features/documents/types.ts';
import { UnloadCopies } from './unload-copies.ts';

export type StoredVersion = Pick<DraftMetadata, 'id' | 'version'>;

export interface SaveAttempt {
	draft: StoredVersion | null;
	documents: readonly ArticleDocument[];
	languages?: readonly string[];
	otherDrafts?: readonly string[];
}

export interface PendingChanges {
	target: DraftTarget;
	draft: StoredVersion | null;
	title: string;
	document: ArticleDocument;
	redactionGeneration: number;
	attempt: SaveAttempt | null;
}

export interface LocalDraft {
	accountId: string;
	key: string;
	writer: string;
	updatedAt: number;
	pending: PendingChanges | null;
	movedTo?: string;
}

export interface LocalDrafts {
	read: (accountId: string, key: string) => Promise<LocalDraft | null>;
	claim: (accountId: string, key: string, writer: string) => Promise<LocalDraft | null>;
	write: (draft: LocalDraft) => Promise<boolean>;
	writeBeforeUnload: (draft: LocalDraft) => void;
	remove: (accountId: string, key: string, writer: string) => Promise<void>;
	listPending: (accountId: string) => Promise<LocalDraft[]>;
}

const DATABASE_NAME = 'escarp-studio';
const DATABASE_VERSION = 1;
const STORE_NAME = 'drafts';

export const PROFILE_KEY = 'profile';

const unloadCopies = new UnloadCopies(() => localStorage);

export function articleKey(articleId: string): string {
	return `article:${articleId}`;
}

export function draftKey(draftId: string): string {
	return `draft:${draftId}`;
}

export function newArticleKey(id: string): string {
	return `new:${id}`;
}

export function readNewArticleKey(key: string): string | undefined {
	const prefix = newArticleKey('');
	return key.startsWith(prefix) ? key.slice(prefix.length) : undefined;
}

export function ownsLocalDraft(stored: LocalDraft | undefined, writer: string): boolean {
	return stored === undefined || stored.writer === writer;
}

export function chooseLatestDraft(
	stored: LocalDraft | undefined,
	copy: LocalDraft | undefined
): LocalDraft | undefined {
	if (!copy || !ownsLocalDraft(stored, copy.writer)) return stored;
	return stored && stored.updatedAt > copy.updatedAt ? stored : copy;
}

function awaitRequest<T>(request: IDBRequest<T>): Promise<T> {
	return new Promise((resolve, reject) => {
		request.onsuccess = () => resolve(request.result);
		request.onerror = () => reject(request.error ?? new Error('The local draft request failed.'));
	});
}

function awaitCommit(transaction: IDBTransaction): Promise<void> {
	return new Promise((resolve, reject) => {
		const fail = () =>
			reject(transaction.error ?? new Error('The local draft transaction was aborted.'));
		transaction.oncomplete = () => resolve();
		transaction.onerror = fail;
		transaction.onabort = fail;
	});
}

function openDatabase(): Promise<IDBDatabase> {
	const request = indexedDB.open(DATABASE_NAME, DATABASE_VERSION);
	request.onupgradeneeded = () => {
		request.result.createObjectStore(STORE_NAME, { keyPath: ['accountId', 'key'] });
	};
	return awaitRequest(request);
}

async function withStore<T>(
	mode: IDBTransactionMode,
	run: (store: IDBObjectStore) => Promise<T>
): Promise<T> {
	const database = await openDatabase();
	try {
		const transaction = database.transaction(STORE_NAME, mode);
		const committed = awaitCommit(transaction);
		const [value] = await Promise.all([run(transaction.objectStore(STORE_NAME)), committed]);
		return value;
	} finally {
		database.close();
	}
}

async function readStored(
	store: IDBObjectStore,
	accountId: string,
	key: string
): Promise<LocalDraft | undefined> {
	return (await awaitRequest(store.get([accountId, key]))) as LocalDraft | undefined;
}

export const localDrafts: LocalDrafts = {
	read(accountId, key) {
		return withStore('readonly', async (store) => {
			const stored = await readStored(store, accountId, key);
			return chooseLatestDraft(stored, unloadCopies.find(accountId, key)) ?? null;
		});
	},

	async claim(accountId, key, writer) {
		const latest = await withStore('readwrite', async (store) => {
			const stored = await readStored(store, accountId, key);
			const found = chooseLatestDraft(stored, unloadCopies.find(accountId, key));
			const claimed: LocalDraft = {
				...(found ?? { accountId, key, updatedAt: Date.now(), pending: null }),
				writer
			};
			store.put(claimed);
			return found ?? null;
		});
		unloadCopies.remove(accountId, key);
		return latest;
	},

	async write(draft) {
		const owned = await withStore('readwrite', async (store) => {
			const stored = await readStored(store, draft.accountId, draft.key);
			if (!ownsLocalDraft(stored, draft.writer)) return false;
			store.put(draft);
			return true;
		});
		if (owned) unloadCopies.removeOlder(draft);
		return owned;
	},

	writeBeforeUnload(draft) {
		unloadCopies.put(draft);
	},

	async remove(accountId, key, writer) {
		const owned = await withStore('readwrite', async (store) => {
			const stored = await readStored(store, accountId, key);
			if (!ownsLocalDraft(stored, writer)) return false;
			store.delete([accountId, key]);
			return true;
		});
		if (owned) unloadCopies.remove(accountId, key);
	},

	listPending(accountId) {
		return withStore('readonly', async (store) => {
			const range = IDBKeyRange.bound([accountId], [accountId, []]);
			const drafts = (await awaitRequest(store.getAll(range))) as LocalDraft[];
			const latest = new Map(drafts.map((draft) => [draft.key, draft]));
			for (const copy of unloadCopies.list(accountId)) {
				latest.set(copy.key, chooseLatestDraft(latest.get(copy.key), copy) ?? copy);
			}
			return [...latest.values()].filter((draft) => draft.pending !== null);
		});
	}
};
