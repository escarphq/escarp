// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import type { Command, Shortcut } from '../core/commands.ts';
import {
	canShiftLayers,
	collectMovableFrames,
	deleteSelection,
	addAutoLayoutToSelection,
	describeDeleteBlocker,
	describeShiftLayersBlocker,
	describeDuplicateSelectionBlocker,
	describeSectionDuplicateSelectionBlocker,
	describeGroupSelectionBlocker,
	duplicateSelectedSection,
	duplicateSelection,
	describeUngroupSelectionBlocker,
	groupSelection,
	insertShape,
	LAYER_SHIFT_LABELS,
	listDeletableIds,
	nudgeSelection,
	selectAll,
	shiftSelectedLayers,
	ungroupSelection
} from './actions.ts';
import { connectSelection, describeConnectBlocker } from '../connectors/connector-actions.ts';
import type { CanvasEditor } from './canvas-editor.svelte.ts';
import type { LayerShift } from './layers.ts';

const NUDGE_STEP = 1;
const NUDGE_LARGE_STEP = 10;
const ZOOM_STEP = 1.25;

const NUDGE_DIRECTIONS = [
	{ key: 'arrowleft', name: 'left', label: m.studio_command_nudge_left, dx: -1, dy: 0 },
	{ key: 'arrowright', name: 'right', label: m.studio_command_nudge_right, dx: 1, dy: 0 },
	{ key: 'arrowup', name: 'up', label: m.studio_command_nudge_up, dx: 0, dy: -1 },
	{ key: 'arrowdown', name: 'down', label: m.studio_command_nudge_down, dx: 0, dy: 1 }
] as const;

const LAYER_SHORTCUTS: Readonly<Record<LayerShift, Shortcut>> = {
	forward: { key: ']', code: 'BracketRight', mod: true },
	backward: { key: '[', code: 'BracketLeft', mod: true },
	front: { key: ']', code: 'BracketRight', mod: true, shift: true },
	back: { key: '[', code: 'BracketLeft', mod: true, shift: true }
};

function createNudgeCommands(editor: CanvasEditor): Command[] {
	return NUDGE_DIRECTIONS.flatMap(({ key, name, label, dx, dy }) =>
		[
			{ step: NUDGE_STEP, shift: false, suffix: '' },
			{ step: NUDGE_LARGE_STEP, shift: true, suffix: '-large' }
		].map(({ step, shift, suffix }) => ({
			id: `nudge-${name}${suffix}`,
			changesDocument: true,
			label: label(),
			shortcuts: [{ key, shift }],
			isAvailable: () => editor.editable && collectMovableFrames(editor).size > 0,
			unavailableReason: () => editor.describeSelectionLock(),
			run: () => nudgeSelection(editor, dx * step, dy * step)
		}))
	);
}

function createLayerCommands(editor: CanvasEditor): Command[] {
	return (Object.keys(LAYER_SHIFT_LABELS) as LayerShift[]).map((shift) => ({
		id: `layer-${shift}`,
		changesDocument: true,
		label: LAYER_SHIFT_LABELS[shift],
		shortcuts: [LAYER_SHORTCUTS[shift]],
		isAvailable: () => canShiftLayers(editor),
		unavailableReason: () => describeShiftLayersBlocker(editor),
		run: () => shiftSelectedLayers(editor, shift)
	}));
}

export function createCanvasCommands(editor: CanvasEditor): Command[] {
	const { store, selection, viewport } = editor;
	const stageSize = () => ({ width: editor.measurement.width, height: editor.measurement.height });
	return [
		{
			id: 'undo',
			changesDocument: true,
			label: m.studio_command_undo(),
			shortcuts: [{ key: 'z', mod: true }],
			isAvailable: () => store.undoLabel !== undefined,
			run: () => store.undo()
		},
		{
			id: 'redo',
			changesDocument: true,
			label: m.studio_command_redo(),
			shortcuts: [
				{ key: 'z', mod: true, shift: true },
				{ key: 'y', mod: true }
			],
			isAvailable: () => store.redoLabel !== undefined,
			run: () => store.redo()
		},
		{
			id: 'delete',
			changesDocument: true,
			restoresFocus: true,
			label: m.studio_command_delete(),
			shortcuts: [{ key: 'delete' }, { key: 'backspace' }],
			isAvailable: () =>
				editor.editable && !editor.selectionLocked && listDeletableIds(editor).length > 0,
			unavailableReason: () => describeDeleteBlocker(editor),
			run: () => deleteSelection(editor)
		},
		{
			id: 'duplicate',
			changesDocument: true,
			label: m.studio_command_duplicate(),
			shortcuts: [{ key: 'd', mod: true }],
			isAvailable: () => describeDuplicateSelectionBlocker(editor) === undefined,
			unavailableReason: () => describeDuplicateSelectionBlocker(editor),
			run: () => duplicateSelection(editor)
		},
		{
			id: 'duplicate-section',
			changesDocument: true,
			label: m.studio_command_duplicate_section(),
			isAvailable: () => describeSectionDuplicateSelectionBlocker(editor) === undefined,
			unavailableReason: () => describeSectionDuplicateSelectionBlocker(editor),
			run: () => duplicateSelectedSection(editor)
		},
		{
			id: 'select-all',
			label: m.studio_command_select_all(),
			shortcuts: [{ key: 'a', mod: true }],
			isAvailable: () => editor.hitOrder.length > 0,
			run: () => selectAll(editor)
		},
		{
			id: 'clear-selection',
			label: m.studio_command_clear_selection(),
			shortcuts: [{ key: 'escape' }],
			isAvailable: () => selection.ids.length > 0 || editor.scoped,
			run: () => (editor.scoped ? editor.selectScope() : selection.clear())
		},
		{
			id: 'group',
			changesDocument: true,
			label: m.studio_command_group_selection(),
			shortcuts: [{ key: 'g', mod: true }],
			isAvailable: () => describeGroupSelectionBlocker(editor) === undefined,
			unavailableReason: () => describeGroupSelectionBlocker(editor),
			run: () => groupSelection(editor)
		},
		{
			id: 'add-auto-layout',
			changesDocument: true,
			label: m.studio_command_add_auto_layout(),
			shortcuts: [{ key: 'a', shift: true }],
			isAvailable: () => describeGroupSelectionBlocker(editor) === undefined,
			unavailableReason: () => describeGroupSelectionBlocker(editor),
			run: () => addAutoLayoutToSelection(editor)
		},
		{
			id: 'ungroup',
			changesDocument: true,
			label: m.studio_command_ungroup(),
			shortcuts: [{ key: 'g', mod: true, shift: true }],
			isAvailable: () => describeUngroupSelectionBlocker(editor) === undefined,
			unavailableReason: () => describeUngroupSelectionBlocker(editor),
			run: () => ungroupSelection(editor)
		},
		{
			id: 'connect',
			changesDocument: true,
			label: m.studio_command_connect(),
			shortcuts: [{ key: 'l', shift: true }],
			isAvailable: () => describeConnectBlocker(editor) === undefined,
			unavailableReason: () => describeConnectBlocker(editor),
			run: () => connectSelection(editor)
		},
		...createNudgeCommands(editor),
		...createLayerCommands(editor),
		{
			id: 'insert-rectangle',
			changesDocument: true,
			label: m.studio_command_insert_rectangle(),
			isAvailable: () => editor.editable,
			run: () => insertShape(editor, 'rectangle')
		},
		{
			id: 'insert-ellipse',
			changesDocument: true,
			label: m.studio_command_insert_ellipse(),
			isAvailable: () => editor.editable,
			run: () => insertShape(editor, 'ellipse')
		},
		{
			id: 'zoom-in',
			label: m.studio_command_zoom_in(),
			shortcuts: [{ key: '+' }, { key: '+', shift: true }, { key: '=' }],
			isAvailable: () => true,
			run: () => viewport.zoomBy(ZOOM_STEP)
		},
		{
			id: 'zoom-out',
			label: m.studio_command_zoom_out(),
			shortcuts: [{ key: '-' }],
			isAvailable: () => true,
			run: () => viewport.zoomBy(1 / ZOOM_STEP)
		},
		{
			id: 'zoom-to-fit',
			label: m.studio_command_zoom_to_fit(),
			shortcuts: [{ key: '1', code: 'Digit1', shift: true }],
			isAvailable: () => editor.measurement.height > 0,
			run: () => viewport.fit(stageSize())
		},
		{
			id: 'toggle-grid',
			label: m.studio_command_snap_to_grid(),
			isAvailable: () => true,
			run: () => (editor.gridSnapping = !editor.gridSnapping)
		},
		{
			id: 'toggle-column-grid',
			label: m.studio_command_column_grid(),
			isAvailable: () => editor.columnGrid !== undefined,
			run: () => (editor.columnGridVisible = !editor.columnGridVisible)
		},
		{
			id: 'toggle-reader-preview',
			label: m.studio_command_reader_preview(),
			isAvailable: () => true,
			run: () => (editor.readerPreview = !editor.readerPreview)
		}
	];
}
