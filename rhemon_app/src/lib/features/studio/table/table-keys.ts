// SPDX-License-Identifier: AGPL-3.0-only

import { redoDepth, undoDepth } from 'prosemirror-history';
import type { Command } from 'prosemirror-state';
import { flushSync } from 'svelte';
import type { TextCaret } from '../canvas/canvas-editor.svelte.ts';
import type { SimpleMarkName } from '../text/schema.ts';
import type { Direction, TableEditor } from './table-editor.svelte.ts';

const ARROWS: Readonly<Record<string, Direction>> = {
	ArrowUp: 'up',
	ArrowDown: 'down',
	ArrowLeft: 'left',
	ArrowRight: 'right'
};

const ARROW_CARETS: Readonly<Record<Direction, TextCaret>> = {
	up: 'end',
	down: 'end',
	left: 'end',
	right: { anchor: 0, head: 0 }
};

const MARK_KEYS: Readonly<Record<string, SimpleMarkName>> = { b: 'strong', i: 'emphasis' };

const COMPOSITION_KEYS: ReadonlySet<string> = new Set(['Process', 'Dead']);

function startsTyping({ key, ctrlKey, metaKey, altKey }: KeyboardEvent): boolean {
	if (ctrlKey || metaKey || altKey) return false;
	return (key.length === 1 && key !== ' ') || COMPOSITION_KEYS.has(key);
}

function handleModifiedKey(table: TableEditor, key: string): boolean {
	if (key === 'a') {
		table.selectAll();
		return true;
	}
	const mark = MARK_KEYS[key];
	if (mark) table.toggleMark(mark);
	return mark !== undefined;
}

function handleArrow(table: TableEditor, direction: Direction, event: KeyboardEvent) {
	if (!event.ctrlKey && !event.metaKey) {
		table.move(direction, event.shiftKey);
		return;
	}
	const edge = direction === 'up' || direction === 'left' ? 'start' : 'end';
	const axis = direction === 'up' || direction === 'down' ? 'row' : 'column';
	table.moveToEdge(edge, axis, event.shiftKey);
}

export function handleRangeKey(
	table: TableEditor,
	event: KeyboardEvent,
	leave: () => void
): boolean {
	const modified = event.ctrlKey || event.metaKey;
	const direction = ARROWS[event.key];
	if (direction) {
		handleArrow(table, direction, event);
		return true;
	}
	switch (event.key) {
		case 'Tab':
			table.editNext(event.shiftKey ? -1 : 1);
			return true;
		case 'Enter':
		case 'F2':
			table.editFocused('end');
			return true;
		case 'Delete':
		case 'Backspace':
			table.clear();
			return true;
		case 'Home':
		case 'End':
			table.moveToEdge(
				event.key === 'Home' ? 'start' : 'end',
				modified ? 'both' : 'column',
				event.shiftKey
			);
			return true;
		case 'Escape':
			leave();
			return true;
		default:
			return modified && !event.shiftKey && !event.altKey
				? handleModifiedKey(table, event.key.toLowerCase())
				: false;
	}
}

export function startTyping(table: TableEditor, event: KeyboardEvent): boolean {
	if (!startsTyping(event)) return false;
	flushSync(() => table.editFocused('all'));
	return true;
}

function run(action: () => void): Command {
	return () => {
		action();
		return true;
	};
}

function crossCellEdge(table: TableEditor, direction: Direction): Command {
	return (state, _dispatch, view) => {
		if (!state.selection.empty || !view?.endOfTextblock(direction)) return false;
		if (!table.hasNeighbour(direction)) return false;
		table.editBeside(direction, ARROW_CARETS[direction]);
		return true;
	};
}

function extendAcrossCells(table: TableEditor, direction: Direction): Command {
	return (_state, _dispatch, view) => {
		if (!view?.endOfTextblock(direction) || !table.hasNeighbour(direction)) return false;
		table.move(direction, true);
		return true;
	};
}

export function createCellKeys(table: TableEditor): Record<string, Command> {
	const redo: Command = (state) => {
		if (redoDepth(state) > 0) return false;
		table.redo();
		return true;
	};
	return {
		Tab: run(() => table.editNext(1)),
		'Shift-Tab': run(() => table.editNext(-1)),
		Enter: run(() => table.editBeside('down', 'all')),
		'Shift-Enter': run(() => table.editBeside('up', 'all')),
		Escape: run(() => table.text.finish()),
		'Mod-a': (state) => {
			const { from, to } = state.selection;
			if (from > 0 || to < state.doc.content.size) return false;
			table.selectAll();
			return true;
		},
		'Mod-z': (state) => {
			if (undoDepth(state) > 0) return false;
			table.undo();
			return true;
		},
		'Mod-Shift-z': redo,
		'Mod-y': redo,
		...Object.fromEntries(
			Object.entries(ARROWS).flatMap(([key, direction]) => [
				[key, crossCellEdge(table, direction)],
				[`Shift-${key}`, extendAcrossCells(table, direction)]
			])
		)
	};
}
