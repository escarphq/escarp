// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import { findCitableSource } from '#lib/features/documents/citations.ts';
import { resolveConnector } from '#lib/features/documents/connectors.ts';
import {
	BREAKPOINTS,
	canonicalizeFrame,
	mapLayoutContainers,
	resolveFrame,
	resolveLayout
} from '#lib/features/documents/layout.ts';
import { buildDocumentTree, type DocumentTree } from '#lib/features/documents/tree.ts';
import type {
	ArticleDocument,
	Breakpoint,
	CitableSource,
	DocumentNode,
	Frame,
	Frames,
	NodeId,
	SourceId
} from '#lib/features/documents/types.ts';
import { isCopyableNode, withoutLock } from '../canvas/copyable-node.ts';
import type { Box } from '../canvas/geometry.ts';
import { isConnector } from '../connectors/connections.ts';
import {
	listCitedSources,
	type Arrangement,
	type Arrangements,
	type ClipboardContent
} from './clipboard-content.ts';
import { MAX_CLIPBOARD_LENGTH, parseClipboard, serializeClipboard } from './clipboard-format.ts';

export interface MeasuredCanvas {
	breakpoint: Breakpoint;
	width: number;
	boxes: ReadonlyMap<NodeId, Box>;
}

export interface CopiedElements {
	content: ClipboardContent;
	payload: string;
	leftOutConnectors: number;
	leftOutSources: number;
}

function listSubtree(tree: DocumentTree, id: NodeId): NodeId[] {
	return [id, ...(tree.children.get(id) ?? []).flatMap((child) => listSubtree(tree, child))];
}

export function describeCopyBlocker(
	document: ArticleDocument,
	tree: DocumentTree,
	ids: readonly NodeId[]
): string | undefined {
	if (ids.length === 0) return m.studio_command_zoom_to_selection_reason();
	const copied = ids.flatMap((id) => listSubtree(tree, id));
	if (copied.every((id) => isConnector(document.nodes[id]))) {
		return m.studio_clipboard_connector_alone();
	}
	return copied.every((id) => isCopyableNode(document.nodes[id]))
		? undefined
		: m.studio_clipboard_unsupported();
}

function listDetachedConnectors(
	document: ArticleDocument,
	copied: ReadonlySet<NodeId>
): Set<NodeId> {
	return new Set(
		[...copied].filter((id) => {
			const connector = resolveConnector(document.nodes[id]);
			return connector && !(copied.has(connector.from.node) && copied.has(connector.to.node));
		})
	);
}

function collectArrangement(
	width: number,
	roots: readonly NodeId[],
	readFrame: (id: NodeId) => Frame | undefined
): Arrangement | undefined {
	const frames: Record<NodeId, Frame> = {};
	for (const id of roots) {
		const frame = readFrame(id);
		if (!frame) return undefined;
		frames[id] = frame;
	}
	return { width, frames };
}

function arrangeRoots(
	document: ArticleDocument,
	container: DocumentNode,
	roots: readonly NodeId[],
	canvas: MeasuredCanvas
): Arrangements {
	const arrangements: Arrangements = {};
	for (const breakpoint of BREAKPOINTS) {
		const layout = resolveLayout(container, breakpoint);
		if (layout?.source !== breakpoint) continue;
		const arrangement = collectArrangement(layout.width, roots, (id) =>
			resolveFrame(document.nodes[id].frames as Frames | undefined, layout)
		);
		if (arrangement) arrangements[breakpoint] = arrangement;
	}
	if (resolveLayout(container, canvas.breakpoint)) return arrangements;
	const measured = collectArrangement(canvas.width, roots, (id) => {
		const box = canvas.boxes.get(id);
		if (!box) return undefined;
		const frame = canonicalizeFrame({ ...box, z: 0 });
		return { ...frame, width: Math.max(frame.width, 1), height: Math.max(frame.height, 1) };
	});
	if (measured) arrangements[canvas.breakpoint] = measured;
	return arrangements;
}

function collectSources(
	document: ArticleDocument,
	cited: readonly SourceId[]
): Record<SourceId, CitableSource> {
	const sources: Record<SourceId, CitableSource> = {};
	for (const id of cited) {
		const source = findCitableSource(document, id);
		if (source && Object.keys(source).length === 1) sources[id] = source;
	}
	return sources;
}

export function copyElements(
	document: ArticleDocument,
	ids: readonly NodeId[],
	canvas: MeasuredCanvas
): CopiedElements | 'too-large' | undefined {
	const tree = buildDocumentTree(document);
	if (describeCopyBlocker(document, tree, ids) !== undefined) return undefined;
	const copied = new Set(ids.flatMap((id) => listSubtree(tree, id)));
	const detached = listDetachedConnectors(document, copied);
	const isKept = (id: NodeId) => !detached.has(id);
	const roots = tree.order.filter((id) => ids.includes(id)).filter(isKept);
	const placed = roots.filter((id) => !isConnector(document.nodes[id]));
	const containerId = placed.length > 0 && mapLayoutContainers(document, tree).get(placed[0]);
	if (!containerId) return undefined;

	const nodes: Record<NodeId, DocumentNode> = {};
	for (const id of [...copied].filter(isKept)) {
		const { frames, ...node } = withoutLock(document.nodes[id]);
		nodes[id] = roots.includes(id) || frames === undefined ? node : { ...node, frames };
		if (Array.isArray(node.children)) {
			nodes[id].children = (tree.children.get(id) ?? []).filter(isKept);
		}
	}

	const cited = listCitedSources(Object.values(nodes));
	const sources = collectSources(document, cited);
	const container = document.nodes[containerId];
	const arrangements = arrangeRoots(document, container, placed, canvas);
	const payload = serializeClipboard({
		origin: document.root,
		roots,
		nodes,
		sources,
		arrangements
	});
	if (payload.length > MAX_CLIPBOARD_LENGTH) return 'too-large';
	const content = parseClipboard(payload);
	return (
		content && {
			content,
			payload,
			leftOutConnectors: detached.size,
			leftOutSources: cited.length - Object.keys(sources).length
		}
	);
}
