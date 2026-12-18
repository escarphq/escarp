// SPDX-License-Identifier: AGPL-3.0-only

import { resolveFrame, type ResolvedLayouts } from '#lib/features/documents/layout.ts';
import type { Breakpoint, DocumentNode, Frame, Frames } from '#lib/features/documents/types.ts';
import type { LayoutMode } from '../canvas/canvas-editor.svelte.ts';

export type PlacementStatus = LayoutMode | 'missing' | 'mixed';

export interface Placement {
	breakpoint: Breakpoint;
	status: PlacementStatus;
	source: Breakpoint | undefined;
	frame: Frame | undefined;
}

export const INSPECTED_BREAKPOINTS: readonly Breakpoint[] = ['wide', 'medium', 'compact'];

export function readLayoutMode(layouts: ResolvedLayouts, breakpoint: Breakpoint): LayoutMode {
	const layout = layouts[breakpoint];
	if (!layout) return 'flow';
	return layout.source === breakpoint ? 'own' : 'inherited';
}

export function placeNode(
	layouts: ResolvedLayouts,
	node: DocumentNode,
	breakpoint: Breakpoint
): Placement {
	const layout = layouts[breakpoint];
	const mode = readLayoutMode(layouts, breakpoint);
	if (!layout) return { breakpoint, status: mode, source: undefined, frame: undefined };
	const frame = resolveFrame(node.frames as Frames | undefined, layout);
	return { breakpoint, status: frame ? mode : 'missing', source: layout.source, frame };
}

function combinePlacements(breakpoint: Breakpoint, placements: readonly Placement[]): Placement {
	const [first] = placements;
	if (placements.length === 1) return first;
	const shared = placements.every((placement) => placement.status === first.status);
	return {
		breakpoint,
		status: shared ? first.status : 'mixed',
		source: first.source,
		frame: undefined
	};
}

export function listPlacements(
	layouts: ResolvedLayouts,
	nodes: readonly DocumentNode[]
): Placement[] {
	if (nodes.length === 0) return [];
	return INSPECTED_BREAKPOINTS.map((breakpoint) =>
		combinePlacements(
			breakpoint,
			nodes.map((node) => placeNode(layouts, node, breakpoint))
		)
	);
}
