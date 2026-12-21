// SPDX-License-Identifier: AGPL-3.0-only

import type { ConnectorGeometry } from '#lib/features/documents/connector-geometry.ts';
import type { ConnectorLayouts } from '#lib/features/documents/connectors.ts';
import { BREAKPOINTS } from '#lib/features/documents/layout.ts';
import type { Breakpoint, LineStyle } from '#lib/features/documents/types.ts';
import type { BreakpointLengths } from './context.ts';
import { formatPlacedFrames, type PlacedFrames } from './layout-style.ts';

export interface ConnectorDrawing {
	geometry: ConnectorGeometry;
	breakpoints: Breakpoint[];
}

export interface StrokePaint {
	color: string;
	opacity: number;
}

const OPAQUE_COLOR_LENGTH = 7;
const MAX_CHANNEL = 255;
const DASH_LENGTH = 3;
const DASH_GAP = 2;

export function listConnectorDrawings(layouts: ConnectorLayouts): ConnectorDrawing[] {
	const drawings: ConnectorDrawing[] = [];
	for (const breakpoint of BREAKPOINTS) {
		const geometry = layouts[breakpoint];
		if (!geometry) continue;
		const known = drawings.find((drawing) => drawing.geometry.line === geometry.line);
		if (known) known.breakpoints.push(breakpoint);
		else drawings.push({ geometry, breakpoints: [breakpoint] });
	}
	return drawings;
}

export function formatConnectorStyle(layouts: ConnectorLayouts, z: number): string {
	const frames: PlacedFrames = {};
	const trims: BreakpointLengths = {};
	for (const breakpoint of BREAKPOINTS) {
		const bounds = layouts[breakpoint]?.bounds;
		if (!bounds) continue;
		frames[breakpoint] = { ...bounds, z };
		trims[breakpoint] = bounds.y + bounds.height;
	}
	return formatPlacedFrames(frames, trims);
}

export function splitStrokeColor(color: string): StrokePaint {
	const alpha = color.slice(OPAQUE_COLOR_LENGTH);
	return {
		color: color.slice(0, OPAQUE_COLOR_LENGTH),
		opacity: alpha === '' ? 1 : Number.parseInt(alpha, 16) / MAX_CHANNEL
	};
}

export function formatDashes(line: LineStyle | undefined, width: number): string | undefined {
	if (line === undefined) return undefined;
	return line === 'dotted' ? `0 ${DASH_GAP * width}` : `${DASH_LENGTH * width} ${DASH_GAP * width}`;
}
