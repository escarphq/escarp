// SPDX-License-Identifier: AGPL-3.0-only

import { measureCanvases } from '#lib/features/documents/canvas-height.ts';
import { numberCitedSources } from '#lib/features/documents/citations.ts';
import { layoutConnectors, type ConnectorLayouts } from '#lib/features/documents/connectors.ts';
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
	Breakpoint,
	DocumentNode,
	NodeId,
	SourceId
} from '#lib/features/documents/types.ts';
import type { FormulaResolver } from '#lib/features/formulas/math-tree.ts';
import type { MediaProblemResolver, MediaResolver } from './media.ts';

export type Edition = 'classic';

export type BreakpointLengths = Partial<Record<Breakpoint, number>>;

export interface RenderContext {
	document: ArticleDocument;
	tree: DocumentTree;
	headingLevels: ReadonlyMap<NodeId, HeadingLevel>;
	citationNumbers: ReadonlyMap<SourceId, number>;
	layouts: ResolvedLayouts;
	frameLayouts: ReadonlyMap<NodeId, ResolvedLayouts>;
	canvasHeights: ReadonlyMap<NodeId, BreakpointLengths>;
	frameTrims: ReadonlyMap<NodeId, BreakpointLengths>;
	connectors: ReadonlyMap<NodeId, ConnectorLayouts>;
	resolveMedia: MediaResolver;
	describeMediaProblem: MediaProblemResolver;
	resolveFormula: FormulaResolver;
	priorityFigureId: NodeId | undefined;
	edition?: Edition;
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

function measureLengths(
	document: ArticleDocument,
	tree: DocumentTree
): Pick<RenderContext, 'canvasHeights' | 'frameTrims'> {
	const canvasHeights = new Map<NodeId, BreakpointLengths>();
	const frameTrims = new Map<NodeId, BreakpointLengths>();
	for (const { container, breakpoint, layout, height, extents } of measureCanvases(
		document,
		tree
	)) {
		canvasHeights.set(container, { ...canvasHeights.get(container), [breakpoint]: height });
		for (const { id, excess, spansCanvas } of extents) {
			const trim = excess + (spansCanvas ? layout.paddingBottom : 0);
			if (trim !== 0) frameTrims.set(id, { ...frameTrims.get(id), [breakpoint]: trim });
		}
	}
	return { canvasHeights, frameTrims };
}

export function findFrameLayouts(context: RenderContext, id: NodeId): ResolvedLayouts {
	return context.frameLayouts.get(id) ?? NO_LAYOUTS;
}

export function createRenderContext(
	document: ArticleDocument,
	resolveMedia: MediaResolver,
	describeMediaProblem: MediaProblemResolver = () => undefined,
	resolveFormula: FormulaResolver = () => undefined,
	edition?: Edition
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
		...measureLengths(document, tree),
		connectors: layoutConnectors(document, tree),
		resolveMedia,
		describeMediaProblem,
		resolveFormula,
		priorityFigureId: readingOrder.find((id) => document.nodes[id].type === 'figure'),
		edition
	};
}
