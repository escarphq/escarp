// SPDX-License-Identifier: AGPL-3.0-only

import { listInlineContents } from '#lib/features/documents/element-contents.ts';
import { listKnownInlines } from '#lib/features/documents/content.ts';
import { findNodeMedia } from '#lib/features/documents/media-references.ts';
import type {
	AssetId,
	Breakpoint,
	CitableSource,
	DocumentNode,
	Frame,
	NodeId,
	SourceId
} from '#lib/features/documents/types.ts';

export interface Arrangement {
	width: number;
	frames: Readonly<Record<NodeId, Frame>>;
}

export type Arrangements = Partial<Record<Breakpoint, Arrangement>>;

export interface ClipboardContent {
	origin: NodeId;
	roots: readonly NodeId[];
	nodes: Readonly<Record<NodeId, DocumentNode>>;
	sources: Readonly<Record<SourceId, CitableSource>>;
	arrangements: Arrangements;
}

export function listChildren(node: DocumentNode): readonly NodeId[] {
	return node.type === 'group' ? (node.children as NodeId[]) : [];
}

export function listCitedSources(nodes: readonly DocumentNode[]): SourceId[] {
	const cited = nodes
		.flatMap(listInlineContents)
		.flatMap(listKnownInlines)
		.flatMap((inline) => (inline.type === 'citation' ? inline.sources : []));
	return [...new Set(cited)];
}

export function listMedia(nodes: readonly DocumentNode[]): AssetId[] {
	const media = nodes.map(findNodeMedia);
	return [...new Set(media.filter((id) => id !== undefined))];
}
