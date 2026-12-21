// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import { isOpaque, layColorOver, measureContrast } from '#lib/features/documents/color-contrast.ts';
import { deriveHeadingLevels } from '#lib/features/documents/headings.ts';
import { resolveNodeStyle } from '#lib/features/documents/node-style.ts';
import type { DocumentTree } from '#lib/features/documents/tree.ts';
import type { ArticleDocument, NodeId } from '#lib/features/documents/types.ts';
import { findDefaultTypography } from '../style/default-typography.ts';
import type { Diagnostic } from './diagnostics.ts';

type Backdrop =
	{ kind: 'colors'; colors: readonly string[] } | { kind: 'image' } | { kind: 'open' };

const MIN_TEXT_SIZE = 12;
const MIN_CONTRAST = 4.5;
const MIN_LARGE_CONTRAST = 3;
const LARGE_SIZE = 24;
const LARGE_BOLD_SIZE = 18.66;
const BOLD_WEIGHT = 700;
const MAX_BACKDROP_COLORS = 64;

function mapParents(tree: DocumentTree): Map<NodeId, NodeId> {
	return new Map(
		[...tree.children].flatMap(([parent, children]) =>
			children.map((child) => [child, parent] as const)
		)
	);
}

function layColors(top: readonly string[], base: readonly string[]): string[] {
	const layered = base.flatMap((below) => top.map((above) => layColorOver(above, below)));
	return [...new Set(layered)].slice(0, MAX_BACKDROP_COLORS);
}

function findBackdrop(
	document: ArticleDocument,
	parents: ReadonlyMap<NodeId, NodeId>,
	start: NodeId
): Backdrop {
	const translucent: (readonly string[])[] = [];
	for (let id: NodeId | undefined = start; id !== undefined; id = parents.get(id)) {
		const { background } = resolveNodeStyle(document.nodes[id]);
		if (background?.image && background.image.opacity > 0) return { kind: 'image' };
		const layers = [
			background?.gradient?.stops.map(({ color }) => color),
			background?.color === undefined ? undefined : [background.color]
		];
		for (const colors of layers) {
			if (!colors) continue;
			if (colors.every(isOpaque)) {
				return {
					kind: 'colors',
					colors: translucent.reduceRight((base, top) => layColors(top, base), colors)
				};
			}
			translucent.push(colors);
		}
	}
	return { kind: 'open' };
}

function formatRatio(ratio: number): string {
	return (Math.floor(ratio * 10) / 10).toString();
}

function checkTextColor(
	nodeId: NodeId,
	color: string,
	large: boolean,
	backdrop: Backdrop
): Diagnostic[] {
	if (backdrop.kind === 'image') return [];
	if (backdrop.kind === 'open') {
		return [
			{
				id: `text-without-background:${nodeId}`,
				severity: 'info',
				message: m.studio_diagnostic_text_without_background(),
				nodeId
			}
		];
	}
	const contrast = Math.min(
		...backdrop.colors.map((base) => measureContrast(layColorOver(color, base), base))
	);
	const required = large ? MIN_LARGE_CONTRAST : MIN_CONTRAST;
	if (contrast >= required) return [];
	return [
		{
			id: `text-contrast:${nodeId}`,
			severity: 'warning',
			message: m.studio_diagnostic_text_contrast({ ratio: formatRatio(contrast), required }),
			nodeId
		}
	];
}

export function checkStyles(document: ArticleDocument, tree: DocumentTree): Diagnostic[] {
	const parents = mapParents(tree);
	const headingLevels = deriveHeadingLevels(document, tree);
	return tree.order.flatMap((nodeId): Diagnostic[] => {
		const node = document.nodes[nodeId];
		const { typography } = resolveNodeStyle(node);
		if (!typography) return [];
		const defaults = findDefaultTypography(node, headingLevels.get(nodeId));
		const size = typography.size ?? defaults.size;
		const bold = (typography.weight ?? defaults.weight) >= BOLD_WEIGHT;
		const large = size >= (bold ? LARGE_BOLD_SIZE : LARGE_SIZE);
		const diagnostics: Diagnostic[] = [];
		if (size < MIN_TEXT_SIZE) {
			diagnostics.push({
				id: `small-text:${nodeId}`,
				severity: 'warning',
				message: m.studio_diagnostic_small_text({ size, minimum: MIN_TEXT_SIZE }),
				nodeId
			});
		}
		if (typography.color !== undefined) {
			const backdrop = findBackdrop(document, parents, nodeId);
			diagnostics.push(...checkTextColor(nodeId, typography.color, large, backdrop));
		}
		return diagnostics;
	});
}
