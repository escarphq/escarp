// SPDX-License-Identifier: AGPL-3.0-only

import { SvelteMap, SvelteSet } from 'svelte/reactivity';
import {
	MAX_MEDIA_PER_RESOLVE,
	resolvePublicMedia,
	type MediaResolution
} from '#lib/features/media/api.ts';
import type { ResolvedMedia } from '#lib/features/reader/media.ts';
import { isPreviewable, type ModeratedMedia } from './api.ts';

const RESOLVE_TIMEOUT_MS = 5000;

export class PublicMediaPreviews {
	readonly #resolutions = new SvelteMap<string, MediaResolution>();
	readonly #requested = new SvelteSet<string>();

	find(media: ModeratedMedia): ResolvedMedia | null {
		if (!isPreviewable(media)) return null;
		const resolution = this.#resolutions.get(media.id);
		return resolution?.status === 'available' ? resolution.media : null;
	}

	async resolve(entries: readonly ModeratedMedia[]): Promise<void> {
		const wanted = entries
			.filter((media) => isPreviewable(media) && !this.#requested.has(media.id))
			.map(({ id }) => id)
			.slice(0, MAX_MEDIA_PER_RESOLVE);
		if (wanted.length === 0) return;
		for (const id of wanted) this.#requested.add(id);
		const resolved = await resolvePublicMedia(
			fetch,
			wanted,
			AbortSignal.timeout(RESOLVE_TIMEOUT_MS)
		);
		for (const id of wanted) this.#resolutions.set(id, resolved[id] ?? { status: 'unavailable' });
	}

	forget(mediaId: string): void {
		this.#requested.delete(mediaId);
		this.#resolutions.delete(mediaId);
	}
}
