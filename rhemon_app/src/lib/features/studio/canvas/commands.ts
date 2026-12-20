// SPDX-License-Identifier: AGPL-3.0-only

import type { Command, Shortcut } from '../core/commands.ts';
import {
	canShiftLayers,
	collectMovableFrames,
	deleteSelection,
	addAutoLayoutToSelection,
	describeDuplicateSelectionBlocker,
	describeGroupSelectionBlocker,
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
import type { CanvasEditor } from './canvas-editor.svelte.ts';
import type { LayerShift } from './layers.ts';

const NUDGE_STEP = 1;
const NUDGE_LARGE_STEP = 10;
const ZOOM_STEP = 1.25;

const NUDGE_DIRECTIONS = [
	{ key: 'arrowleft', name: 'left', dx: -1, dy: 0 },
	{ key: 'arrowright', name: 'right', dx: 1, dy: 0 },
	{ key: 'arrowup', name: 'up', dx: 0, dy: -1 },
	{ key: 'arrowdown', name: 'down', dx: 0, dy: 1 }
] as const;

const LAYER_SHORTCUTS: Readonly<Record<LayerShift, Shortcut>> = {
	forward: { key: ']', code: 'BracketRight', mod: true },
	backward: { key: '[', code: 'BracketLeft', mod: true },
	front: { key: ']', code: 'BracketRight', mod: true, shift: true },
	back: { key: '[', code: 'BracketLeft', mod: true, shift: true }
};

function createNudgeCommands(editor: CanvasEditor): Command[] {
	return NUDGE_DIRECTIONS.flatMap(({ key, name, dx, dy }) =>
		[
			{ step: NUDGE_STEP, shift: false, suffix: '' },
			{ step: NUDGE_LARGE_STEP, shift: true, suffix: '-large' }
		].map(({ step, shift, suffix }) => ({
			id: `nudge-${name}${suffix}`,
			changesDocument: true,
			label: `Nudge ${name}`,
			shortcuts: [{ key, shift }],
			isAvailable: () => editor.editable && collectMovableFrames(editor).size > 0,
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
			label: 'Undo',
			shortcuts: [{ key: 'z', mod: true }],
			isAvailable: () => store.undoLabel !== undefined,
			run: () => store.undo()
		},
		{
			id: 'redo',
			changesDocument: true,
			label: 'Redo',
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
			label: 'Delete',
			shortcuts: [{ key: 'delete' }, { key: 'backspace' }],
			isAvailable: () => editor.editable && listDeletableIds(editor).length > 0,
			run: () => deleteSelection(editor)
		},
		{
			id: 'duplicate',
			changesDocument: true,
			label: 'Duplicate',
			shortcuts: [{ key: 'd', mod: true }],
			isAvailable: () => describeDuplicateSelectionBlocker(editor) === undefined,
			unavailableReason: () => describeDuplicateSelectionBlocker(editor),
			run: () => duplicateSelection(editor)
		},
		{
			id: 'select-all',
			label: 'Select all',
			shortcuts: [{ key: 'a', mod: true }],
			isAvailable: () => editor.hitOrder.length > 0,
			run: () => selectAll(editor)
		},
		{
			id: 'clear-selection',
			label: 'Clear selection',
			shortcuts: [{ key: 'escape' }],
			isAvailable: () => selection.ids.length > 0 || editor.scoped,
			run: () => (editor.scoped ? editor.selectScope() : selection.clear())
		},
		{
			id: 'group',
			changesDocument: true,
			label: 'Group selection',
			shortcuts: [{ key: 'g', mod: true }],
			isAvailable: () => describeGroupSelectionBlocker(editor) === undefined,
			unavailableReason: () => describeGroupSelectionBlocker(editor),
			run: () => groupSelection(editor)
		},
		{
			id: 'add-auto-layout',
			changesDocument: true,
			label: 'Add auto layout',
			shortcuts: [{ key: 'a', shift: true }],
			isAvailable: () => describeGroupSelectionBlocker(editor) === undefined,
			unavailableReason: () => describeGroupSelectionBlocker(editor),
			run: () => addAutoLayoutToSelection(editor)
		},
		{
			id: 'ungroup',
			changesDocument: true,
			label: 'Ungroup',
			shortcuts: [{ key: 'g', mod: true, shift: true }],
			isAvailable: () => describeUngroupSelectionBlocker(editor) === undefined,
			unavailableReason: () => describeUngroupSelectionBlocker(editor),
			run: () => ungroupSelection(editor)
		},
		...createNudgeCommands(editor),
		...createLayerCommands(editor),
		{
			id: 'insert-rectangle',
			changesDocument: true,
			label: 'Insert rectangle',
			isAvailable: () => editor.editable,
			run: () => insertShape(editor, 'rectangle')
		},
		{
			id: 'insert-ellipse',
			changesDocument: true,
			label: 'Insert ellipse',
			isAvailable: () => editor.editable,
			run: () => insertShape(editor, 'ellipse')
		},
		{
			id: 'zoom-in',
			label: 'Zoom in',
			shortcuts: [{ key: '+' }, { key: '+', shift: true }, { key: '=' }],
			isAvailable: () => true,
			run: () => viewport.zoomBy(ZOOM_STEP)
		},
		{
			id: 'zoom-out',
			label: 'Zoom out',
			shortcuts: [{ key: '-' }],
			isAvailable: () => true,
			run: () => viewport.zoomBy(1 / ZOOM_STEP)
		},
		{
			id: 'zoom-to-fit',
			label: 'Zoom to fit',
			shortcuts: [{ key: '1', code: 'Digit1', shift: true }],
			isAvailable: () => editor.measurement.height > 0,
			run: () => viewport.fit(stageSize())
		},
		{
			id: 'toggle-grid',
			label: 'Snap to grid',
			isAvailable: () => true,
			run: () => (editor.gridSnapping = !editor.gridSnapping)
		},
		{
			id: 'toggle-reader-preview',
			label: 'Reader preview',
			isAvailable: () => true,
			run: () => (editor.readerPreview = !editor.readerPreview)
		}
	];
}
