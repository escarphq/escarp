// SPDX-License-Identifier: AGPL-3.0-only

import Bold from '@lucide/svelte/icons/bold';
import Code from '@lucide/svelte/icons/code';
import Italic from '@lucide/svelte/icons/italic';
import List from '@lucide/svelte/icons/list';
import ListOrdered from '@lucide/svelte/icons/list-ordered';
import Subscript from '@lucide/svelte/icons/subscript';
import Superscript from '@lucide/svelte/icons/superscript';
import type { ListKind } from '#lib/features/studio/text/commands.ts';
import type { SimpleMarkName } from '#lib/features/studio/text/schema.ts';
import type { StudioIcon } from '#lib/features/studio/ui/icon.ts';
import { m } from '#lib/paraglide/messages.js';

export interface MarkTool {
	mark: SimpleMarkName;
	label: () => string;
	icon: StudioIcon;
	key: string;
}

export interface ListTool {
	kind: ListKind;
	label: () => string;
	icon: StudioIcon;
	key: string;
}

export const MAIN_MARKS: readonly MarkTool[] = [
	{ mark: 'strong', label: m.studio_format_bold, icon: Bold, key: 'B' },
	{ mark: 'emphasis', label: m.studio_format_italic, icon: Italic, key: 'I' }
];

export const MORE_MARKS: readonly MarkTool[] = [
	{ mark: 'code', label: m.studio_format_code, icon: Code, key: 'E' },
	{ mark: 'subscript', label: m.studio_format_subscript, icon: Subscript, key: ',' },
	{ mark: 'superscript', label: m.studio_format_superscript, icon: Superscript, key: '.' }
];

export const LIST_TOOLS: readonly ListTool[] = [
	{ kind: 'bulleted', label: m.studio_format_bulleted, icon: List, key: '8' },
	{ kind: 'numbered', label: m.studio_format_numbered, icon: ListOrdered, key: '7' }
];

export function describeShortcut(apple: boolean, key: string, shift = false): string {
	const pressed = shift ? `${m.studio_key_shift()}+${key}` : key;
	return apple ? `⌘${pressed}` : `${m.studio_key_ctrl()}+${pressed}`;
}

export function findNextTool(index: number, count: number, key: string): number | undefined {
	switch (key) {
		case 'ArrowRight':
			return (index + 1) % count;
		case 'ArrowLeft':
			return (index - 1 + count) % count;
		case 'Home':
			return 0;
		case 'End':
			return count - 1;
		default:
			return undefined;
	}
}
