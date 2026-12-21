// SPDX-License-Identifier: AGPL-3.0-only

import { canonicalizeFrame } from '#lib/features/documents/layout.ts';
import { setFrame, type Operation } from '#lib/features/documents/operations.ts';
import type { Breakpoint, Frame, NodeId } from '#lib/features/documents/types.ts';
import { boundingRect, type Box, type Rect } from './geometry.ts';

export interface Growth {
	id: NodeId;
	height: number;
	covered: readonly NodeId[];
}

const TOLERANCE = 1;

function toRect(frame: Frame): Rect {
	return boundingRect({ ...frame, rotation: frame.rotation ?? 0 });
}

function overlaps(a: Rect, b: Rect): boolean {
	return a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height;
}

export function collectFrames(
	ids: Iterable<NodeId>,
	readFrame: (id: NodeId) => Frame | undefined
): ReadonlyMap<NodeId, Frame> {
	const frames = new Map<NodeId, Frame>();
	for (const id of ids) {
		const frame = readFrame(id);
		if (frame) frames.set(id, frame);
	}
	return frames;
}

export function collectHeights(boxes: ReadonlyMap<NodeId, Box>): ReadonlyMap<NodeId, number> {
	return new Map([...boxes].map(([id, box]) => [id, box.height]));
}

export function findGrowth(
	frames: ReadonlyMap<NodeId, Frame>,
	heights: ReadonlyMap<NodeId, number>
): Growth[] {
	return [...frames].flatMap(([id, frame]) => {
		const height = heights.get(id);
		if (height === undefined || (frame.rotation ?? 0) !== 0) return [];
		if (height <= frame.height + TOLERANCE) return [];
		const grown = {
			x: frame.x,
			y: frame.y + frame.height,
			width: frame.width,
			height: height - frame.height
		};
		const covered = [...frames]
			.filter(([other, otherFrame]) => {
				const rect = toRect(otherFrame);
				return other !== id && rect.y > frame.y && overlaps(grown, rect);
			})
			.map(([other]) => other);
		return covered.length > 0 ? [{ id, height, covered }] : [];
	});
}

export function makeRoomBelow(
	frames: ReadonlyMap<NodeId, Frame>,
	breakpoint: Breakpoint,
	{ id, height, covered }: Growth
): Operation[] {
	const frame = frames.get(id);
	if (!frame) return [];
	const bottom = frame.y + frame.height;
	const coveredTops = covered.map((other) => toRect(frames.get(other) as Frame).y);
	const threshold = Math.min(bottom, ...coveredTops);
	const shift = height - frame.height + Math.max(bottom - threshold, 0);
	const moved = [...frames]
		.filter(([other, otherFrame]) => other !== id && toRect(otherFrame).y >= threshold)
		.map(([other, otherFrame]) =>
			setFrame(other, breakpoint, canonicalizeFrame({ ...otherFrame, y: otherFrame.y + shift }))
		);
	return [setFrame(id, breakpoint, canonicalizeFrame({ ...frame, height })), ...moved];
}
