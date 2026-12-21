// SPDX-License-Identifier: AGPL-3.0-only

import { resolveNodeStyle } from './node-style.ts';
import type { ArticleDocument, AssetId, DocumentNode, NodeId } from './types.ts';

export interface BackgroundReference {
	nodeId: NodeId;
	media: AssetId;
}

export function findBackgroundMedia(node: DocumentNode): AssetId | undefined {
	return resolveNodeStyle(node).background?.image?.media;
}

export function findNodeMedia(node: DocumentNode): AssetId | undefined {
	if (node.type !== 'figure') return findBackgroundMedia(node);
	return typeof node.media === 'string' ? node.media : undefined;
}

export function listBackgroundReferences(
	document: ArticleDocument,
	order: readonly NodeId[]
): BackgroundReference[] {
	return order.flatMap((nodeId) => {
		const media = findBackgroundMedia(document.nodes[nodeId]);
		return media === undefined ? [] : [{ nodeId, media }];
	});
}
