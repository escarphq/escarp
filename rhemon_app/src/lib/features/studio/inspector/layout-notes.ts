// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import type { Breakpoint } from '#lib/features/documents/types.ts';
import type { LayoutMode } from '../canvas/canvas-editor.svelte.ts';
import { BREAKPOINT_LABELS } from '../session/studio-session.svelte.ts';

export const LAYOUT_MODE_LABELS: Readonly<Record<LayoutMode, string>> = {
	get own() {
		return m.studio_layout_mode_own();
	},
	get inherited() {
		return m.studio_layout_mode_inherited();
	},
	get flow() {
		return m.studio_layout_mode_flow();
	}
};

export function describeLayoutMode(mode: LayoutMode, breakpoint: Breakpoint): string {
	const label = BREAKPOINT_LABELS[breakpoint];
	switch (mode) {
		case 'own':
			return m.studio_layout_note_own({ label });
		case 'inherited':
			return m.studio_layout_note_inherited({ label });
		case 'flow':
			return m.studio_layout_note_flow({ label });
	}
}

export function describeFrameLock(
	mode: LayoutMode,
	breakpoint: Breakpoint,
	movable: boolean
): string | undefined {
	if (mode === 'flow') return m.studio_layout_flow_frame_reason();
	if (mode === 'inherited') {
		return m.studio_layout_frame_lock_inherited({ label: BREAKPOINT_LABELS[breakpoint] });
	}
	return movable ? undefined : m.studio_layout_immovable_frame_reason();
}
