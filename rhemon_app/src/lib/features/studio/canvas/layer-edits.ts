// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import { MAX_NODE_NAME_LENGTH } from '#lib/features/documents/limits.ts';
import { setNodeField } from '#lib/features/documents/operations.ts';
import { cleanName } from '#lib/features/documents/plain-text.ts';
import type { NodeId } from '#lib/features/documents/types.ts';
import type { CanvasEditor } from './canvas-editor.svelte.ts';
import { carriesLayerFields, isOwnLocked } from './locks.ts';

export function listLayerTargets(editor: CanvasEditor, ids: readonly NodeId[]): NodeId[] {
	return ids.filter((id) => carriesLayerFields(editor.document.nodes[id]));
}

export function describeLockToggleBlocker(
	editor: CanvasEditor,
	ids: readonly NodeId[]
): string | undefined {
	return listLayerTargets(editor, ids).length === 0 ? m.studio_blocker_lock_nothing() : undefined;
}

export function isLockToggleUnlocking(editor: CanvasEditor, ids: readonly NodeId[]): boolean {
	const targets = listLayerTargets(editor, ids);
	return targets.length > 0 && targets.every((id) => isOwnLocked(editor.document.nodes[id]));
}

export function toggleLayerLocks(editor: CanvasEditor, ids: readonly NodeId[]): boolean {
	const targets = listLayerTargets(editor, ids);
	if (targets.length === 0) return false;
	const unlocking = isLockToggleUnlocking(editor, targets);
	return editor.store.commit({
		label: unlocking ? m.studio_history_unlock() : m.studio_history_lock(),
		operations: targets.map((id) => setNodeField(id, 'locked', unlocking ? undefined : true))
	});
}

export function renameLayer(editor: CanvasEditor, id: NodeId, input: string): boolean {
	const node = editor.document.nodes[id];
	if (!carriesLayerFields(node)) return false;
	const name = cleanName(input, MAX_NODE_NAME_LENGTH);
	if (node.name === name) return false;
	return editor.store.commit({
		label: m.studio_history_rename_layer(),
		operations: [setNodeField(id, 'name', name)]
	});
}
