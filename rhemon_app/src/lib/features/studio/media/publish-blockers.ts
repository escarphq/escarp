// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import { findNodeMedia } from '#lib/features/documents/media-references.ts';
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
		return { message: m.studio_publish_blocker_media_missing(), releasable: false };
	}
	if (entry?.kind !== 'available' || entry.media.visibility === 'public') return undefined;
	const { media } = entry;
	if (media.status === 'failed') {
		return { message: describeFailedProcessing(media), releasable: false };
	}
	if (isInProgress(media)) {
		return { message: m.studio_document_problem_media_not_ready(), releasable: false };
	}
	if (media.releasedAt !== null) return undefined;
	return { message: m.studio_publish_blocker_media_private(), releasable: true };
}

export function listPublishBlockers(
	document: ArticleDocument,
	order: readonly NodeId[],
	findMedia: (id: AssetId) => MediaEntry | undefined
): PublishBlocker[] {
	const listed = new Set<AssetId>();
	return order.flatMap((nodeId) => {
		const mediaId = findNodeMedia(document.nodes[nodeId]);
		if (mediaId === undefined || listed.has(mediaId)) return [];
		listed.add(mediaId);
		const blocker = describeBlocker(findMedia(mediaId));
		return blocker ? [{ nodeId, mediaId, ...blocker }] : [];
	});
}
