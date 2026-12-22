// SPDX-License-Identifier: AGPL-3.0-only

import { INTERFACE_LANGUAGES } from '#lib/i18n/languages.ts';
import { chooseLocale } from '#lib/i18n/locale-navigation.ts';
import { m } from '#lib/paraglide/messages.js';
import { getLocale } from '#lib/paraglide/runtime.js';
import { isLockToggleUnlocking } from '../canvas/layer-edits.ts';
import { toInlineLabel } from '../inline-label.ts';
import type { StudioSession } from '../session/studio-session.svelte.ts';
import {
	separator,
	type MenuAction,
	type MenuDefinition,
	type MenuEntry,
	type MenuSubmenu
} from '../ui/menu.ts';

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

export function listClipboardEntries(session: StudioSession): MenuAction[] {
	return [
		commandEntry(session, 'cut'),
		commandEntry(session, 'copy'),
		commandEntry(session, 'paste')
	];
}

export function listLayerEntries(session: StudioSession): MenuAction[] {
	const { editor } = session;
	const unlocking = isLockToggleUnlocking(editor, editor.selection.ids);
	return [
		commandEntry(session, 'rename-layer'),
		commandEntry(session, 'toggle-lock', {
			label: unlocking ? m.studio_command_unlock() : undefined
		})
	];
}

export function listLayerMoveEntries(session: StudioSession): MenuAction[] {
	return [
		commandEntry(session, 'move-layer-up'),
		commandEntry(session, 'move-layer-down'),
		commandEntry(session, 'outdent-layer'),
		commandEntry(session, 'indent-layer')
	];
}

export function listGroupEntries(session: StudioSession): MenuAction[] {
	return [
		commandEntry(session, 'group'),
		commandEntry(session, 'add-auto-layout'),
		commandEntry(session, 'ungroup')
	];
}

export function createStylePresetMenu(session: StudioSession): MenuSubmenu {
	return {
		kind: 'submenu',
		id: 'style-presets',
		label: m.studio_style_presets_list_title(),
		entries: [
			commandEntry(session, 'create-style-preset'),
			commandEntry(session, 'apply-last-style-preset'),
			commandEntry(session, 'reset-style-preset'),
			commandEntry(session, 'detach-style-preset')
		]
	};
}

function listLanguageEntries(): MenuAction[] {
	return INTERFACE_LANGUAGES.map(({ locale, name }) => ({
		kind: 'action',
		id: `language-${locale}`,
		label: name,
		checked: locale === getLocale(),
		run: () => void chooseLocale(locale)
	}));
}

export function describeUndo(label: string | undefined): string {
	return label ? m.studio_menu_undo_action({ action: toInlineLabel(label) }) : m.studio_menu_undo();
}

export function describeRedo(label: string | undefined): string {
	return label ? m.studio_menu_redo_action({ action: toInlineLabel(label) }) : m.studio_menu_redo();
}

export interface MenuNavigation {
	newArticle: () => void;
	editProfile: (() => void) | undefined;
	viewPublished: (() => void) | undefined;
	openSimpleEditor?: () => void;
	exitStudio: () => void;
}

export function createMenus(session: StudioSession, navigation: MenuNavigation): MenuDefinition[] {
	const entry = (id: string, label?: string) => commandEntry(session, id, { label });
	const { editor } = session;
	const { store } = editor;

	return [
		{
			id: 'file',
			label: m.studio_menu_file(),
			entries: (): MenuEntry[] => [
				{
					kind: 'action',
					id: 'new-article',
					label: m.studio_menu_new_article(),
					run: navigation.newArticle
				},
				...(navigation.editProfile
					? [
							{
								kind: 'action' as const,
								id: 'edit-profile',
								label: m.studio_menu_edit_profile(),
								run: navigation.editProfile
							}
						]
					: []),
				entry('open-article', m.studio_menu_open()),
				{
					kind: 'action',
					id: 'view-published',
					label: session.profile
						? m.studio_menu_view_profile()
						: m.studio_menu_view_published_article(),
					disabled: navigation.viewPublished === undefined,
					reason: navigation.viewPublished
						? undefined
						: session.profile
							? m.studio_menu_not_public_page()
							: m.studio_menu_not_public_article(),
					run: () => navigation.viewPublished?.()
				},
				...(navigation.openSimpleEditor
					? [
							{
								kind: 'action' as const,
								id: 'open-simple-editor',
								label: m.studio_menu_open_simple_editor(),
								run: navigation.openSimpleEditor
							}
						]
					: []),
				...(session.profile
					? []
					: [entry('create-translation', m.studio_menu_create_translation())]),
				separator('file-1'),
				entry('save'),
				entry('download-document'),
				separator('file-2'),
				entry('publish', m.studio_menu_publish()),
				separator('file-3'),
				{ kind: 'action', id: 'exit', label: m.studio_menu_exit(), run: navigation.exitStudio }
			]
		},
		{
			id: 'edit',
			label: m.studio_menu_edit(),
			entries: (): MenuEntry[] => [
				entry('undo', describeUndo(store.undoLabel)),
				entry('redo', describeRedo(store.redoLabel)),
				separator('edit-1'),
				entry('edit-text'),
				entry('crop-image'),
				separator('edit-3'),
				...listClipboardEntries(session),
				entry('copy-style'),
				entry('paste-style'),
				createStylePresetMenu(session),
				entry('duplicate'),
				entry('duplicate-section'),
				entry('delete'),
				separator('edit-4'),
				...listLayerEntries(session),
				separator('edit-2'),
				entry('select-all'),
				entry('clear-selection')
			]
		},
		{
			id: 'view',
			label: m.studio_menu_view(),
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
				commandEntry(session, 'toggle-column-grid', { checked: editor.columnGridVisible }),
				entry('clear-guides'),
				separator('view-2'),
				{
					kind: 'submenu',
					id: 'breakpoints',
					label: m.studio_menu_breakpoint(),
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
					label: m.studio_menu_theme(),
					entries: [entry('theme-system'), entry('theme-dark'), entry('theme-light')]
				},
				{
					kind: 'submenu',
					id: 'language',
					label: m.language_label(),
					entries: listLanguageEntries()
				},
				entry('toggle-artboard-theme'),
				separator('view-5'),
				entry('toggle-single-key-shortcuts')
			]
		},
		{
			id: 'insert',
			label: m.studio_menu_insert(),
			entries: (): MenuEntry[] => [
				entry('insert-image', m.studio_menu_image()),
				entry('insert-rectangle', m.studio_menu_rectangle()),
				entry('insert-ellipse', m.studio_menu_ellipse()),
				entry('add-source'),
				separator('insert-1'),
				entry('panel-insert', m.studio_menu_all_building_blocks())
			]
		},
		{
			id: 'arrange',
			label: m.studio_menu_arrange(),
			entries: (): MenuEntry[] => [
				entry('layer-front'),
				entry('layer-forward'),
				entry('layer-backward'),
				entry('layer-back'),
				separator('arrange-3'),
				...listLayerMoveEntries(session),
				separator('arrange-1'),
				...listGroupEntries(session),
				separator('arrange-2'),
				entry('connect')
			]
		},
		{
			id: 'help',
			label: m.studio_menu_help(),
			entries: (): MenuEntry[] => [entry('show-shortcuts')]
		}
	];
}
