// SPDX-License-Identifier: AGPL-3.0-only

export interface ItemBox {
	left: number;
	top: number;
	width: number;
	height: number;
}

type Direction = 'up' | 'down';

const VERTICAL_KEYS: Readonly<Record<string, Direction>> = {
	ArrowUp: 'up',
	ArrowDown: 'down'
};

const HORIZONTAL_STEPS: Readonly<Record<string, number>> = {
	ArrowLeft: -1,
	ArrowRight: 1
};

const ROW_TOLERANCE = 1;

function centerOf(item: ItemBox): { x: number; y: number } {
	return { x: item.left + item.width / 2, y: item.top + item.height / 2 };
}

function findVerticalNeighbor(
	boxes: readonly ItemBox[],
	index: number,
	direction: Direction
): number {
	const origin = centerOf(boxes[index]);
	const candidates = boxes
		.map((item, candidateIndex) => ({ candidateIndex, center: centerOf(item) }))
		.filter(({ center }) =>
			direction === 'down'
				? center.y > origin.y + ROW_TOLERANCE
				: center.y < origin.y - ROW_TOLERANCE
		);
	if (candidates.length === 0) return index;
	const rowDistance = (y: number) => Math.abs(y - origin.y);
	const nearestRow = Math.min(...candidates.map(({ center }) => rowDistance(center.y)));
	const row = candidates.filter(
		({ center }) => rowDistance(center.y) - nearestRow <= ROW_TOLERANCE
	);
	row.sort((a, b) => Math.abs(a.center.x - origin.x) - Math.abs(b.center.x - origin.x));
	return row[0].candidateIndex;
}

export function findNextItem(
	boxes: readonly ItemBox[],
	index: number,
	key: string
): number | undefined {
	const last = boxes.length - 1;
	if (last < 0 || index < 0 || index > last) return undefined;
	if (key === 'Home') return 0;
	if (key === 'End') return last;
	if (key in HORIZONTAL_STEPS) {
		return Math.min(Math.max(index + HORIZONTAL_STEPS[key], 0), last);
	}
	const direction = VERTICAL_KEYS[key];
	return direction ? findVerticalNeighbor(boxes, index, direction) : undefined;
}
