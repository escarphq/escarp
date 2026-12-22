// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import { generateUuidV7 } from '#lib/features/documents/ids.ts';
import { MAX_STYLE_PRESETS } from '#lib/features/documents/limits.ts';
import type { NodeId } from '#lib/features/documents/types.ts';
import type { CanvasEditor } from '../canvas/canvas-editor.svelte.ts';
import {
	acceptsStylePreset,
	applyStylePreset,
	canCreateStylePreset,
	createStylePreset,
	detachStylePresets,
	findStylePreset,
	readStyleLink,
	resetToStylePresets,
	suggestStylePresetName,
	updateStylePreset
} from './style-presets.ts';

export interface PresetHost {
	readonly editor: CanvasEditor;
	lastStylePresetId: string | undefined;
}

export function listPresetTargets(editor: CanvasEditor): NodeId[] {
	const { nodes } = editor.store.committedDocument;
	return editor.selectedIds.filter((id) => acceptsStylePreset(nodes[id]));
}

export function findPresetSource(editor: CanvasEditor): NodeId | undefined {
	const targets = listPresetTargets(editor);
	return editor.selectedIds.length === 1 && targets.length === 1 ? targets[0] : undefined;
}

function listLinked(editor: CanvasEditor, modifiedOnly: boolean): NodeId[] {
	const document = editor.store.committedDocument;
	return listPresetTargets(editor).filter((id) => {
		const link = readStyleLink(document, document.nodes[id]);
		return link !== undefined && (!modifiedOnly || link.modified);
	});
}

export function describeCreatePresetBlocker(editor: CanvasEditor): string | undefined {
	if (findPresetSource(editor) === undefined) return m.studio_command_create_style_preset_reason();
	return canCreateStylePreset(editor.store.committedDocument)
		? undefined
		: m.studio_style_presets_full({ count: MAX_STYLE_PRESETS });
}

export function createPresetFromSelection(host: PresetHost) {
	const { store } = host.editor;
	const source = findPresetSource(host.editor);
	if (source === undefined) return;
	const document = store.committedDocument;
	const id = generateUuidV7();
	const transaction = createStylePreset(
		document,
		source,
		suggestStylePresetName(document),
		() => id
	);
	if (transaction.operations.length > 0 && store.commit(transaction)) host.lastStylePresetId = id;
}

export function applyPresetToSelection(host: PresetHost, presetId: string) {
	const { store } = host.editor;
	const targets = listPresetTargets(host.editor);
	if (store.commit(applyStylePreset(store.committedDocument, targets, presetId))) {
		host.lastStylePresetId = presetId;
	}
}

export function describeApplyLastPresetBlocker(host: PresetHost): string | undefined {
	const document = host.editor.store.committedDocument;
	if (!findStylePreset(document, host.lastStylePresetId)) {
		return m.studio_command_apply_last_style_preset_reason();
	}
	return listPresetTargets(host.editor).length === 0
		? m.studio_command_create_style_preset_reason()
		: undefined;
}

export function applyLastPreset(host: PresetHost) {
	if (host.lastStylePresetId !== undefined) applyPresetToSelection(host, host.lastStylePresetId);
}

export function describeResetPresetBlocker(editor: CanvasEditor): string | undefined {
	return listLinked(editor, true).length === 0
		? m.studio_command_reset_style_preset_reason()
		: undefined;
}

export function resetSelectionToPresets(editor: CanvasEditor) {
	const { store } = editor;
	store.commit(resetToStylePresets(store.committedDocument, listLinked(editor, true)));
}

export function describeDetachPresetBlocker(editor: CanvasEditor): string | undefined {
	return listLinked(editor, false).length === 0
		? m.studio_command_detach_style_preset_reason()
		: undefined;
}

export function detachSelectionFromPresets(editor: CanvasEditor) {
	const { store } = editor;
	store.commit(detachStylePresets(store.committedDocument, listLinked(editor, false)));
}

export function canUpdatePresetFromSelection(editor: CanvasEditor): boolean {
	const source = findPresetSource(editor);
	return source !== undefined && listLinked(editor, true).includes(source);
}

export function updatePresetFromSelection(editor: CanvasEditor) {
	const source = findPresetSource(editor);
	const { store } = editor;
	if (source !== undefined) store.commit(updateStylePreset(store.committedDocument, source));
}
