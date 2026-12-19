// SPDX-License-Identifier: AGPL-3.0-only

import type { Breakpoint } from '#lib/features/documents/types.ts';
import type { LayoutMode } from '../canvas/canvas-editor.svelte.ts';
import { BREAKPOINT_LABELS } from '../session/studio-session.svelte.ts';

export const LAYOUT_MODE_LABELS: Readonly<Record<LayoutMode, string>> = {
	own: 'Free layout',
	inherited: 'Inherited',
	flow: 'Reading flow'
};

export const FLOW_FRAME_REASON =
	'This breakpoint uses reading flow. Positions apply to free layouts.';
export const IMMOVABLE_FRAME_REASON = 'This element cannot be positioned on the canvas.';

export function describeLayoutMode(mode: LayoutMode, breakpoint: Breakpoint): string {
	const label = BREAKPOINT_LABELS[breakpoint];
	switch (mode) {
		case 'own':
			return `${label} has its own free layout. Elements keep their positions at this width.`;
		case 'inherited':
			return `${label} is scaled from the Desktop layout. Change positions on Desktop.`;
		case 'flow':
			return `${label} shows the article in reading order. Free positions do not apply.`;
	}
}

export function describeFrameLock(
	mode: LayoutMode,
	breakpoint: Breakpoint,
	movable: boolean
): string | undefined {
	if (mode === 'flow') return FLOW_FRAME_REASON;
	if (mode === 'inherited') {
		return `${BREAKPOINT_LABELS[breakpoint]} is scaled from the Desktop layout. Editing here would need its own layout, which Studio cannot create yet.`;
	}
	return movable ? undefined : IMMOVABLE_FRAME_REASON;
}
