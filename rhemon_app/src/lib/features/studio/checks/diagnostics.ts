// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import { getMaxCanvasHeight, listTooTallCanvases } from '#lib/features/documents/canvas-height.ts';
import {
	findCitableSource,
	numberCitedSources,
	listUncitedSources
} from '#lib/features/documents/citations.ts';
import { hasVisibleText, listKnownBlocks } from '#lib/features/documents/content.ts';
import {
	BREAKPOINTS,
	mapLayoutContainers,
	resolveFrame,
	resolveLayouts,
	type ResolvedLayout
} from '#lib/features/documents/layout.ts';
import {
	buildDocumentTree,
	isKnownNode,
	listReadingOrder,
	type DocumentTree
} from '#lib/features/documents/tree.ts';
import type {
	ArticleDocument,
	AssetId,
	Breakpoint,
	DocumentNode,
	Frames,
	KnownNodeType,
	NodeId
} from '#lib/features/documents/types.ts';
import {
	describeCanvasWidthMismatch,
	describeTooTallCanvas,
	findCanvasWidthMismatch
} from '../canvas/breakpoints.ts';
import { boundingRect } from '../canvas/geometry.ts';
import { describeFailedProcessing, isInProgress, type MediaEntry } from '../media/media-state.ts';

export type DiagnosticSeverity = 'error' | 'warning' | 'info';

export interface Diagnostic {
	id: string;
	severity: DiagnosticSeverity;
	message: string;
	nodeId?: NodeId;
	breakpoint?: Breakpoint;
}

export type DiagnosticCounts = Readonly<Record<DiagnosticSeverity, number>>;

export const SEVERITY_ORDER: readonly DiagnosticSeverity[] = ['error', 'warning', 'info'];

const PLACEABLE_TYPES: ReadonlySet<string> = new Set<KnownNodeType>([
	'heading',
	'text',
	'figure',
	'facts',
	'shape',
	'path',
	'group',
	'redacted'
]);

export type MediaEntryLookup = (id: AssetId) => MediaEntry | undefined;

interface CheckContext {
	document: ArticleDocument;
	tree: DocumentTree;
}

function isRecord(value: unknown): value is Record<string, unknown> {
	return typeof value === 'object' && value !== null;
}

function isEmptyText(node: DocumentNode): boolean {
	const blocks: unknown = node.blocks;
	if (!Array.isArray(blocks)) return true;
	const known = listKnownBlocks(blocks);
	if (known.length < blocks.filter(isRecord).length) return false;
	return known.every((block) =>
		block.type === 'paragraph'
			? !hasVisibleText(block.content)
			: block.items.every((item) => !hasVisibleText(item))
	);
}

function isMissingAlt(node: DocumentNode): boolean {
	const alt: unknown = node.alt;
	return node.decorative !== true && (typeof alt !== 'string' || alt.trim() === '');
}

function checkContent({ document, tree }: CheckContext): Diagnostic[] {
	const titleId = tree.root === undefined ? undefined : tree.children.get(tree.root)?.[0];
	return tree.order.flatMap((nodeId): Diagnostic[] => {
		const node = document.nodes[nodeId];
		if (!isKnownNode(node)) {
			return [
				{
					id: `unknown-type:${nodeId}`,
					severity: 'info',
					nodeId,
					message: m.studio_diagnostic_unknown_type({ type: node.type })
				}
			];
		}
		if (node.type === 'heading' && !hasVisibleText(node.content)) {
			return nodeId === titleId
				? [
						{
							id: `empty-title:${nodeId}`,
							severity: 'error',
							nodeId,
							message: m.studio_diagnostic_empty_title()
						}
					]
				: [
						{
							id: `empty-heading:${nodeId}`,
							severity: 'warning',
							nodeId,
							message: m.studio_diagnostic_empty_heading()
						}
					];
		}
		if (node.type === 'text' && isEmptyText(node)) {
			return [
				{
					id: `empty-text:${nodeId}`,
					severity: 'warning',
					nodeId,
					message: m.studio_diagnostic_empty_text()
				}
			];
		}
		if (node.type === 'figure' && isMissingAlt(node)) {
			return [
				{
					id: `missing-alt:${nodeId}`,
					severity: 'error',
					nodeId,
					message: m.studio_diagnostic_missing_alt()
				}
			];
		}
		return [];
	});
}

function checkFrame(
	nodeId: NodeId,
	breakpoint: Breakpoint,
	frames: Frames | undefined,
	layout: ResolvedLayout
): Diagnostic | undefined {
	const frame = resolveFrame(frames, layout);
	const location = { nodeId, breakpoint };
	if (!frame) {
		return {
			id: `missing-frame:${breakpoint}:${nodeId}`,
			severity: 'error',
			message: m.studio_diagnostic_missing_frame(),
			...location
		};
	}
	const bounds = boundingRect({ ...frame, rotation: frame.rotation ?? 0 });
	const right = bounds.x + bounds.width;
	const bottom = bounds.y + bounds.height;
	if (right <= 0 || bounds.x >= layout.width || bottom <= 0) {
		return {
			id: `outside-canvas:${breakpoint}:${nodeId}`,
			severity: 'warning',
			message: m.studio_diagnostic_outside_canvas(),
			...location
		};
	}
	if (bounds.x < 0 || right > layout.width || bounds.y < 0) {
		return {
			id: `past-canvas:${breakpoint}:${nodeId}`,
			severity: 'warning',
			message: m.studio_diagnostic_past_canvas(),
			...location
		};
	}
	return undefined;
}

function resolveOwnLayouts(container: DocumentNode | undefined) {
	const layouts = resolveLayouts(container);
	return BREAKPOINTS.flatMap((breakpoint) => {
		const layout = layouts[breakpoint];
		return layout?.source === breakpoint ? [{ breakpoint, layout }] : [];
	});
}

function checkCanvasWidths(context: CheckContext): Diagnostic[] {
	const { document, tree } = context;
	const article = tree.root === undefined ? undefined : document.nodes[tree.root];
	return resolveOwnLayouts(article).flatMap(({ breakpoint, layout }): Diagnostic[] => {
		const mismatch = findCanvasWidthMismatch(breakpoint, layout.width);
		if (!mismatch) return [];
		return [
			{
				id: `canvas-width:${breakpoint}`,
				severity: 'warning',
				message: describeCanvasWidthMismatch(mismatch),
				breakpoint
			}
		];
	});
}

function checkCanvasHeights({ document, tree }: CheckContext): Diagnostic[] {
	const limit = getMaxCanvasHeight(document);
	return listTooTallCanvases(document, tree)
		.filter(({ breakpoint, layout }) => layout.source === breakpoint)
		.map(({ container, breakpoint }) => ({
			id: `canvas-height:${breakpoint}:${container}`,
			severity: 'warning',
			message: describeTooTallCanvas(breakpoint, limit),
			nodeId: container === tree.root ? undefined : container,
			breakpoint
		}));
}

function checkFrames(context: CheckContext): Diagnostic[] {
	const { document, tree } = context;
	const containers = mapLayoutContainers(document, tree);
	const placeable = tree.order.filter((nodeId) => PLACEABLE_TYPES.has(document.nodes[nodeId].type));
	const layoutsByContainer = new Map<NodeId, ReturnType<typeof resolveOwnLayouts>>();
	return BREAKPOINTS.flatMap((breakpoint) =>
		placeable.flatMap((nodeId) => {
			const containerId = containers.get(nodeId);
			if (containerId === undefined) return [];
			let layouts = layoutsByContainer.get(containerId);
			if (!layouts) {
				layouts = resolveOwnLayouts(document.nodes[containerId]);
				layoutsByContainer.set(containerId, layouts);
			}
			const own = layouts.find((entry) => entry.breakpoint === breakpoint);
			if (!own) return [];
			const frames = document.nodes[nodeId].frames as Frames | undefined;
			const diagnostic = checkFrame(nodeId, breakpoint, frames, own.layout);
			return diagnostic ? [diagnostic] : [];
		})
	);
}

function describeSource(document: ArticleDocument, sourceId: string): string {
	const title: unknown = findCitableSource(document, sourceId)?.csl?.title;
	return typeof title === 'string' && title.trim() !== ''
		? `“${title.trim()}”`
		: m.studio_diagnostic_source_fallback();
}

function checkSources({ document, tree }: CheckContext): Diagnostic[] {
	const cited = numberCitedSources(document, listReadingOrder(document, tree));
	return listUncitedSources(document, cited)
		.filter((sourceId) => findCitableSource(document, sourceId) !== undefined)
		.map((sourceId) => ({
			id: `uncited-source:${sourceId}`,
			severity: 'info',
			message: m.studio_diagnostic_uncited_source({ source: describeSource(document, sourceId) })
		}));
}

function describeMediaIssue(
	entry: MediaEntry
): Pick<Diagnostic, 'severity' | 'message'> | undefined {
	switch (entry.kind) {
		case 'missing':
			return { severity: 'error', message: m.studio_diagnostic_media_missing() };
		case 'removed':
			return { severity: 'warning', message: m.studio_diagnostic_media_removed() };
		case 'available': {
			const { media } = entry;
			if (media.status === 'failed') {
				return { severity: 'error', message: describeFailedProcessing(media) };
			}
			if (isInProgress(media)) {
				return { severity: 'info', message: m.studio_diagnostic_media_processing() };
			}
			if (media.visibility === 'unpublished' && media.releasedAt === null) {
				return { severity: 'warning', message: m.studio_diagnostic_media_private() };
			}
			return undefined;
		}
		default:
			return undefined;
	}
}

function checkMedia({ document, tree }: CheckContext, findMedia: MediaEntryLookup): Diagnostic[] {
	return tree.order.flatMap((nodeId) => {
		const node = document.nodes[nodeId];
		if (node.type !== 'figure' || typeof node.media !== 'string') return [];
		const entry = findMedia(node.media);
		const issue = entry && describeMediaIssue(entry);
		return issue ? [{ id: `media:${nodeId}`, nodeId, ...issue }] : [];
	});
}

export function checkDocument(
	document: ArticleDocument,
	findMedia: MediaEntryLookup = () => undefined
): Diagnostic[] {
	const context = { document, tree: buildDocumentTree(document) };
	const diagnostics = [
		...checkContent(context),
		...checkMedia(context, findMedia),
		...checkCanvasWidths(context),
		...checkCanvasHeights(context),
		...checkFrames(context),
		...checkSources(context)
	];
	return SEVERITY_ORDER.flatMap((severity) =>
		diagnostics.filter((diagnostic) => diagnostic.severity === severity)
	);
}

export function countDiagnostics(diagnostics: readonly Diagnostic[]): DiagnosticCounts {
	const counts = { error: 0, warning: 0, info: 0 };
	for (const diagnostic of diagnostics) counts[diagnostic.severity] += 1;
	return counts;
}

const SEVERITY_COUNTS: Readonly<Record<DiagnosticSeverity, (inputs: { count: number }) => string>> =
	{
		error: m.studio_diagnostic_count_error,
		warning: m.studio_diagnostic_count_warning,
		info: m.studio_diagnostic_count_info
	};

export function summarizeDiagnostics(counts: DiagnosticCounts): string {
	const parts = SEVERITY_ORDER.filter((severity) => counts[severity] > 0).map((severity) => {
		return SEVERITY_COUNTS[severity]({ count: counts[severity] });
	});
	return parts.length === 0 ? m.studio_diagnostic_no_issues() : parts.join(', ');
}

export function highestSeverity(counts: DiagnosticCounts): DiagnosticSeverity | undefined {
	return SEVERITY_ORDER.find((severity) => counts[severity] > 0);
}
