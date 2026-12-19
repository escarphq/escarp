// SPDX-License-Identifier: AGPL-3.0-only

import { numberCitedSources } from '#lib/features/documents/citations.ts';
import { deriveHeadingLevels, type HeadingLevel } from '#lib/features/documents/headings.ts';
import {
	mapLayoutContainers,
	resolveLayouts,
	type ResolvedLayouts
} from '#lib/features/documents/layout.ts';
import {
	buildDocumentTree,
	listReadingOrder,
	type DocumentTree
} from '#lib/features/documents/tree.ts';
import type {
	ArticleDocument,
	DocumentNode,
	NodeId,
	SourceId
} from '#lib/features/documents/types.ts';
import type { MediaProblemResolver, MediaResolver } from './media.ts';

export interface RenderContext {
	document: ArticleDocument;
	tree: DocumentTree;
	headingLevels: ReadonlyMap<NodeId, HeadingLevel>;
	citationNumbers: ReadonlyMap<SourceId, number>;
	layouts: ResolvedLayouts;
	frameLayouts: ReadonlyMap<NodeId, ResolvedLayouts>;
	resolveMedia: MediaResolver;
	describeMediaProblem: MediaProblemResolver;
	priorityFigureId: NodeId | undefined;
}

export interface NodeProps<Node extends DocumentNode = DocumentNode> {
	id: NodeId;
	node: Node;
	context: RenderContext;
}

const NO_LAYOUTS: ResolvedLayouts = {};

function mapFrameLayouts(
	document: ArticleDocument,
	tree: DocumentTree
): Map<NodeId, ResolvedLayouts> {
	const resolved = new Map<NodeId, ResolvedLayouts>();
	const frameLayouts = new Map<NodeId, ResolvedLayouts>();
	for (const [id, container] of mapLayoutContainers(document, tree)) {
		let layouts = resolved.get(container);
		if (!layouts) {
			layouts = resolveLayouts(document.nodes[container]);
			resolved.set(container, layouts);
		}
		frameLayouts.set(id, layouts);
	}
	return frameLayouts;
}

export function findFrameLayouts(context: RenderContext, id: NodeId): ResolvedLayouts {
	return context.frameLayouts.get(id) ?? NO_LAYOUTS;
}

export function createRenderContext(
	document: ArticleDocument,
	resolveMedia: MediaResolver,
	describeMediaProblem: MediaProblemResolver = () => undefined
): RenderContext {
	const tree = buildDocumentTree(document);
	const readingOrder = listReadingOrder(document, tree);
	return {
		document,
		tree,
		headingLevels: deriveHeadingLevels(document, tree),
		citationNumbers: numberCitedSources(document, readingOrder),
		layouts: resolveLayouts(document.nodes[document.root]),
		frameLayouts: mapFrameLayouts(document, tree),
		resolveMedia,
		describeMediaProblem,
		priorityFigureId: readingOrder.find((id) => document.nodes[id].type === 'figure')
	};
}
