// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import ArrowDown from '@lucide/svelte/icons/arrow-down';
import ArrowLeft from '@lucide/svelte/icons/arrow-left';
import ArrowRight from '@lucide/svelte/icons/arrow-right';
import ArrowUp from '@lucide/svelte/icons/arrow-up';
import Eraser from '@lucide/svelte/icons/eraser';
import TableCellsMerge from '@lucide/svelte/icons/table-cells-merge';
import TableCellsSplit from '@lucide/svelte/icons/table-cells-split';
import Trash2 from '@lucide/svelte/icons/trash-2';
import { separator, type MenuAction, type MenuEntry } from '../ui/menu.ts';
import type { TableEditor } from './table-editor.svelte.ts';
import { LINE_LIMITS, type TableAxis } from './table-model.ts';

function insertEntries(table: TableEditor, axis: TableAxis): MenuAction[] {
	const full = table.lineLimitReached(axis);
	const reason =
		axis === 'row'
			? m.studio_table_row_limit({ limit: LINE_LIMITS.row })
			: m.studio_table_column_limit({ limit: LINE_LIMITS.column });
	const [before, after] =
		axis === 'row'
			? [m.studio_table_insert_above(), m.studio_table_insert_below()]
			: [m.studio_table_insert_left(), m.studio_table_insert_right()];
	const [beforeIcon, afterIcon] = axis === 'row' ? [ArrowUp, ArrowDown] : [ArrowLeft, ArrowRight];
	return [
		{
			kind: 'action',
			id: `${axis}-before`,
			label: before,
			icon: beforeIcon,
			disabled: full,
			reason,
			run: () => table.insert(axis, 'before')
		},
		{
			kind: 'action',
			id: `${axis}-after`,
			label: after,
			icon: afterIcon,
			disabled: full,
			reason,
			run: () => table.insert(axis, 'after')
		}
	];
}

function moveEntries(table: TableEditor, axis: TableAxis): MenuAction[] {
	const { start, count } = table.linesOf(axis);
	const reason = m.studio_table_move_edge();
	const [before, after] =
		axis === 'row'
			? [m.studio_table_move_up(), m.studio_table_move_down()]
			: [m.studio_table_move_left(), m.studio_table_move_right()];
	return [
		{
			kind: 'action',
			id: `${axis}-move-before`,
			label: before,
			disabled: start === 0,
			reason,
			run: () => table.moveSelected(axis, start - 1)
		},
		{
			kind: 'action',
			id: `${axis}-move-after`,
			label: after,
			disabled: start + count === table.countLines(axis),
			reason,
			run: () => table.moveSelected(axis, start + count + 1)
		}
	];
}

function removeEntry(table: TableEditor, axis: TableAxis): MenuAction {
	const { count } = table.linesOf(axis);
	return {
		kind: 'action',
		id: `${axis}-remove`,
		label:
			axis === 'row'
				? m.studio_table_delete_rows({ count })
				: m.studio_table_delete_columns({ count }),
		icon: Trash2,
		disabled: !table.canRemove(axis),
		reason: m.studio_table_delete_last(),
		run: () => table.remove(axis)
	};
}

export function listLineEntries(table: TableEditor, axis: TableAxis): MenuEntry[] {
	const distribute: MenuAction = {
		kind: 'action',
		id: 'distribute',
		label: m.studio_table_distribute(),
		run: () => table.distribute()
	};
	return [
		...insertEntries(table, axis),
		separator(`${axis}-1`),
		...moveEntries(table, axis),
		...(axis === 'column' ? [distribute] : []),
		separator(`${axis}-2`),
		removeEntry(table, axis)
	];
}

export function listTableEntries(table: TableEditor): MenuEntry[] {
	return [
		...insertEntries(table, 'row'),
		...insertEntries(table, 'column'),
		separator('table-1'),
		{
			kind: 'action',
			id: 'merge',
			label: m.studio_table_merge(),
			icon: TableCellsMerge,
			disabled: table.mergeBlocker !== undefined,
			reason: table.mergeBlocker,
			run: () => table.merge()
		},
		{
			kind: 'action',
			id: 'split',
			label: m.studio_table_split(),
			icon: TableCellsSplit,
			disabled: !table.canSplit,
			reason: m.studio_table_split_reason(),
			run: () => table.split()
		},
		{
			kind: 'action',
			id: 'clear',
			label: m.studio_table_clear(),
			icon: Eraser,
			run: () => table.clear()
		},
		separator('table-2'),
		removeEntry(table, 'row'),
		removeEntry(table, 'column')
	];
}
