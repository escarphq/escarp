// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { LIBRARY } from './library.ts';
import { findBlockPreview, PREVIEW_VIEW_BOX, type PreviewMark } from './previews.ts';

interface Bounds {
	left: number;
	top: number;
	right: number;
	bottom: number;
}

const CENTER_TOLERANCE = 1.5;

function pathPoints(d: string): [number, number][] {
	const tokens = d.match(/[A-Za-z]|-?\d*\.?\d+/g) ?? [];
	const points: [number, number][] = [];
	let command = '';
	let x = 0;
	let y = 0;
	let index = 0;
	const next = () => Number(tokens[index++]);
	while (index < tokens.length) {
		if (/[A-Za-z]/.test(tokens[index])) command = tokens[index++];
		if (command === 'Z') continue;
		if (command === 'H') x = next();
		else if (command === 'V') y = next();
		else if (command === 'A') {
			index += 5;
			x = next();
			y = next();
		} else {
			x = next();
			y = next();
		}
		points.push([x, y]);
	}
	return points;
}

function markBounds(mark: PreviewMark): Bounds {
	switch (mark.kind) {
		case 'rect':
			return {
				left: mark.x,
				top: mark.y,
				right: mark.x + mark.width,
				bottom: mark.y + mark.height
			};
		case 'circle':
			return {
				left: mark.x - mark.radius,
				top: mark.y - mark.radius,
				right: mark.x + mark.radius,
				bottom: mark.y + mark.radius
			};
		case 'line':
			return {
				left: Math.min(mark.x1, mark.x2),
				top: Math.min(mark.y1, mark.y2),
				right: Math.max(mark.x1, mark.x2),
				bottom: Math.max(mark.y1, mark.y2)
			};
		case 'path': {
			const points = pathPoints(mark.d);
			const xs = points.map(([x]) => x);
			const ys = points.map(([, y]) => y);
			return {
				left: Math.min(...xs),
				top: Math.min(...ys),
				right: Math.max(...xs),
				bottom: Math.max(...ys)
			};
		}
	}
}

function previewBounds(marks: readonly PreviewMark[]): Bounds {
	const all = marks.map(markBounds);
	return {
		left: Math.min(...all.map((bounds) => bounds.left)),
		top: Math.min(...all.map((bounds) => bounds.top)),
		right: Math.max(...all.map((bounds) => bounds.right)),
		bottom: Math.max(...all.map((bounds) => bounds.bottom))
	};
}

const previewIds = LIBRARY.filter((group) => group.display === 'preview').flatMap((group) =>
	group.items.map((item) => item.id)
);

describe('block previews', () => {
	it.each(previewIds)('centres the %s preview in its view box', (id) => {
		const marks = findBlockPreview(id);
		if (!marks) throw new Error(`Missing preview for ${id}`);
		const bounds = previewBounds(marks);

		expect(bounds.left).toBeGreaterThanOrEqual(PREVIEW_VIEW_BOX.x);
		expect(bounds.top).toBeGreaterThanOrEqual(PREVIEW_VIEW_BOX.y);
		expect(bounds.right).toBeLessThanOrEqual(PREVIEW_VIEW_BOX.x + PREVIEW_VIEW_BOX.width);
		expect(bounds.bottom).toBeLessThanOrEqual(PREVIEW_VIEW_BOX.y + PREVIEW_VIEW_BOX.height);
		const centerX = PREVIEW_VIEW_BOX.x + PREVIEW_VIEW_BOX.width / 2;
		const centerY = PREVIEW_VIEW_BOX.y + PREVIEW_VIEW_BOX.height / 2;
		expect(Math.abs((bounds.left + bounds.right) / 2 - centerX)).toBeLessThanOrEqual(
			CENTER_TOLERANCE
		);
		expect(Math.abs((bounds.top + bounds.bottom) / 2 - centerY)).toBeLessThanOrEqual(
			CENTER_TOLERANCE
		);
	});
});
