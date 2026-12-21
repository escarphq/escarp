// SPDX-License-Identifier: AGPL-3.0-only

import type { Point } from '../canvas/geometry.ts';
import type { TableEditor } from './table-editor.svelte.ts';
import {
	edgesOf,
	findNearestEdge,
	findSlot,
	toLocalPoint,
	type Slot,
	type TableGeometry
} from './table-geometry.ts';
import type { TableAxis } from './table-model.ts';
import { readColumnShares } from './table-widths.ts';

const DRAG_THRESHOLD = 4;
const FULL_SHARE = 100;

interface CellDrag {
	kind: 'cells';
	origin: Slot;
	keepsText: boolean;
}

interface BorderDrag {
	kind: 'border';
	border: number;
	change: number;
}

interface LineDrag {
	kind: 'lines';
	axis: TableAxis;
	target: number | undefined;
}

type Drag = (CellDrag | BorderDrag | LineDrag) & { pointerId: number; from: Point; moved: boolean };

export class TableDrag {
	readonly #table: TableEditor;
	#drag = $state.raw<Drag | undefined>();

	constructor(table: TableEditor) {
		this.#table = table;
	}

	get active(): boolean {
		return this.#drag !== undefined;
	}

	get border(): number | undefined {
		return this.#drag?.kind === 'border' ? this.#drag.border : undefined;
	}

	get dropLine(): { axis: TableAxis; index: number } | undefined {
		const drag = this.#drag;
		if (drag?.kind !== 'lines' || drag.target === undefined) return undefined;
		return { axis: drag.axis, index: drag.target };
	}

	startCells(pointerId: number, from: Point, geometry: TableGeometry, extend: boolean) {
		const slot = findSlot(geometry, from);
		this.#table.select(slot, extend);
		this.#drag = {
			kind: 'cells',
			origin: slot,
			keepsText: false,
			pointerId,
			from,
			moved: extend
		};
	}

	startInText(pointerId: number, from: Point, geometry: TableGeometry) {
		const origin = findSlot(geometry, from);
		this.#drag = { kind: 'cells', origin, keepsText: true, pointerId, from, moved: false };
	}

	startBorder(pointerId: number, from: Point, border: number) {
		this.#table.text.finish();
		this.#drag = { kind: 'border', border, change: 0, pointerId, from, moved: false };
	}

	startLines(pointerId: number, from: Point, axis: TableAxis, index: number, extend: boolean) {
		const table = this.#table;
		const { start, count } = table.linesOf(axis);
		const selected = table.coversLines(axis) && index >= start && index < start + count;
		if (!selected || extend) table.selectLines(axis, index, extend);
		this.#drag = { kind: 'lines', axis, target: undefined, pointerId, from, moved: false };
	}

	move(pointerId: number, point: Point, geometry: TableGeometry): boolean {
		const drag = this.#drag;
		if (!drag || drag.pointerId !== pointerId) return false;
		const local = toLocalPoint(geometry, point);
		const from = drag.from;
		if (drag.kind === 'cells') return this.#extendCells(drag, findSlot(geometry, local));
		if (!drag.moved && Math.hypot(local.x - from.x, local.y - from.y) < DRAG_THRESHOLD)
			return false;
		if (drag.kind === 'border') {
			const { columns } = geometry;
			const width = columns[columns.length - 1] - columns[0];
			const change = ((local.x - from.x) / width) * FULL_SHARE;
			this.#drag = { ...drag, change, moved: true };
			this.#table.previewBorder(drag.border, change);
			return true;
		}
		const position = drag.axis === 'row' ? local.y : local.x;
		const target = findNearestEdge(edgesOf(geometry, drag.axis), position);
		this.#drag = { ...drag, target, moved: true };
		return true;
	}

	#extendCells(drag: Drag & CellDrag, slot: Slot): boolean {
		const table = this.#table;
		const origin = table.placedAt(drag.origin);
		if (!drag.moved && table.placedAt(slot) === origin) return false;
		if (drag.keepsText && !drag.moved) table.select(drag.origin);
		table.select(slot, true);
		this.#drag = { ...drag, moved: true };
		return true;
	}

	finish(pointerId: number): 'click' | 'drag' | undefined {
		const drag = this.#drag;
		if (!drag || drag.pointerId !== pointerId) return undefined;
		this.#drag = undefined;
		const table = this.#table;
		if (drag.kind === 'border' && drag.moved) table.moveBorder(drag.border, drag.change);
		if (drag.kind === 'lines' && drag.target !== undefined) {
			table.moveSelected(drag.axis, drag.target);
		}
		return drag.kind === 'cells' && !drag.moved && !drag.keepsText ? 'click' : 'drag';
	}

	cancel(): boolean {
		const drag = this.#drag;
		if (!drag) return false;
		this.#drag = undefined;
		if (drag.kind === 'border') this.#table.cancelPreview();
		return true;
	}

	describeBorder(): { before: number; after: number } | undefined {
		const { node } = this.#table;
		if (this.border === undefined || !node) return undefined;
		const shares = readColumnShares(node);
		return { before: Math.round(shares[this.border - 1]), after: Math.round(shares[this.border]) };
	}
}
