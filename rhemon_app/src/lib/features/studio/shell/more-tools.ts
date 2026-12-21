// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import Columns2 from '@lucide/svelte/icons/columns-2';
import Group from '@lucide/svelte/icons/group';
import MessageSquare from '@lucide/svelte/icons/message-square';
import Ruler from '@lucide/svelte/icons/ruler';
import type { StudioSession } from '../session/studio-session.svelte.ts';
import type { MenuEntry } from '../ui/menu.ts';
import { commandEntry } from './menus.ts';

export function listMoreTools(session: StudioSession): MenuEntry[] {
	return [
		commandEntry(session, 'group', { label: m.studio_more_tool_group(), icon: Group }),
		commandEntry(session, 'add-auto-layout', {
			label: m.studio_more_tool_auto_layout(),
			icon: Columns2
		}),
		...listPlannedTools()
	];
}

function listPlannedTools(): MenuEntry[] {
	return [
		{
			kind: 'action',
			id: 'measure',
			label: m.studio_more_tool_measure(),
			icon: Ruler,
			disabled: true,
			reason: m.studio_more_tool_measure_reason(),
			run: () => {}
		},
		{
			kind: 'action',
			id: 'comment',
			label: m.studio_more_tool_comment(),
			icon: MessageSquare,
			disabled: true,
			reason: m.studio_more_tool_comment_reason(),
			run: () => {}
		}
	];
}
