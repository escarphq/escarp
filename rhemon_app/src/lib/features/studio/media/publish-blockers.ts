// SPDX-License-Identifier: AGPL-3.0-only

import type { ArticleDocument, AssetId, NodeId } from '#lib/features/documents/types.ts';
import { describeFailedProcessing, isInProgress, type MediaEntry } from './media-state.ts';

export interface PublishBlocker {
	nodeId: NodeId;
	mediaId: AssetId;
	message: string;
	releasable: boolean;
}

function describeBlocker(
	entry: MediaEntry | undefined
): Pick<PublishBlocker, 'message' | 'releasable'> | undefined {
	if (entry?.kind === 'missing') {
		return { message: 'An image does not exist or is not available to you.', releasable: false };
	}
	if (entry?.kind !== 'available' || entry.media.visibility === 'public') return undefined;
	const { media } = entry;
	if (media.status === 'failed') {
		return { message: describeFailedProcessing(media), releasable: false };
	}
	if (isInProgress(media)) {
		return { message: 'An image is still being processed.', releasable: false };
	}
	if (media.releasedAt !== null) return undefined;
	return { message: 'An image is private and has not been released yet.', releasable: true };
}

export function listPublishBlockers(
	document: ArticleDocument,
	order: readonly NodeId[],
	findMedia: (id: AssetId) => MediaEntry | undefined
): PublishBlocker[] {
	const listed = new Set<AssetId>();
	return order.flatMap((nodeId) => {
		const { type, media: mediaId } = document.nodes[nodeId];
		if (type !== 'figure' || typeof mediaId !== 'string' || listed.has(mediaId)) return [];
		listed.add(mediaId);
		const blocker = describeBlocker(findMedia(mediaId));
		return blocker ? [{ nodeId, mediaId, ...blocker }] : [];
	});
}
