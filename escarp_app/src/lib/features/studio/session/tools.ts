// SPDX-License-Identifier: AGPL-3.0-only

import Circle from '@lucide/svelte/icons/circle';
import Hand from '@lucide/svelte/icons/hand';
import ImageIcon from '@lucide/svelte/icons/image';
import MousePointer2 from '@lucide/svelte/icons/mouse-pointer-2';
import Square from '@lucide/svelte/icons/square';
import Type from '@lucide/svelte/icons/type';
import type { ShapeKind } from '#lib/features/documents/types.ts';
import type { Shortcut } from '../core/commands.ts';
import type { StudioIcon } from '../ui/icon.ts';

export type ToolId = 'select' | 'hand' | 'text' | 'image' | 'rectangle' | 'ellipse';

export interface ToolDefinition {
	id: ToolId;
	label: string;
	icon: StudioIcon;
	shortcut: Shortcut;
	shape?: ShapeKind;
	unavailableReason?: string;
}

export const TEXT_EDITING_REASON = 'Writing on the canvas arrives with the text editor.';
export const MEDIA_REASON = 'Images need media storage, which Escarp does not provide yet.';

export const TOOLS: readonly ToolDefinition[] = [
	{ id: 'select', label: 'Select', icon: MousePointer2, shortcut: { key: 'v' } },
	{ id: 'hand', label: 'Hand', icon: Hand, shortcut: { key: 'h' } },
	{
		id: 'text',
		label: 'Text',
		icon: Type,
		shortcut: { key: 't' },
		unavailableReason: TEXT_EDITING_REASON
	},
	{
		id: 'image',
		label: 'Image',
		icon: ImageIcon,
		shortcut: { key: 'i' },
		unavailableReason: MEDIA_REASON
	},
	{
		id: 'rectangle',
		label: 'Rectangle',
		icon: Square,
		shortcut: { key: 'r' },
		shape: 'rectangle'
	},
	{ id: 'ellipse', label: 'Ellipse', icon: Circle, shortcut: { key: 'o' }, shape: 'ellipse' }
];

export function findTool(id: ToolId): ToolDefinition {
	return TOOLS.find((tool) => tool.id === id) ?? TOOLS[0];
}
