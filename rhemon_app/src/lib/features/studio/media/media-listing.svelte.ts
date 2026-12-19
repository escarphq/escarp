// SPDX-License-Identifier: AGPL-3.0-only

import type { ApiFailure, ApiOutcome } from '#lib/api/client.ts';
import type { AssetId } from '#lib/features/documents/types.ts';
import type { LibraryMedia, MediaPage } from '#lib/features/media/library-api.ts';
import type { MediaStore } from './media-store.svelte.ts';
import { listUniqueIds, readMedia } from './media-state.ts';

export const SEARCH_DELAY_MS = 250;

export interface ListingQuery<Filter> {
	search: string;
	filter: Filter;
	cursor: string | null;
}

export interface MediaListingOptions<Filter> {
	store: MediaStore;
	filter: Filter;
	load: (query: ListingQuery<Filter>, signal: AbortSignal) => Promise<ApiOutcome<MediaPage>>;
}

export type ListingPhase = 'idle' | 'loading' | 'loading-more' | 'ready' | 'failed';

export class MediaListing<Filter extends string> {
	readonly #options: MediaListingOptions<Filter>;
	readonly #initialFilter: Filter;
	#ids = $state.raw<readonly AssetId[]>([]);
	#phase = $state<ListingPhase>('idle');
	#failure = $state.raw<ApiFailure | undefined>();
	#cursor = $state<string | null>(null);
	#search = $state('');
	#filter = $state() as Filter;
	#request: AbortController | undefined;
	#extended = false;
	#searchTimer: ReturnType<typeof setTimeout> | undefined;

	readonly media: readonly LibraryMedia[] = $derived.by(() =>
		this.#ids.flatMap((id) => {
			const entry = this.#options.store.find(id);
			const media = entry?.kind === 'missing' ? undefined : readMedia(entry);
			return media ? [media] : [];
		})
	);

	constructor(options: MediaListingOptions<Filter>) {
		this.#options = options;
		this.#initialFilter = options.filter;
		this.#filter = options.filter;
	}

	get phase(): ListingPhase {
		return this.#phase;
	}

	get failure(): ApiFailure | undefined {
		return this.#failure;
	}

	get hasMore(): boolean {
		return this.#cursor !== null;
	}

	get search(): string {
		return this.#search;
	}

	set search(value: string) {
		if (value === this.#search) return;
		this.#search = value;
		clearTimeout(this.#searchTimer);
		this.#searchTimer = setTimeout(() => void this.reload(), SEARCH_DELAY_MS);
	}

	get filter(): Filter {
		return this.#filter;
	}

	set filter(value: Filter) {
		if (value === this.#filter) return;
		this.#filter = value;
		void this.reload();
	}

	get narrowed(): boolean {
		return this.#search.trim() !== '' || this.#filter !== this.#initialFilter;
	}

	open() {
		const settled = this.#phase === 'idle' || this.#phase === 'failed' || this.#phase === 'ready';
		if (settled && !this.#extended) void this.reload();
	}

	reload(): Promise<void> {
		clearTimeout(this.#searchTimer);
		return this.#load(null);
	}

	async loadMore(): Promise<void> {
		if (this.#cursor !== null && this.#phase !== 'loading') await this.#load(this.#cursor);
	}

	prepend(id: AssetId) {
		if (this.narrowed || this.#ids.includes(id)) return;
		this.#ids = [id, ...this.#ids];
		if (this.#phase === 'loading') void this.reload();
	}

	dispose() {
		clearTimeout(this.#searchTimer);
		this.#request?.abort();
	}

	async #load(cursor: string | null): Promise<void> {
		this.#request?.abort();
		const request = new AbortController();
		this.#request = request;
		this.#phase = cursor === null ? 'loading' : 'loading-more';
		this.#extended = cursor !== null;
		const { store, load } = this.#options;
		const requestedAt = store.tick();
		const outcome = await load(
			{ search: this.#search, filter: this.#filter, cursor },
			request.signal
		);
		if (request.signal.aborted) return;
		if (!outcome.ok) {
			this.#failure = outcome.failure;
			this.#phase = 'failed';
			return;
		}
		const { media, nextCursor } = outcome.value;
		store.absorb(media, requestedAt);
		const ids = media.map(({ id }) => id);
		this.#ids = cursor === null ? ids : listUniqueIds([...this.#ids, ...ids]);
		this.#cursor = nextCursor;
		this.#failure = undefined;
		this.#phase = 'ready';
	}
}
