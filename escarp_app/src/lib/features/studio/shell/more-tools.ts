// SPDX-License-Identifier: AGPL-3.0-only

import Columns2 from '@lucide/svelte/icons/columns-2';
import Group from '@lucide/svelte/icons/group';
import MessageSquare from '@lucide/svelte/icons/message-square';
import PenTool from '@lucide/svelte/icons/pen-tool';
import Ruler from '@lucide/svelte/icons/ruler';
import type { StudioSession } from '../session/studio-session.svelte.ts';
import type { MenuEntry } from '../ui/menu.ts';
import { commandEntry } from './menus.ts';

export function listMoreTools(session: StudioSession): MenuEntry[] {
	return [
		commandEntry(session, 'group', { label: 'Group', icon: Group }),
		commandEntry(session, 'add-auto-layout', { label: 'Auto layout', icon: Columns2 }),
		...PLANNED_TOOLS
	];
}

const PLANNED_TOOLS: readonly MenuEntry[] = [
	{
		kind: 'action',
		id: 'pen',
		label: 'Pen',
		icon: PenTool,
		disabled: true,
		reason: 'Vector paths are not part of the document model yet.',
		run: () => {}
	},
	{
		kind: 'action',
		id: 'measure',
		label: 'Measure',
		icon: Ruler,
		disabled: true,
		reason: 'Distance measurement is planned.',
		run: () => {}
	},
	{
		kind: 'action',
		id: 'comment',
		label: 'Comment',
		icon: MessageSquare,
		disabled: true,
		reason: 'Comments arrive with collaboration.',
		run: () => {}
	}
];
