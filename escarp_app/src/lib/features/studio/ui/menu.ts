// SPDX-License-Identifier: AGPL-3.0-only

import type { StudioIcon } from './icon.ts';

export interface MenuAction {
	kind: 'action';
	id: string;
	label: string;
	icon?: StudioIcon;
	shortcut?: string;
	checked?: boolean;
	disabled?: boolean;
	reason?: string;
	run: () => void;
}

export interface MenuSeparator {
	kind: 'separator';
	id: string;
}

export interface MenuSubmenu {
	kind: 'submenu';
	id: string;
	label: string;
	icon?: StudioIcon;
	entries: readonly MenuEntry[];
}

export type MenuEntry = MenuAction | MenuSeparator | MenuSubmenu;

export interface MenuDefinition {
	id: string;
	label: string;
	entries: () => readonly MenuEntry[];
}

export function separator(id: string): MenuSeparator {
	return { kind: 'separator', id };
}

export function isInteractive(entry: MenuEntry): entry is MenuAction | MenuSubmenu {
	return entry.kind !== 'separator';
}

export function nextInteractiveIndex(
	entries: readonly MenuEntry[],
	from: number,
	step: 1 | -1
): number {
	const count = entries.length;
	for (let offset = 1; offset <= count; offset += 1) {
		const index = (((from + step * offset) % count) + count) % count;
		if (isInteractive(entries[index])) return index;
	}
	return -1;
}
