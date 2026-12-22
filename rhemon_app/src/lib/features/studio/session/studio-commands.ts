// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import type { Breakpoint, NodeId } from '#lib/features/documents/types.ts';
import { zoomToNodes } from '../canvas/view/framing.ts';
import type { Command } from '../core/commands.ts';
import type { DraftSync } from '../drafts/draft-sync.svelte.ts';
import { describePause } from '../drafts/messages.ts';
import { createLayerCommands } from '../panels/layers/layer-commands.ts';
import { canAddSource, describeSourceLimit } from '../sources/studio-sources.svelte.ts';
import { copyStyle, pasteStyle } from '../style/style-clipboard.ts';
import {
	applyLastPreset,
	createPresetFromSelection,
	describeApplyLastPresetBlocker,
	describeCreatePresetBlocker,
	describeDetachPresetBlocker,
	describeResetPresetBlocker,
	detachSelectionFromPresets,
	resetSelectionToPresets
} from '../style-presets/preset-actions.ts';
import { downloadDocument } from './download.ts';
import type {
	LeftPanelTab,
	StudioSession,
	StudioThemePreference
} from './studio-session.svelte.ts';
import { BREAKPOINT_LABELS } from './studio-session.svelte.ts';
import { TOOLS } from './tools.ts';

const PANEL_TABS: readonly { tab: LeftPanelTab; label: () => string; key: string }[] = [
	{ tab: 'layers', label: m.studio_command_show_layers, key: '1' },
	{ tab: 'insert', label: m.studio_command_show_insert_library, key: '2' },
	{ tab: 'assets', label: m.studio_command_show_assets, key: '3' }
];

const THEMES: readonly { theme: StudioThemePreference; label: () => string }[] = [
	{ theme: 'system', label: m.studio_theme_system },
	{ theme: 'dark', label: m.studio_theme_dark },
	{ theme: 'light', label: m.studio_theme_light }
];

const BREAKPOINT_ORDER: readonly Breakpoint[] = ['wide', 'medium', 'compact'];

function createToolCommands(session: StudioSession): Command[] {
	return TOOLS.map((tool) => ({
		id: `tool-${tool.id}`,
		label: tool.label,
		shortcuts: [tool.shortcut],
		isAvailable: () => session.toolUnavailableReason(tool.id) === undefined,
		unavailableReason: () => session.toolUnavailableReason(tool.id),
		isActive: () => session.tool === tool.id,
		run: () => session.setTool(tool.id)
	}));
}

function createPanelCommands(session: StudioSession): Command[] {
	return [
		...PANEL_TABS.map(({ tab, label, key }) => ({
			id: `panel-${tab}`,
			label: label(),
			shortcuts: [{ key, alt: true }],
			isAvailable: () => true,
			isActive: () => session.panels.leftOpen && session.panels.leftTab === tab,
			run: () => {
				session.panels.leftOpen = true;
				session.panels.leftTab = tab;
			}
		})),
		{
			id: 'toggle-left-panel',
			label: m.studio_command_left_panel(),
			shortcuts: [{ key: '[', code: 'BracketLeft', alt: true }],
			isAvailable: () => true,
			isActive: () => session.panels.leftOpen,
			run: () => (session.panels.leftOpen = !session.panels.leftOpen)
		},
		{
			id: 'toggle-inspector',
			label: m.studio_command_inspector(),
			shortcuts: [{ key: ']', code: 'BracketRight', alt: true }],
			isAvailable: () => true,
			isActive: () => session.panels.inspectorOpen,
			run: () => (session.panels.inspectorOpen = !session.panels.inspectorOpen)
		},
		{
			id: 'toggle-panels',
			label: m.studio_command_show_panels(),
			shortcuts: [{ key: '\\', code: 'Backslash', mod: true }],
			isAvailable: () => true,
			isActive: () => session.panels.leftOpen || session.panels.inspectorOpen,
			run: () => {
				const open = !(session.panels.leftOpen || session.panels.inspectorOpen);
				session.panels.leftOpen = open;
				session.panels.inspectorOpen = open;
			}
		}
	];
}

function createViewCommands(session: StudioSession): Command[] {
	const viewport = session.editor.viewport;
	return [
		{
			id: 'zoom-actual-size',
			label: m.studio_command_zoom_actual_size(),
			shortcuts: [{ key: '0', code: 'Digit0', shift: true }],
			isAvailable: () => true,
			run: () => viewport.zoomAt(viewport.center(), 1)
		},
		{
			id: 'zoom-to-selection',
			label: m.studio_command_zoom_to_selection(),
			shortcuts: [{ key: '2', code: 'Digit2', shift: true }],
			isAvailable: () => session.editor.selectedIds.length > 0,
			unavailableReason: () => m.studio_command_zoom_to_selection_reason(),
			run: () => zoomToNodes(session.editor, session.editor.selectedIds)
		},
		{
			id: 'toggle-rulers',
			label: m.studio_command_rulers(),
			shortcuts: [{ key: 'r', shift: true }],
			isAvailable: () => true,
			isActive: () => session.view.rulers,
			run: () => (session.view.rulers = !session.view.rulers)
		},
		{
			id: 'toggle-dot-grid',
			label: m.studio_command_dot_grid(),
			shortcuts: [{ key: "'", code: 'Quote', mod: true }],
			isAvailable: () => true,
			isActive: () => session.view.dotGrid,
			run: () => (session.view.dotGrid = !session.view.dotGrid)
		},
		{
			id: 'clear-guides',
			label: m.studio_command_clear_guides(),
			isAvailable: () => session.guides.length > 0,
			unavailableReason: () => m.studio_command_clear_guides_reason(),
			run: () => (session.guides = [])
		},
		...BREAKPOINT_ORDER.map((breakpoint) => ({
			id: `breakpoint-${breakpoint}`,
			label: BREAKPOINT_LABELS[breakpoint],
			isAvailable: () => true,
			isActive: () => session.editor.breakpoint === breakpoint,
			run: () => session.setBreakpoint(breakpoint)
		})),
		...THEMES.map(({ theme, label }) => ({
			id: `theme-${theme}`,
			label: label(),
			isAvailable: () => true,
			isActive: () => session.themePreference === theme,
			run: () => session.setTheme(theme)
		})),
		{
			id: 'toggle-single-key-shortcuts',
			label: m.studio_command_single_key_shortcuts(),
			isAvailable: () => true,
			isActive: () => session.singleKeyShortcuts,
			run: () => session.setSingleKeyShortcuts(!session.singleKeyShortcuts)
		},
		{
			id: 'toggle-artboard-theme',
			label: m.studio_command_dark_artboard(),
			isAvailable: () => true,
			isActive: () => session.view.artboardTheme === 'dark',
			run: () =>
				(session.view.artboardTheme = session.view.artboardTheme === 'dark' ? 'light' : 'dark')
		}
	];
}

function findEditableText(session: StudioSession): NodeId | undefined {
	const { editor } = session;
	const [id] = editor.selectedIds;
	if (editor.selectedIds.length !== 1 || editor.readerPreview) return undefined;
	return editor.can(id, 'editText') ? id : undefined;
}

function findCroppableImage(session: StudioSession): NodeId | undefined {
	const { editor, crop } = session;
	const [id] = editor.selectedIds;
	return editor.selectedIds.length === 1 && crop.canStart(id) ? id : undefined;
}

function describePublishBlocker(sync: DraftSync): string {
	return sync.pause
		? describePause(sync.pause).detail
		: m.studio_command_publish_reason_no_changes();
}

function describePasteStyleBlocker({ copiedStyle, editor }: StudioSession): string | undefined {
	if (!copiedStyle) return m.studio_command_paste_style_reason();
	return editor.selectedIds.length === 0 ? m.studio_command_zoom_to_selection_reason() : undefined;
}

function createClipboardCommands({ clipboard }: StudioSession): Command[] {
	return [
		{
			id: 'cut',
			changesDocument: true,
			restoresFocus: true,
			label: m.studio_menu_cut(),
			shortcuts: [{ key: 'x', mod: true, native: true }],
			isAvailable: () => clipboard.describeCutBlocker() === undefined,
			unavailableReason: () => clipboard.describeCutBlocker(),
			run: () => clipboard.cut()
		},
		{
			id: 'copy',
			restoresFocus: true,
			label: m.studio_menu_copy(),
			shortcuts: [{ key: 'c', mod: true, native: true }],
			isAvailable: () => clipboard.describeCopyBlocker() === undefined,
			unavailableReason: () => clipboard.describeCopyBlocker(),
			run: () => clipboard.copy()
		},
		{
			id: 'paste',
			changesDocument: true,
			restoresFocus: true,
			label: m.studio_menu_paste(),
			shortcuts: [{ key: 'v', mod: true, native: true }],
			isAvailable: () => clipboard.describeSharedPasteBlocker() === undefined,
			unavailableReason: () => clipboard.describeSharedPasteBlocker(),
			run: () => clipboard.pasteShared()
		}
	];
}

function createStyleCommands(session: StudioSession): Command[] {
	const { editor } = session;
	const copySelected = () =>
		editor.selectedIds.length === 1
			? copyStyle(editor.document.nodes[editor.selectedIds[0]])
			: undefined;
	return [
		{
			id: 'copy-style',
			label: m.studio_command_copy_style(),
			shortcuts: [{ key: 'c', code: 'KeyC', mod: true, alt: true }],
			isAvailable: () => copySelected() !== undefined,
			unavailableReason: () => m.studio_command_copy_style_reason(),
			run: () => (session.copiedStyle = copySelected())
		},
		{
			id: 'paste-style',
			changesDocument: true,
			label: m.studio_command_paste_style(),
			shortcuts: [{ key: 'v', code: 'KeyV', mod: true, alt: true }],
			isAvailable: () => describePasteStyleBlocker(session) === undefined,
			unavailableReason: () => describePasteStyleBlocker(session),
			run: () => {
				const { copiedStyle } = session;
				if (!copiedStyle) return;
				const { store, selectedIds } = editor;
				store.commit(pasteStyle(store.committedDocument, selectedIds, copiedStyle));
			}
		}
	];
}

function createStylePresetCommands(session: StudioSession): Command[] {
	const { editor } = session;
	return [
		{
			id: 'create-style-preset',
			changesDocument: true,
			label: m.studio_command_create_style_preset(),
			isAvailable: () => describeCreatePresetBlocker(editor) === undefined,
			unavailableReason: () => describeCreatePresetBlocker(editor),
			run: () => createPresetFromSelection(session)
		},
		{
			id: 'apply-last-style-preset',
			changesDocument: true,
			label: m.studio_command_apply_last_style_preset(),
			isAvailable: () => describeApplyLastPresetBlocker(session) === undefined,
			unavailableReason: () => describeApplyLastPresetBlocker(session),
			run: () => applyLastPreset(session)
		},
		{
			id: 'reset-style-preset',
			changesDocument: true,
			label: m.studio_command_reset_style_preset(),
			isAvailable: () => describeResetPresetBlocker(editor) === undefined,
			unavailableReason: () => describeResetPresetBlocker(editor),
			run: () => resetSelectionToPresets(editor)
		},
		{
			id: 'detach-style-preset',
			changesDocument: true,
			label: m.studio_command_detach_style_preset(),
			isAvailable: () => describeDetachPresetBlocker(editor) === undefined,
			unavailableReason: () => describeDetachPresetBlocker(editor),
			run: () => detachSelectionFromPresets(editor)
		}
	];
}

function createDocumentCommands(session: StudioSession): Command[] {
	return [
		{
			id: 'insert-image',
			label: m.studio_command_insert_image(),
			isAvailable: () => true,
			run: () => session.openMediaLibrary()
		},
		{
			id: 'edit-text',
			label: m.studio_command_edit_text(),
			shortcuts: [{ key: 'enter' }],
			isAvailable: () => findEditableText(session) !== undefined,
			unavailableReason: () => m.studio_command_edit_text_reason(),
			run: () => {
				const id = findEditableText(session);
				if (id !== undefined) session.startEditing(id);
			}
		},
		{
			id: 'insert-citation',
			label: m.studio_command_insert_citation(),
			shortcuts: [{ key: 'c', code: 'KeyC', shift: true, alt: true }],
			whileTyping: true,
			isAvailable: () => session.activeTextEditor !== undefined,
			unavailableReason: () => m.studio_command_insert_citation_reason(),
			run: () => session.sources.openCitation()
		},
		{
			id: 'add-source',
			label: m.studio_command_add_source(),
			isAvailable: () => canAddSource(session.editor.store.committedDocument),
			unavailableReason: () => describeSourceLimit(),
			run: () => session.sources.openSource()
		},
		{
			id: 'crop-image',
			label: m.studio_command_crop_image(),
			shortcuts: [{ key: 'c' }],
			isAvailable: () => !session.editor.readerPreview && findCroppableImage(session) !== undefined,
			unavailableReason: () => m.studio_command_crop_image_reason(),
			run: () => {
				const id = findCroppableImage(session);
				if (id !== undefined) session.startCrop(id);
			}
		},
		{
			id: 'open-article',
			label: m.studio_command_open_article(),
			shortcuts: [{ key: 'o', mod: true }],
			isAvailable: () => true,
			run: () => (session.openArticleOpen = true)
		},
		{
			id: 'save',
			label: m.studio_command_save_draft(),
			shortcuts: [{ key: 's', mod: true }],
			whileTyping: true,
			isAvailable: () => session.sync.unsaved,
			unavailableReason: () => m.studio_command_save_draft_reason(),
			run: () => {
				if (session.sync.pause) session.draftDecisionOpen = true;
				else void session.sync.flush();
			}
		},
		{
			id: 'publish',
			label: m.studio_command_publish(),
			isAvailable: () => session.sync.publishable,
			unavailableReason: () => describePublishBlocker(session.sync),
			run: () => {
				session.finishTextEdit();
				session.publishOpen = true;
			}
		},
		{
			id: 'create-translation',
			label: m.studio_command_create_translation(),
			isAvailable: () => session.articleId !== undefined,
			unavailableReason: () => m.studio_command_create_translation_reason(),
			run: () => {
				session.finishTextEdit();
				session.translationOpen = true;
			}
		},
		{
			id: 'download-document',
			label: m.studio_command_download_document(),
			isAvailable: () => true,
			run: () => downloadDocument(session.readCurrentDocument(), session.fileName)
		},
		{
			id: 'show-shortcuts',
			label: m.studio_command_keyboard_shortcuts(),
			shortcuts: [{ key: '?', code: 'Slash', shift: true }],
			isAvailable: () => true,
			run: () => (session.shortcutsOpen = true)
		}
	];
}

export function createStudioCommands(session: StudioSession): Command[] {
	return [
		...createToolCommands(session),
		...createPanelCommands(session),
		...createViewCommands(session),
		...createClipboardCommands(session),
		...createStyleCommands(session),
		...createStylePresetCommands(session),
		...createDocumentCommands(session),
		...createLayerCommands(session)
	];
}
