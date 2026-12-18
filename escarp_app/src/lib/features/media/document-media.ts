// SPDX-License-Identifier: AGPL-3.0-only

import type { ApiFetch } from '#lib/api/client.ts';
import type { ArticleDocument, AssetId } from '#lib/features/documents/types.ts';
import type { MediaProblemResolver, MediaResolver } from '#lib/features/reader/media.ts';
import { loadPublicMedia, type MediaResolution } from './api.ts';

export type DocumentMedia = Readonly<Record<AssetId, MediaResolution>>;

const MEDIA_REQUEST_TIMEOUT_MS = 5000;
const PARALLEL_MEDIA_REQUESTS = 6;

export function listFigureMedia(document: ArticleDocument): AssetId[] {
	const assetIds = new Set<AssetId>();
	for (const node of Object.values(document.nodes)) {
		if (node.type === 'figure' && typeof node.media === 'string') assetIds.add(node.media);
	}
	return [...assetIds];
}

export async function resolveDocumentMedia(
	fetch: ApiFetch,
	document: ArticleDocument
): Promise<DocumentMedia> {
	const pending = listFigureMedia(document);
	const resolved: Record<AssetId, MediaResolution> = {};
	async function resolveNext(): Promise<void> {
		for (let assetId = pending.shift(); assetId !== undefined; assetId = pending.shift()) {
			resolved[assetId] = await loadPublicMedia(
				fetch,
				assetId,
				AbortSignal.timeout(MEDIA_REQUEST_TIMEOUT_MS)
			);
		}
	}
	await Promise.all(Array.from({ length: PARALLEL_MEDIA_REQUESTS }, resolveNext));
	return resolved;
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
