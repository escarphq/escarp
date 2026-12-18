// SPDX-License-Identifier: AGPL-3.0-only

import { BREAKPOINTS, resolveFrame, type ResolvedLayouts } from '#lib/features/documents/layout.ts';
import type { Frames } from '#lib/features/documents/types.ts';

function declare(properties: Record<string, number>): string {
	return Object.entries(properties)
		.map(([name, value]) => `${name}: ${value}`)
		.join('; ');
}

export function listFreeLayoutClasses(layouts: ResolvedLayouts): string[] {
	return BREAKPOINTS.filter((breakpoint) => layouts[breakpoint]).map(
		(breakpoint) => `free-${breakpoint}`
	);
}

export function formatCanvasStyle(layouts: ResolvedLayouts): string {
	const properties: Record<string, number> = {};
	for (const breakpoint of BREAKPOINTS) {
		const layout = layouts[breakpoint];
		if (!layout) continue;
		properties[`--${breakpoint}-canvas-width`] = layout.width;
		properties[`--${breakpoint}-canvas-height`] = layout.height;
	}
	return declare(properties);
}

export function formatFrameStyle(frames: Frames | undefined, layouts: ResolvedLayouts): string {
	const properties: Record<string, number> = {};
	for (const breakpoint of BREAKPOINTS) {
		const layout = layouts[breakpoint];
		const frame = layout && resolveFrame(frames, layout);
		if (!frame) continue;
		properties[`--${breakpoint}-x`] = frame.x;
		properties[`--${breakpoint}-y`] = frame.y;
		properties[`--${breakpoint}-width`] = frame.width;
		properties[`--${breakpoint}-height`] = frame.height;
		properties[`--${breakpoint}-rotation`] = frame.rotation ?? 0;
		properties[`--${breakpoint}-z`] = Math.round(frame.z);
	}
	return declare(properties);
}
