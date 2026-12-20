// SPDX-License-Identifier: AGPL-3.0-only

import type { StudioSession } from '../session/studio-session.svelte.ts';
import { separator, type MenuAction, type MenuDefinition, type MenuEntry } from '../ui/menu.ts';

export const CLIPBOARD_REASON = 'Copy and paste arrive with the clipboard format for documents.';

export function commandEntry(
	session: StudioSession,
	id: string,
	overrides: Partial<Pick<MenuAction, 'label' | 'icon' | 'checked'>> = {}
): MenuAction {
	const command = session.commands.get(id);
	if (!command) throw new Error(`Unknown Studio command: ${id}`);
	const available = command.isAvailable();
	return {
		kind: 'action',
		id,
		label: overrides.label ?? command.label,
		icon: overrides.icon,
		shortcut: session.commands.shortcut(id),
		checked: overrides.checked ?? command.isActive?.(),
		disabled: !available,
		reason: available ? undefined : command.unavailableReason?.(),
		run: () => session.commands.run(id)
	};
}

function unavailable(id: string, label: string, reason: string, shortcut?: string): MenuAction {
	return { kind: 'action', id, label, shortcut, disabled: true, reason, run: () => {} };
}

function modShortcut(session: StudioSession, key: string): string {
	return session.apple ? `⌘${key}` : `Ctrl+${key}`;
}

export function listClipboardEntries(session: StudioSession): MenuAction[] {
	return [
		unavailable('cut', 'Cut', CLIPBOARD_REASON, modShortcut(session, 'X')),
		unavailable('copy', 'Copy', CLIPBOARD_REASON, modShortcut(session, 'C')),
		unavailable('paste', 'Paste', CLIPBOARD_REASON, modShortcut(session, 'V'))
	];
}

export function listGroupEntries(session: StudioSession): MenuAction[] {
	return [
		commandEntry(session, 'group'),
		commandEntry(session, 'add-auto-layout'),
		commandEntry(session, 'ungroup')
	];
}

function historyLabel(prefix: string, label: string | undefined): string {
	return label ? `${prefix} ${label.toLowerCase()}` : prefix;
}

export interface MenuNavigation {
	newArticle: () => void;
	editProfile: (() => void) | undefined;
	viewPublished: (() => void) | undefined;
	exitStudio: () => void;
}

export function createMenus(session: StudioSession, navigation: MenuNavigation): MenuDefinition[] {
	const entry = (id: string, label?: string) => commandEntry(session, id, { label });
	const { editor } = session;
	const { store } = editor;

	return [
		{
			id: 'file',
			label: 'File',
			entries: (): MenuEntry[] => [
				{ kind: 'action', id: 'new-article', label: 'New article', run: navigation.newArticle },
				...(navigation.editProfile
					? [
							{
								kind: 'action' as const,
								id: 'edit-profile',
								label: 'Edit profile page',
								run: navigation.editProfile
							}
						]
					: []),
				entry('open-article', 'Open…'),
				{
					kind: 'action',
					id: 'view-published',
					label: session.profile ? 'View profile' : 'View published article',
					disabled: navigation.viewPublished === undefined,
					reason: navigation.viewPublished
						? undefined
						: `This ${session.profile ? 'page' : 'article'} is not public.`,
					run: () => navigation.viewPublished?.()
				},
				...(session.profile ? [] : [entry('create-translation', 'Create translation…')]),
				separator('file-1'),
				entry('save'),
				entry('download-document'),
				separator('file-2'),
				entry('publish', 'Publish…'),
				separator('file-3'),
				{ kind: 'action', id: 'exit', label: 'Exit Studio', run: navigation.exitStudio }
			]
		},
		{
			id: 'edit',
			label: 'Edit',
			entries: (): MenuEntry[] => [
				entry('undo', historyLabel('Undo', store.undoLabel)),
				entry('redo', historyLabel('Redo', store.redoLabel)),
				separator('edit-1'),
				entry('edit-text'),
				separator('edit-3'),
				...listClipboardEntries(session),
				entry('duplicate'),
				entry('delete'),
				separator('edit-2'),
				entry('select-all'),
				entry('clear-selection')
			]
		},
		{
			id: 'view',
			label: 'View',
			entries: (): MenuEntry[] => [
				entry('zoom-in'),
				entry('zoom-out'),
				entry('zoom-to-fit'),
				entry('zoom-to-selection'),
				entry('zoom-actual-size'),
				separator('view-1'),
				entry('toggle-rulers'),
				entry('toggle-dot-grid'),
				commandEntry(session, 'toggle-grid', { checked: editor.gridSnapping }),
				entry('clear-guides'),
				separator('view-2'),
				{
					kind: 'submenu',
					id: 'breakpoints',
					label: 'Breakpoint',
					entries: [
						entry('breakpoint-wide'),
						entry('breakpoint-medium'),
						entry('breakpoint-compact')
					]
				},
				commandEntry(session, 'toggle-reader-preview', { checked: editor.readerPreview }),
				separator('view-3'),
				entry('toggle-left-panel'),
				entry('toggle-inspector'),
				entry('toggle-panels'),
				separator('view-4'),
				{
					kind: 'submenu',
					id: 'theme',
					label: 'Theme',
					entries: [entry('theme-system'), entry('theme-dark'), entry('theme-light')]
				},
				entry('toggle-artboard-theme'),
				separator('view-5'),
				entry('toggle-single-key-shortcuts')
			]
		},
		{
			id: 'insert',
			label: 'Insert',
			entries: (): MenuEntry[] => [
				entry('insert-image', 'Image…'),
				entry('insert-rectangle', 'Rectangle'),
				entry('insert-ellipse', 'Ellipse'),
				separator('insert-1'),
				entry('panel-insert', 'All building blocks…')
			]
		},
		{
			id: 'arrange',
			label: 'Arrange',
			entries: (): MenuEntry[] => [
				entry('layer-front'),
				entry('layer-forward'),
				entry('layer-backward'),
				entry('layer-back'),
				separator('arrange-1'),
				...listGroupEntries(session)
			]
		},
		{
			id: 'help',
			label: 'Help',
			entries: (): MenuEntry[] => [entry('show-shortcuts')]
		}
	];
}
