// SPDX-License-Identifier: AGPL-3.0-only

import type { ApiFetch } from '#lib/api/client.ts';
import { findNodeMedia } from '#lib/features/documents/media-references.ts';
import type { ArticleDocument, AssetId } from '#lib/features/documents/types.ts';
import type { MediaProblemResolver, MediaResolver } from '#lib/features/reader/media.ts';
import { isUuid } from '#lib/features/articles/api.ts';
import { MAX_MEDIA_PER_RESOLVE, resolvePublicMedia, type MediaResolution } from './api.ts';

export type DocumentMedia = Readonly<Record<AssetId, MediaResolution>>;

const MEDIA_RESOLVE_TIMEOUT_MS = 3000;
const PARALLEL_RESOLVE_REQUESTS = 4;

export function listDocumentMedia(document: ArticleDocument): AssetId[] {
	const assetIds = new Set<AssetId>();
	for (const node of Object.values(document.nodes)) {
		const media = findNodeMedia(node);
		if (media !== undefined) assetIds.add(media);
	}
	return [...assetIds];
}

export async function resolveDocumentMedia(
	fetch: ApiFetch,
	document: ArticleDocument
): Promise<DocumentMedia> {
	const assetIds = listDocumentMedia(document);
	const resolved: Record<AssetId, MediaResolution> = Object.fromEntries(
		assetIds
			.filter((assetId) => !isUuid(assetId))
			.map((assetId) => [assetId, { status: 'missing' }])
	);
	const pending = splitIntoBatches(assetIds.filter(isUuid));
	async function resolveNext(): Promise<void> {
		for (let batch = pending.shift(); batch !== undefined; batch = pending.shift()) {
			Object.assign(
				resolved,
				await resolvePublicMedia(fetch, batch, AbortSignal.timeout(MEDIA_RESOLVE_TIMEOUT_MS))
			);
		}
	}
	const workers = Math.min(PARALLEL_RESOLVE_REQUESTS, pending.length);
	await Promise.all(Array.from({ length: workers }, resolveNext));
	return resolved;
}

function splitIntoBatches(assetIds: readonly AssetId[]): AssetId[][] {
	const batches: AssetId[][] = [];
	for (let start = 0; start < assetIds.length; start += MAX_MEDIA_PER_RESOLVE) {
		batches.push(assetIds.slice(start, start + MAX_MEDIA_PER_RESOLVE));
	}
	return batches;
}

export function createMediaResolver(media: DocumentMedia): MediaResolver {
	return (assetId) => {
		const resolution = media[assetId];
		return resolution?.status === 'available' ? resolution.media : undefined;
	};
}

export function createMediaProblemResolver(media: DocumentMedia): MediaProblemResolver {
	return (assetId) => {
		const resolution = media[assetId];
		if (resolution === undefined) return 'missing';
		return resolution.status === 'available' ? undefined : resolution.status;
	};
}
