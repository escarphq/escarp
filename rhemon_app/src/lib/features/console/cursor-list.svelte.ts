// SPDX-License-Identifier: AGPL-3.0-only

import { isRecord, readAll, type ApiFailure, type ApiOutcome } from '#lib/api/client.ts';

export interface CursorPage<Item> {
	items: readonly Item[];
	nextCursor: string | null;
}

export type CursorPageLoader<Item> = (
	cursor: string | null
) => Promise<ApiOutcome<CursorPage<Item>>>;

export function readCursorPage<Item>(
	body: unknown,
	property: string,
	read: (entry: unknown) => Item | null
): CursorPage<Item> | null {
	if (!isRecord(body)) return null;
	const items = readAll(body[property], read);
	const nextCursor = body.next_cursor ?? null;
	if (items === null || (nextCursor !== null && typeof nextCursor !== 'string')) return null;
	return { items, nextCursor };
}

export class CursorList<Item> {
	items = $state.raw<readonly Item[] | null>(null);
	failure = $state.raw<ApiFailure | null>(null);
	loading = $state(false);
	#nextCursor = $state.raw<string | null>(null);
	#requestedCursor: string | null = null;
	#requests = 0;
	#loadPage: CursorPageLoader<Item>;

	constructor(loadPage: CursorPageLoader<Item>) {
		this.#loadPage = loadPage;
	}

	get hasMore(): boolean {
		return this.#nextCursor !== null;
	}

	clear(): void {
		this.#requests += 1;
		this.items = null;
		this.failure = null;
		this.loading = false;
		this.#nextCursor = null;
	}

	reload(): Promise<void> {
		return this.#load(null);
	}

	retry(): Promise<void> {
		return this.#load(this.#requestedCursor);
	}

	async loadMore(): Promise<void> {
		if (this.#nextCursor !== null && !this.loading) await this.#load(this.#nextCursor);
	}

	async #load(cursor: string | null): Promise<void> {
		this.#requests += 1;
		const request = this.#requests;
		this.#requestedCursor = cursor;
		this.loading = true;
		this.failure = null;
		const result = await this.#loadPage(cursor);
		if (request !== this.#requests) return;
		this.loading = false;
		if (!result.ok) {
			this.failure = result.failure;
			return;
		}
		this.items =
			cursor === null ? result.value.items : [...(this.items ?? []), ...result.value.items];
		this.#nextCursor = result.value.nextCursor;
	}
}
