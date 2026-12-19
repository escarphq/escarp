// SPDX-License-Identifier: AGPL-3.0-only

import type { Account } from '#lib/features/auth/api.ts';
import type { AssetId } from '#lib/features/documents/types.ts';
import type { CredentialsLookup } from '#lib/features/drafts/api.ts';
import type { MediaApi, OwnMediaQuery } from '#lib/features/media/library-api.ts';
import { MediaAccess } from './media-access.svelte.ts';
import { MediaListing } from './media-listing.svelte.ts';
import { MediaStore } from './media-store.svelte.ts';
import { browserPreviews, MediaUploads, type PreviewLoader } from './media-uploads.svelte.ts';

export type OwnMediaFilter = 'all' | 'private' | 'published' | 'failed' | 'removed';

export interface StudioMediaOptions {
	api: MediaApi;
	loadCredentials: () => Promise<CredentialsLookup>;
	readOwner: () => Account | null;
	listDocumentMedia: () => readonly AssetId[];
	previews?: PreviewLoader;
}

const REVALIDATION_INTERVAL_MS = 15_000;

const FILTER_QUERIES: Readonly<
	Record<OwnMediaFilter, Pick<OwnMediaQuery, 'status' | 'visibility'>>
> = {
	all: {},
	private: { visibility: 'unpublished' },
	published: { visibility: 'public' },
	failed: { status: 'failed' },
	removed: { status: 'removed' }
};

export class StudioMedia {
	readonly access: MediaAccess;
	readonly store: MediaStore;
	readonly uploads: MediaUploads;
	readonly own: MediaListing<OwnMediaFilter>;
	readonly shared: MediaListing<OwnMediaFilter>;
	readonly #listDocumentMedia: () => readonly AssetId[];
	#revalidatedAt = Date.now();

	constructor(options: StudioMediaOptions) {
		const { api } = options;
		this.#listDocumentMedia = options.listDocumentMedia;
		this.access = new MediaAccess(options);
		this.store = new MediaStore(api, this.access);
		this.own = new MediaListing<OwnMediaFilter>({
			store: this.store,
			filter: 'all',
			load: ({ search, cursor, filter }, signal) =>
				this.access.read(() => api.listOwn({ search, cursor, ...FILTER_QUERIES[filter] }, signal))
		});
		this.shared = new MediaListing<OwnMediaFilter>({
			store: this.store,
			filter: 'all',
			load: ({ search, cursor }, signal) => api.listPublic({ search, cursor }, signal)
		});
		this.uploads = new MediaUploads({
			api,
			access: this.access,
			store: this.store,
			previews: options.previews ?? browserPreviews,
			onReceived: (id) => this.own.prepend(id),
			onUncertain: () => void this.own.reload()
		});
	}

	async reconnect(): Promise<void> {
		const identified = await this.access.identify();
		if (!identified.ok) return;
		this.uploads.resume();
		this.store.keepPolling();
		await Promise.all([this.refreshDocument(), this.own.reload()]);
	}

	async revalidate(): Promise<void> {
		if (this.access.state !== 'open') return this.reconnect();
		if (Date.now() - this.#revalidatedAt < REVALIDATION_INTERVAL_MS) return;
		this.store.keepPolling();
		await this.refreshDocument();
	}

	async refreshDocument(): Promise<void> {
		this.#revalidatedAt = Date.now();
		await this.store.refresh(this.#listDocumentMedia());
	}

	dispose() {
		this.uploads.dispose();
		this.own.dispose();
		this.shared.dispose();
		this.store.dispose();
	}
}
