// SPDX-License-Identifier: AGPL-3.0-only

import type { DraftMetadata, DraftTarget } from '#lib/features/drafts/api.ts';
import type { ArticleDocument } from '#lib/features/documents/types.ts';

export type StoredVersion = Pick<DraftMetadata, 'id' | 'version'>;

export interface SaveAttempt {
	draft: StoredVersion | null;
	documents: readonly ArticleDocument[];
}

export interface PendingChanges {
	target: DraftTarget;
	draft: StoredVersion | null;
	title: string;
	document: ArticleDocument;
	attempt: SaveAttempt | null;
}

export interface LocalDraft {
	accountId: string;
	key: string;
	writer: string;
	updatedAt: number;
	pending: PendingChanges | null;
}

export interface LocalDrafts {
	read: (accountId: string, key: string) => Promise<LocalDraft | null>;
	claim: (accountId: string, key: string, writer: string) => Promise<LocalDraft | null>;
	write: (draft: LocalDraft) => Promise<boolean>;
	remove: (accountId: string, key: string, writer: string) => Promise<void>;
	listPending: (accountId: string) => Promise<LocalDraft[]>;
}

const DATABASE_NAME = 'escarp-studio';
const DATABASE_VERSION = 1;
const STORE_NAME = 'drafts';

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
		return withStore(
			'readonly',
			async (store) => (await readStored(store, accountId, key)) ?? null
		);
	},

	claim(accountId, key, writer) {
		return withStore('readwrite', async (store) => {
			const stored = await readStored(store, accountId, key);
			const claimed: LocalDraft = {
				...(stored ?? { accountId, key, updatedAt: Date.now(), pending: null }),
				writer
			};
			store.put(claimed);
			return stored ?? null;
		});
	},

	write(draft) {
		return withStore('readwrite', async (store) => {
			const stored = await readStored(store, draft.accountId, draft.key);
			if (!ownsLocalDraft(stored, draft.writer)) return false;
			store.put(draft);
			return true;
		});
	},

	remove(accountId, key, writer) {
		return withStore('readwrite', async (store) => {
			const stored = await readStored(store, accountId, key);
			if (stored !== undefined && ownsLocalDraft(stored, writer)) store.delete([accountId, key]);
		});
	},

	listPending(accountId) {
		return withStore('readonly', async (store) => {
			const range = IDBKeyRange.bound([accountId], [accountId, []]);
			const drafts = (await awaitRequest(store.getAll(range))) as LocalDraft[];
			return drafts.filter((draft) => draft.pending !== null);
		});
	}
};
