// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import { toPlainText } from '#lib/features/documents/content.ts';
import { generateUuidV7 } from '#lib/features/documents/ids.ts';
import type { CellArea, PlacedCell } from '#lib/features/documents/tables.ts';
import type { NodeId, TableCell, TableLines, TableNode } from '#lib/features/documents/types.ts';
import type { TextCaret, TextEditRequest } from '../canvas/canvas-editor.svelte.ts';
import type { Point } from '../canvas/geometry.ts';
import type { DocumentStore } from '../core/document-store.svelte.ts';
import type { TextEditor, TextEditorOptions } from '../text/text-editor.svelte.ts';
import type { SimpleMarkName } from '../text/schema.ts';
import {
	clearCells,
	findMergeBlocker,
	formatCells,
	hasMergedCells,
	measurePasteArea,
	mergeCells,
	pasteCells,
	setCellFills,
	splitCells,
	toggleCellMark,
	type PastedTable
} from './table-cells.ts';
import { deleteLines, insertLines, moveLines, resizeTable, setHeaderLines } from './table-lines.ts';
import {
	coverSpans,
	isTableNode,
	LINE_LIMITS,
	listCellsIn,
	readCellGrid,
	uniteAreas,
	type CellFormat,
	type TableAxis
} from './table-model.ts';
import type { Slot } from './table-geometry.ts';
import { describeTableChange } from './table-operations.ts';
import { distributeColumns, moveColumnBorder, setColumnShare } from './table-widths.ts';

export type TableStore = Pick<
	DocumentStore,
	'document' | 'committedDocument' | 'commit' | 'preview' | 'cancelPreview' | 'undo' | 'redo'
>;

export interface CellTextHost {
	readonly request: TextEditRequest | undefined;
	start: (cellId: string, place: { caret?: TextCaret; point?: Point }) => void;
	finish: () => void;
	open: (
		request: TextEditRequest,
		mount: HTMLElement,
		returnFocus: () => void,
		options: Pick<TextEditorOptions, 'keys' | 'onPaste'>
	) => TextEditor | undefined;
	listIdentities: () => readonly string[];
}

export interface TableEditorOptions {
	id: NodeId;
	store: TableStore;
	text: CellTextHost;
	start?: Point;
}

interface LineRange {
	start: number;
	count: number;
}

export type Direction = 'up' | 'down' | 'left' | 'right';

type TableChange = (node: TableNode) => TableNode | undefined;

const EMPTY_AREA: CellArea = { row: 0, column: 0, rowspan: 0, colspan: 0 };

function clamp(value: number, max: number): number {
	return Math.min(Math.max(value, 0), Math.max(max, 0));
}

export class TableEditor {
	readonly id: NodeId;
	readonly text: CellTextHost;
	readonly start: Point | undefined;
	readonly #store: TableStore;
	#anchor = $state.raw<Slot | undefined>();
	#focus = $state.raw<Slot | undefined>();
	textEditor = $state.raw<TextEditor | undefined>();
	notice = $state<string | undefined>();

	readonly node = $derived.by((): TableNode | undefined => {
		const node = this.#store.document.nodes[this.id];
		return isTableNode(node) ? node : undefined;
	});
	readonly grid = $derived(this.node && readCellGrid(this.node));
	readonly fullArea = $derived.by((): CellArea => {
		const { grid } = this;
		return grid
			? { row: 0, column: 0, rowspan: grid.rowCount, colspan: grid.columnCount }
			: EMPTY_AREA;
	});
	readonly range = $derived.by((): CellArea | undefined => {
		const anchor = this.placedAt(this.#anchor);
		const focus = this.placedAt(this.#focus);
		if (!anchor || !focus || !this.grid) return undefined;
		return coverSpans(this.grid.cells, uniteAreas(anchor, focus));
	});
	readonly area = $derived(this.range ?? this.fullArea);
	readonly cells = $derived(this.grid ? listCellsIn(this.grid.cells, this.area) : []);

	constructor({ id, store, text, start }: TableEditorOptions) {
		this.id = id;
		this.text = text;
		this.start = start;
		this.#store = store;
	}

	get editingId(): string | undefined {
		return this.text.request?.elementId;
	}

	get focusCell(): PlacedCell<TableCell> | undefined {
		return this.placedAt(this.#focus);
	}

	placedAt(slot: Slot | undefined): PlacedCell<TableCell> | undefined {
		const { grid } = this;
		if (!slot || !grid) return undefined;
		const row = clamp(slot.row, grid.rowCount - 1);
		const column = clamp(slot.column, grid.columnCount - 1);
		return listCellsIn(grid.cells, { row, column, rowspan: 1, colspan: 1 })[0];
	}

	linesOf(axis: TableAxis): LineRange {
		return axis === 'row'
			? { start: this.area.row, count: this.area.rowspan }
			: { start: this.area.column, count: this.area.colspan };
	}

	countLines(axis: TableAxis): number {
		return axis === 'row' ? this.fullArea.rowspan : this.fullArea.colspan;
	}

	coversLines(axis: TableAxis): boolean {
		const { range, fullArea } = this;
		if (!range) return false;
		return axis === 'row' ? range.colspan === fullArea.colspan : range.rowspan === fullArea.rowspan;
	}

	select(slot: Slot, extend = false) {
		this.text.finish();
		this.notice = undefined;
		this.#focus = slot;
		if (!extend || !this.#anchor) this.#anchor = slot;
	}

	selectLines(axis: TableAxis, index: number, extend = false) {
		this.text.finish();
		this.notice = undefined;
		const { rowspan, colspan } = this.fullArea;
		const first = extend && this.#anchor && this.coversLines(axis) ? this.#anchor[axis] : index;
		const across = axis === 'row' ? { column: 0 } : { row: 0 };
		const beyond = axis === 'row' ? { column: colspan - 1 } : { row: rowspan - 1 };
		this.#anchor = { row: first, column: first, ...across };
		this.#focus = { row: index, column: index, ...beyond };
	}

	selectAll() {
		this.text.finish();
		this.#anchor = { row: 0, column: 0 };
		this.#focus = { row: this.fullArea.rowspan - 1, column: this.fullArea.colspan - 1 };
	}

	#stepFrom(direction: Direction): Slot | undefined {
		const from = this.focusCell;
		const slot = this.#focus;
		if (!from || !slot) return undefined;
		const next: Record<Direction, Slot> = {
			up: { row: from.row - 1, column: slot.column },
			down: { row: from.row + from.rowspan, column: slot.column },
			left: { row: slot.row, column: from.column - 1 },
			right: { row: slot.row, column: from.column + from.colspan }
		};
		const { row, column } = next[direction];
		const inside =
			row >= 0 && column >= 0 && row < this.fullArea.rowspan && column < this.fullArea.colspan;
		return inside ? { row, column } : undefined;
	}

	move(direction: Direction, extend = false) {
		const slot = this.#stepFrom(direction);
		if (slot) this.select(slot, extend);
		else if (!extend && this.#focus) this.select(this.#focus);
	}

	moveToEdge(edge: 'start' | 'end', axis: TableAxis | 'both', extend = false) {
		if (!this.#focus) return;
		const { rowspan, colspan } = this.fullArea;
		const target =
			edge === 'start' ? { row: 0, column: 0 } : { row: rowspan - 1, column: colspan - 1 };
		this.select(axis === 'both' ? target : { ...this.#focus, [axis]: target[axis] }, extend);
	}

	#findNeighbour(step: 1 | -1): PlacedCell<TableCell> | undefined {
		const cells = this.#listInReadingOrder();
		const current = cells.findIndex(({ cell }) => cell.id === this.focusCell?.cell.id);
		return current === -1 ? undefined : cells[current + step];
	}

	#listInReadingOrder(): readonly PlacedCell<TableCell>[] {
		return this.grid?.cells ?? [];
	}

	editNext(step: 1 | -1) {
		const next = this.#findNeighbour(step);
		if (next) {
			this.edit(next, 'all');
			return;
		}
		if (step === -1 || this.lineLimitReached('row')) return;
		this.#change(m.studio_table_history_insert_rows(), (node) =>
			insertLines(node, 'row', node.rows.length, 1, generateUuidV7)
		);
		const added = this.#findNeighbour(1);
		if (added) this.edit(added, 'all');
	}

	editBeside(direction: Direction, caret: TextCaret) {
		const slot = this.#stepFrom(direction);
		const cell = this.placedAt(slot);
		if (cell) this.edit(cell, caret);
		else if (this.focusCell) this.select(this.focusCell);
	}

	edit(target: PlacedCell<TableCell>, caret?: TextCaret, point?: Point) {
		this.select(target);
		this.text.start(target.cell.id, { caret, point });
	}

	hasNeighbour(direction: Direction): boolean {
		return this.#stepFrom(direction) !== undefined;
	}

	editFocused(caret: TextCaret) {
		if (this.focusCell) this.edit(this.focusCell, caret);
	}

	undo() {
		this.text.finish();
		this.#store.undo();
	}

	redo() {
		this.text.finish();
		this.#store.redo();
	}

	get #committedNode(): TableNode | undefined {
		const node = this.#store.committedDocument.nodes[this.id];
		return isTableNode(node) ? node : undefined;
	}

	#keepText(): (() => void) | undefined {
		const cellId = this.editingId;
		const selection = this.textEditor?.state.selection;
		if (cellId === undefined || !selection) return undefined;
		const caret = { anchor: selection.anchor, head: selection.head };
		return () => {
			const target = this.grid?.cells.find(({ cell }) => cell.id === cellId);
			if (target) this.edit(target, caret);
		};
	}

	#change(label: string, change: TableChange, coalesce?: string): boolean {
		const resumeText = this.#keepText();
		this.text.finish();
		this.#store.cancelPreview();
		const node = this.#committedNode;
		if (!node) return false;
		const anchorId = this.placedAt(this.#anchor)?.cell.id;
		const focusId = this.placedAt(this.#focus)?.cell.id;
		const next = change(node);
		const operations = next ? describeTableChange(this.id, node, next) : [];
		const coalesceKey = coalesce && `table-${coalesce}-${this.id}`;
		const accepted =
			next !== undefined && this.#store.commit({ label, operations }, { coalesceKey });
		if (accepted) this.#followCells(anchorId, focusId);
		resumeText?.();
		return accepted;
	}

	#followCells(anchorId: string | undefined, focusId: string | undefined) {
		const locate = (id: string | undefined) => {
			const placed = this.grid?.cells.find(({ cell }) => cell.id === id);
			return placed && { row: placed.row, column: placed.column };
		};
		const anchor = locate(anchorId);
		const focus = locate(focusId);
		if (anchor && focus) {
			this.#anchor = anchor;
			this.#focus = focus;
			return;
		}
		const slot = anchor ?? focus ?? this.placedAt(this.#anchor);
		if (slot) this.#anchor = this.#focus = { row: slot.row, column: slot.column };
	}

	#listCellIds(): readonly string[] {
		return this.cells.map(({ cell }) => cell.id);
	}

	lineLimitReached(axis: TableAxis, count = 1): boolean {
		return this.countLines(axis) + count > LINE_LIMITS[axis];
	}

	insert(axis: TableAxis, side: 'before' | 'after') {
		const { start, count } = this.linesOf(axis);
		this.insertAt(
			axis,
			side === 'before' ? start : start + count,
			this.cells.length > 1 && this.range ? count : 1
		);
	}

	insertAt(axis: TableAxis, index: number, count = 1) {
		const label =
			axis === 'row'
				? m.studio_table_history_insert_rows()
				: m.studio_table_history_insert_columns();
		this.#change(label, (node) => insertLines(node, axis, index, count, generateUuidV7));
	}

	canRemove(axis: TableAxis): boolean {
		return this.linesOf(axis).count < this.countLines(axis);
	}

	remove(axis: TableAxis) {
		const { start, count } = this.linesOf(axis);
		const label =
			axis === 'row'
				? m.studio_table_history_delete_rows()
				: m.studio_table_history_delete_columns();
		this.#change(label, (node) => deleteLines(node, axis, start, count, generateUuidV7));
	}

	moveSelected(axis: TableAxis, target: number) {
		const { start, count } = this.linesOf(axis);
		if (target < 0 || target > this.countLines(axis)) return;
		const label =
			axis === 'row' ? m.studio_table_history_move_rows() : m.studio_table_history_move_columns();
		const moved = this.#change(label, (node) =>
			moveLines(node, axis, start, count, target, generateUuidV7)
		);
		if (!moved) this.notice = m.studio_table_move_blocked();
	}

	get mergeBlocker(): string | undefined {
		const blocker = this.node && this.range && findMergeBlocker(this.node, this.range);
		if (blocker === 'redaction') return m.studio_table_merge_redaction_reason();
		return blocker === 'single' || !this.range ? m.studio_table_merge_single_reason() : undefined;
	}

	merge() {
		const { range } = this;
		if (!range) return;
		this.#change(m.studio_table_merge(), (node) => mergeCells(node, range, generateUuidV7));
	}

	get canSplit(): boolean {
		return this.node !== undefined && hasMergedCells(this.node, this.area);
	}

	split() {
		const { area } = this;
		this.#change(m.studio_table_split(), (node) => splitCells(node, area, generateUuidV7));
	}

	clear() {
		const ids = this.#listCellIds();
		this.#change(m.studio_table_clear(), (node) => clearCells(node, ids));
	}

	format(format: { [Field in keyof CellFormat]: CellFormat[Field] | undefined }) {
		const ids = this.#listCellIds();
		this.#change(m.studio_table_history_format(), (node) => formatCells(node, ids, format));
	}

	setFills(fills: ReadonlyMap<string, string | undefined>) {
		this.#change(m.studio_table_history_fill(), (node) => setCellFills(node, fills), 'fill');
	}

	previewFills(fills: ReadonlyMap<string, string>) {
		this.#preview(m.studio_table_history_fill(), (node) => setCellFills(node, fills));
	}

	#preview(label: string, change: (node: TableNode) => TableNode) {
		const node = this.#committedNode;
		if (!node) return;
		this.#store.preview({ label, operations: describeTableChange(this.id, node, change(node)) });
	}

	toggleMark(mark: SimpleMarkName) {
		const ids = this.#listCellIds();
		this.#change(m.studio_table_history_format(), (node) => toggleCellMark(node, ids, mark));
	}

	setHeader(axis: TableAxis, count: number) {
		const label =
			axis === 'row'
				? m.studio_table_history_header_rows()
				: m.studio_table_history_header_columns();
		this.#change(label, (node) => setHeaderLines(node, axis, count));
	}

	resize(axis: TableAxis, size: number) {
		const label =
			axis === 'row' ? m.studio_table_history_row_count() : m.studio_table_history_column_count();
		const change: TableChange = (node) => resizeTable(node, axis, size, generateUuidV7);
		this.#change(label, change, `size-${axis}`);
	}

	countUsedLines(axis: TableAxis): number {
		const used = (this.grid?.cells ?? [])
			.filter(({ cell }) => cell.content.length > 0)
			.map((cell) => (axis === 'row' ? cell.row + cell.rowspan : cell.column + cell.colspan));
		return Math.max(1, ...used);
	}

	setLines(lines: TableLines | undefined) {
		this.#change(m.studio_table_history_lines(), (node) => ({ ...node, lines }), 'lines');
	}

	previewLines(lines: TableLines) {
		this.#preview(m.studio_table_history_lines(), (node) => ({ ...node, lines }));
	}

	previewBorder(border: number, change: number) {
		this.#preview(m.studio_table_history_column_width(), (node) =>
			moveColumnBorder(node, border, change)
		);
	}

	cancelPreview() {
		this.#store.cancelPreview();
	}

	moveBorder(border: number, change: number) {
		this.#change(m.studio_table_history_column_width(), (node) =>
			moveColumnBorder(node, border, change)
		);
	}

	setShare(column: number, share: number) {
		this.#change(
			m.studio_table_history_column_width(),
			(node) => setColumnShare(node, column, share),
			`share-${column}`
		);
	}

	distribute() {
		const { start, count } = this.linesOf('column');
		this.#change(m.studio_table_history_column_width(), (node) =>
			distributeColumns(node, start, count)
		);
	}

	paste(pasted: PastedTable) {
		this.text.finish();
		const { range } = this;
		if (!range) return;
		const accepted = this.#change(m.studio_table_history_paste(), (node) =>
			pasteCells(node, range, pasted, generateUuidV7)
		);
		if (!accepted) {
			this.notice = m.studio_table_paste_too_large({
				rows: LINE_LIMITS.row,
				columns: LINE_LIMITS.column
			});
			return;
		}
		const area = measurePasteArea(range, pasted);
		this.#anchor = { row: area.row, column: area.column };
		this.#focus = { row: area.row + area.rowspan - 1, column: area.column + area.colspan - 1 };
	}

	describePosition(): string {
		const { range, focusCell } = this;
		if (!range || !focusCell) return '';
		if (this.cells.length > 1) {
			return m.studio_table_range_selected({ rows: range.rowspan, columns: range.colspan });
		}
		const text = toPlainText(focusCell.cell.content).trim() || m.studio_table_empty_cell();
		return m.studio_table_position({ row: range.row + 1, column: range.column + 1, text });
	}
}
