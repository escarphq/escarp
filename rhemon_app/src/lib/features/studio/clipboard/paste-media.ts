// SPDX-License-Identifier: AGPL-3.0-only

import { resolveConnector } from '#lib/features/documents/connectors.ts';
import { findBackgroundMedia } from '#lib/features/documents/media-references.ts';
import type {
	ArticleDocument,
	AssetId,
	DocumentNode,
	NodeId
} from '#lib/features/documents/types.ts';
import { listDocumentMedia } from '#lib/features/media/document-media.ts';
import { patchBackground, readStyle, replaceStyleGroup } from '../style/style-edit.ts';
import { listChildren, listMedia, type ClipboardContent } from './clipboard-content.ts';

export function listNewMedia(document: ArticleDocument, { nodes }: ClipboardContent): AssetId[] {
	const known = new Set(listDocumentMedia(document));
	return listMedia(Object.values(nodes)).filter((id) => !known.has(id));
}

function withoutBackgroundImage(node: DocumentNode): DocumentNode {
	const style = readStyle(node);
	const background = patchBackground(style.background, { image: undefined });
	const remaining = replaceStyleGroup(style, 'background', background);
	const copy = { ...node, style: remaining };
	if (!remaining) delete copy.style;
	return copy;
}

function listOmittedNodes(
	{ nodes }: ClipboardContent,
	unusable: ReadonlySet<AssetId>
): Set<NodeId> {
	const entries = Object.entries(nodes);
	const omitted = new Set(
		entries
			.filter(([, node]) => node.type === 'figure' && unusable.has(node.media as AssetId))
			.map(([id]) => id)
	);
	for (const [id, node] of entries) {
		const connector = resolveConnector(node);
		if (connector && (omitted.has(connector.from.node) || omitted.has(connector.to.node))) {
			omitted.add(id);
		}
	}
	return omitted;
}

export function omitMedia(
	content: ClipboardContent,
	unusableIds: readonly AssetId[]
): ClipboardContent | undefined {
	const unusable = new Set(unusableIds);
	const omitted = listOmittedNodes(content, unusable);
	const isKept = (id: NodeId) => !omitted.has(id);
	const roots = content.roots.filter(isKept);
	if (roots.length === 0) return undefined;
	const nodes: Record<NodeId, DocumentNode> = {};
	for (const [id, node] of Object.entries(content.nodes)) {
		if (!isKept(id)) continue;
		const background = findBackgroundMedia(node);
		const kept = background && unusable.has(background) ? withoutBackgroundImage(node) : node;
		nodes[id] =
			node.type === 'group' ? { ...kept, children: listChildren(node).filter(isKept) } : kept;
	}
	return { ...content, roots, nodes };
}
