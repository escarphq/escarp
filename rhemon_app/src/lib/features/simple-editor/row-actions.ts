// SPDX-License-Identifier: AGPL-3.0-only

import ArrowDown from '@lucide/svelte/icons/arrow-down';
import ArrowUp from '@lucide/svelte/icons/arrow-up';
import Trash2 from '@lucide/svelte/icons/trash-2';
import { m } from '#lib/paraglide/messages.js';
import type { ActionMenuEntry } from './action-menu.ts';
import type { BlockRow } from './outline.ts';
import { isRowLocked } from './structure.ts';
import type { SimpleEditor } from './simple-editor.svelte.ts';

export function listBlockActions(simple: SimpleEditor, row: BlockRow): ActionMenuEntry[] {
	const { id } = row;
	const reason = isRowLocked(simple.outline, row) ? m.simple_locked_canvas() : undefined;
	return [
		{
			id: 'up',
			label: m.simple_row_up(),
			icon: ArrowUp,
			disabled: !simple.isBlockMoveAvailable(id, 'up'),
			reason,
			run: () => simple.moveBlock(id, 'up')
		},
		{
			id: 'down',
			label: m.simple_row_down(),
			icon: ArrowDown,
			disabled: !simple.isBlockMoveAvailable(id, 'down'),
			reason,
			run: () => simple.moveBlock(id, 'down')
		},
		{
			id: 'delete',
			label: m.simple_row_delete(),
			icon: Trash2,
			destructive: true,
			disabled: !simple.isBlockDeletable(id),
			reason,
			run: () => simple.deleteBlock(id)
		}
	];
}
