// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import {
	describeLockToggleBlocker,
	listLayerTargets,
	toggleLayerLocks
} from '../../canvas/layer-edits.ts';
import type { Command, Shortcut } from '../../core/commands.ts';
import type { StudioSession } from '../../session/studio-session.svelte.ts';
import { shiftLayersByKey, type LayerShiftKey } from './layer-actions.ts';
import { getLayerTreeState } from './layer-tree-state.svelte.ts';

const SHIFT_COMMANDS: readonly {
	key: LayerShiftKey;
	id: string;
	label: () => string;
	shortcut: Shortcut;
	readingOnly: boolean;
}[] = [
	{
		key: 'up',
		id: 'move-layer-up',
		label: m.studio_command_move_layer_up,
		shortcut: { key: 'arrowup', alt: true, shift: true },
		readingOnly: false
	},
	{
		key: 'down',
		id: 'move-layer-down',
		label: m.studio_command_move_layer_down,
		shortcut: { key: 'arrowdown', alt: true, shift: true },
		readingOnly: false
	},
	{
		key: 'outdent',
		id: 'outdent-layer',
		label: m.studio_command_outdent_layer,
		shortcut: { key: 'arrowleft', alt: true, shift: true },
		readingOnly: true
	},
	{
		key: 'indent',
		id: 'indent-layer',
		label: m.studio_command_indent_layer,
		shortcut: { key: 'arrowright', alt: true, shift: true },
		readingOnly: true
	}
];

function findRenamable(session: StudioSession) {
	const { selection } = session.editor;
	if (selection.ids.length !== 1) return undefined;
	return listLayerTargets(session.editor, selection.ids)[0];
}

export function createLayerCommands(session: StudioSession): Command[] {
	const { editor } = session;
	const layerTree = getLayerTreeState(session);
	return [
		{
			id: 'toggle-lock',
			changesDocument: true,
			label: m.studio_command_toggle_lock(),
			shortcuts: [{ key: 'l', code: 'KeyL', mod: true, shift: true }],
			isAvailable: () => describeLockToggleBlocker(editor, editor.selection.ids) === undefined,
			unavailableReason: () => describeLockToggleBlocker(editor, editor.selection.ids),
			run: () => toggleLayerLocks(editor, editor.selection.ids)
		},
		{
			id: 'rename-layer',
			label: m.studio_command_rename_layer(),
			shortcuts: [{ key: 'f2' }],
			isAvailable: () => findRenamable(session) !== undefined,
			unavailableReason: () => m.studio_command_rename_layer_reason(),
			run: () => {
				const id = findRenamable(session);
				if (id === undefined) return;
				session.panels.leftOpen = true;
				session.panels.leftTab = 'layers';
				layerTree.renamingId = id;
			}
		},
		...SHIFT_COMMANDS.map(({ key, id, label, shortcut, readingOnly }) => ({
			id,
			changesDocument: true,
			label: label(),
			shortcuts: [shortcut],
			isAvailable: () =>
				editor.selection.ids.length > 0 && !(readingOnly && layerTree.view === 'stacking'),
			unavailableReason: () =>
				editor.selection.ids.length === 0
					? m.studio_layers_move_nothing()
					: m.studio_command_indent_layer_reason(),
			run: () => void shiftLayersByKey(session, editor.selection.ids, key)
		}))
	];
}
