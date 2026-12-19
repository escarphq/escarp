// SPDX-License-Identifier: AGPL-3.0-only

import { SvelteMap } from 'svelte/reactivity';
import type { ApiOutcome } from '#lib/api/client.ts';
import { isUuid } from '#lib/features/articles/api.ts';
import type { AssetId } from '#lib/features/documents/types.ts';
import { MAX_MEDIA_PER_RESOLVE } from '#lib/features/media/api.ts';
import type {
	AttributionChanges,
	LibraryMedia,
	MediaApi,
	MediaLookup
} from '#lib/features/media/library-api.ts';
import type { MediaProblemResolver, MediaResolver } from '#lib/features/reader/media.ts';
import { hasStatus } from '../drafts/failures.ts';
import type { MediaAccess } from './media-access.svelte.ts';
import {
	createMediaEntry,
	findMediaProblem,
	isInProgress,
	listUniqueIds,
	normalizeId,
	readMedia,
	type MediaEntry
} from './media-state.ts';

export const POLL_DELAYS_MS: readonly number[] = [700, 1000, 1500, 2500, 5000, 10_000, 15_000];

type SettledMedia = LibraryMedia | undefined;

function isSettled(entry: MediaEntry): boolean {
	if (entry.kind === 'available') return !isInProgress(entry.media);
	return entry.kind === 'removed' || entry.kind === 'missing';
}

export class MediaStore {
	readonly #api: MediaApi;
	readonly #access: MediaAccess;
	readonly #entries = new SvelteMap<AssetId, MediaEntry>();
	readonly #writtenAt = new SvelteMap<AssetId, number>();
	readonly #waiting = new SvelteMap<AssetId, ((media: SettledMedia) => void)[]>();
	readonly #mutations = new SvelteMap<AssetId, Promise<unknown>>();
	#clock = 0;
	#polls = 0;
	#pollTimer: ReturnType<typeof setTimeout> | undefined;
	#disposed = false;

	constructor(api: MediaApi, access: MediaAccess) {
		this.#api = api;
		this.#access = access;
	}

	find(id: AssetId): MediaEntry | undefined {
		return this.#entries.get(normalizeId(id));
	}

	readonly resolve: MediaResolver = (id) => {
		const entry = this.find(id);
		return entry?.kind === 'available' ? entry.resolved : undefined;
	};

	readonly describeProblem: MediaProblemResolver = (id) => findMediaProblem(this.find(id));

	tick(): number {
		this.#clock += 1;
		return this.#clock;
	}

	absorb(media: readonly LibraryMedia[], requestedAt: number) {
		for (const item of media) this.#write(item.id, createMediaEntry(item), requestedAt);
		this.#schedulePoll();
	}

	async ensure(ids: readonly AssetId[]): Promise<void> {
		const unknown = listUniqueIds(ids).filter((id) => !this.#entries.has(id));
		for (const id of unknown) this.#entries.set(id, { kind: isUuid(id) ? 'loading' : 'missing' });
		await this.refresh(unknown);
	}

	async refresh(ids: readonly AssetId[]): Promise<void> {
		const pending = listUniqueIds(ids).filter(isUuid);
		const batches: AssetId[][] = [];
		for (let start = 0; start < pending.length; start += MAX_MEDIA_PER_RESOLVE) {
			batches.push(pending.slice(start, start + MAX_MEDIA_PER_RESOLVE));
		}
		await Promise.all(batches.map((batch) => this.#load(batch)));
		this.#schedulePoll();
	}

	settled(id: AssetId): Promise<SettledMedia> {
		const entry = this.find(id);
		if (entry && isSettled(entry)) return Promise.resolve(readMedia(entry));
		const key = normalizeId(id);
		return new Promise((resolve) => {
			this.#waiting.set(key, [...(this.#waiting.get(key) ?? []), resolve]);
		});
	}

	updateAttribution(id: AssetId, changes: AttributionChanges): Promise<ApiOutcome<LibraryMedia>> {
		return this.#change(id, (csrfToken) => this.#api.updateAttribution(csrfToken, id, changes));
	}

	release(id: AssetId): Promise<ApiOutcome<LibraryMedia>> {
		return this.#change(id, (csrfToken) => this.#api.release(csrfToken, id));
	}

	withdrawRelease(id: AssetId): Promise<ApiOutcome<LibraryMedia>> {
		return this.#change(id, (csrfToken) => this.#api.withdrawRelease(csrfToken, id));
	}

	delete(id: AssetId): Promise<ApiOutcome<true>> {
		return this.#enqueue(id, async () => {
			const outcome = await this.#access.write((csrfToken) => this.#api.delete(csrfToken, id));
			if (outcome.ok || hasStatus(outcome.failure, 404)) {
				this.#write(id, { kind: 'missing' }, this.tick());
				return { ok: true, value: true };
			}
			await this.refresh([id]);
			return outcome;
		});
	}

	keepPolling() {
		this.#polls = 0;
		clearTimeout(this.#pollTimer);
		this.#pollTimer = undefined;
		this.#schedulePoll();
	}

	dispose() {
		this.#disposed = true;
		clearTimeout(this.#pollTimer);
		this.#waiting.clear();
	}

	#change(
		id: AssetId,
		request: (csrfToken: string) => Promise<ApiOutcome<LibraryMedia>>
	): Promise<ApiOutcome<LibraryMedia>> {
		return this.#enqueue(id, async () => {
			const outcome = await this.#access.write(request);
			if (outcome.ok) this.absorb([outcome.value], this.tick());
			else await this.refresh([id]);
			return outcome;
		});
	}

	#enqueue<T>(id: AssetId, run: () => Promise<T>): Promise<T> {
		const key = normalizeId(id);
		const next = (this.#mutations.get(key) ?? Promise.resolve()).then(run, run);
		this.#mutations.set(key, next);
		void next.finally(() => {
			if (this.#mutations.get(key) === next) this.#mutations.delete(key);
		});
		return next;
	}

	#write(id: AssetId, entry: MediaEntry, requestedAt: number) {
		const key = normalizeId(id);
		if (this.#disposed || (this.#writtenAt.get(key) ?? 0) > requestedAt) return;
		this.#writtenAt.set(key, requestedAt);
		this.#entries.set(key, entry);
		if (!isSettled(entry)) return;
		const waiting = this.#waiting.get(key) ?? [];
		this.#waiting.delete(key);
		for (const resolve of waiting) resolve(readMedia(entry));
	}

	async #load(ids: readonly AssetId[]): Promise<void> {
		const requestedAt = this.tick();
		const own = await this.#access.read(
			() => this.#api.resolveOwn(ids),
			(lookups) => lookups.some(({ status }) => status === 'missing')
		);
		if (own.ok) {
			this.#absorbLookups(own.value, requestedAt, 'missing');
			return;
		}
		const shared = this.#access.state === 'open' ? undefined : await this.#api.resolvePublic(ids);
		if (shared?.ok) {
			this.#absorbLookups(shared.value, requestedAt, 'unavailable');
			return;
		}
		for (const id of ids) this.#markUnavailable(id, requestedAt);
	}

	#absorbLookups(
		lookups: readonly MediaLookup[],
		requestedAt: number,
		missing: 'missing' | 'unavailable'
	) {
		for (const lookup of lookups) {
			if (lookup.status === 'available') {
				this.#write(lookup.id, createMediaEntry(lookup.media), requestedAt);
			} else if (lookup.status === 'removed') {
				const media = readMedia(this.find(lookup.id));
				this.#write(lookup.id, { kind: 'removed', media }, requestedAt);
			} else if (missing === 'missing') {
				this.#write(lookup.id, { kind: 'missing' }, requestedAt);
			} else {
				this.#markUnavailable(lookup.id, requestedAt);
			}
		}
	}

	#markUnavailable(id: AssetId, requestedAt: number) {
		if (this.find(id)?.kind === 'available') return;
		this.#write(id, { kind: 'unavailable' }, requestedAt);
	}

	#listUnsettled(): AssetId[] {
		return [...this.#entries].filter(([, entry]) => !isSettled(entry)).map(([id]) => id);
	}

	#schedulePoll() {
		if (this.#disposed || this.#pollTimer !== undefined) return;
		if (this.#access.state !== 'open' || this.#listUnsettled().length === 0) {
			this.#polls = 0;
			return;
		}
		const delay = POLL_DELAYS_MS[Math.min(this.#polls, POLL_DELAYS_MS.length - 1)];
		this.#pollTimer = setTimeout(() => void this.#poll(), delay);
	}

	async #poll(): Promise<void> {
		this.#pollTimer = undefined;
		this.#polls += 1;
		await this.refresh(this.#listUnsettled());
	}
}
