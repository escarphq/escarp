// SPDX-License-Identifier: AGPL-3.0-only

import type { Breakpoint, NodeId } from '#lib/features/documents/types.ts';
import { zoomToNodes } from '../canvas/view/framing.ts';
import type { Command } from '../core/commands.ts';
import type { DraftSync } from '../drafts/draft-sync.svelte.ts';
import { describePause } from '../drafts/messages.ts';
import { downloadDocument } from './download.ts';
import type {
	LeftPanelTab,
	StudioSession,
	StudioThemePreference
} from './studio-session.svelte.ts';
import { BREAKPOINT_LABELS } from './studio-session.svelte.ts';
import { TOOLS } from './tools.ts';

const PANEL_TABS: readonly { tab: LeftPanelTab; label: string; key: string }[] = [
	{ tab: 'layers', label: 'Show layers', key: '1' },
	{ tab: 'insert', label: 'Show insert library', key: '2' },
	{ tab: 'assets', label: 'Show assets', key: '3' }
];

const THEMES: readonly { theme: StudioThemePreference; label: string }[] = [
	{ theme: 'system', label: 'Match system' },
	{ theme: 'dark', label: 'Dark' },
	{ theme: 'light', label: 'Light' }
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
			label,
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
			label: 'Left panel',
			shortcuts: [{ key: '[', code: 'BracketLeft', alt: true }],
			isAvailable: () => true,
			isActive: () => session.panels.leftOpen,
			run: () => (session.panels.leftOpen = !session.panels.leftOpen)
		},
		{
			id: 'toggle-inspector',
			label: 'Inspector',
			shortcuts: [{ key: ']', code: 'BracketRight', alt: true }],
			isAvailable: () => true,
			isActive: () => session.panels.inspectorOpen,
			run: () => (session.panels.inspectorOpen = !session.panels.inspectorOpen)
		},
		{
			id: 'toggle-panels',
			label: 'Show panels',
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
			label: 'Zoom to 100%',
			shortcuts: [{ key: '0', code: 'Digit0', shift: true }],
			isAvailable: () => true,
			run: () => viewport.zoomAt(viewport.center(), 1)
		},
		{
			id: 'zoom-to-selection',
			label: 'Zoom to selection',
			shortcuts: [{ key: '2', code: 'Digit2', shift: true }],
			isAvailable: () => session.editor.selectedIds.length > 0,
			unavailableReason: () => 'Select an element first.',
			run: () => zoomToNodes(session.editor, session.editor.selectedIds)
		},
		{
			id: 'toggle-rulers',
			label: 'Rulers',
			shortcuts: [{ key: 'r', shift: true }],
			isAvailable: () => true,
			isActive: () => session.view.rulers,
			run: () => (session.view.rulers = !session.view.rulers)
		},
		{
			id: 'toggle-dot-grid',
			label: 'Dot grid',
			shortcuts: [{ key: "'", code: 'Quote', mod: true }],
			isAvailable: () => true,
			isActive: () => session.view.dotGrid,
			run: () => (session.view.dotGrid = !session.view.dotGrid)
		},
		{
			id: 'clear-guides',
			label: 'Clear guides',
			isAvailable: () => session.guides.length > 0,
			unavailableReason: () => 'Drag from a ruler to add a guide.',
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
			label,
			isAvailable: () => true,
			isActive: () => session.themePreference === theme,
			run: () => session.setTheme(theme)
		})),
		{
			id: 'toggle-single-key-shortcuts',
			label: 'Single-key shortcuts',
			isAvailable: () => true,
			isActive: () => session.singleKeyShortcuts,
			run: () => session.setSingleKeyShortcuts(!session.singleKeyShortcuts)
		},
		{
			id: 'toggle-artboard-theme',
			label: 'Dark artboard',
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

function describePublishBlocker(sync: DraftSync): string {
	return sync.pause ? describePause(sync.pause).detail : 'There are no changes to publish.';
}

function createDocumentCommands(session: StudioSession): Command[] {
	return [
		{
			id: 'insert-image',
			label: 'Insert image',
			isAvailable: () => true,
			run: () => session.openMediaLibrary()
		},
		{
			id: 'edit-text',
			label: 'Edit text',
			shortcuts: [{ key: 'enter' }],
			isAvailable: () => findEditableText(session) !== undefined,
			unavailableReason: () => 'Select one heading, text or image.',
			run: () => {
				const id = findEditableText(session);
				if (id !== undefined) session.startTextEdit(id);
			}
		},
		{
			id: 'open-article',
			label: 'Open article',
			shortcuts: [{ key: 'o', mod: true }],
			isAvailable: () => true,
			run: () => (session.openArticleOpen = true)
		},
		{
			id: 'save',
			label: 'Save draft',
			shortcuts: [{ key: 's', mod: true }],
			whileTyping: true,
			isAvailable: () => session.sync.unsaved,
			unavailableReason: () => 'There are no unsaved changes.',
			run: () => {
				if (session.sync.pause) session.draftDecisionOpen = true;
				else void session.sync.flush();
			}
		},
		{
			id: 'publish',
			label: 'Publish',
			isAvailable: () => session.sync.publishable,
			unavailableReason: () => describePublishBlocker(session.sync),
			run: () => {
				session.finishTextEdit();
				session.publishOpen = true;
			}
		},
		{
			id: 'create-translation',
			label: 'Create translation',
			isAvailable: () => session.articleId !== undefined,
			unavailableReason: () => 'Publish the article first.',
			run: () => {
				session.finishTextEdit();
				session.translationOpen = true;
			}
		},
		{
			id: 'download-document',
			label: 'Download document JSON',
			isAvailable: () => true,
			run: () => downloadDocument(session.readCurrentDocument(), session.fileName)
		},
		{
			id: 'show-shortcuts',
			label: 'Keyboard shortcuts',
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
		...createDocumentCommands(session)
	];
}
