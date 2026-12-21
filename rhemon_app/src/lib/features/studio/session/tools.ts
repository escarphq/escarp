// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import Circle from '@lucide/svelte/icons/circle';
import Hand from '@lucide/svelte/icons/hand';
import ImageIcon from '@lucide/svelte/icons/image';
import MousePointer2 from '@lucide/svelte/icons/mouse-pointer-2';
import Pencil from '@lucide/svelte/icons/pencil';
import PenTool from '@lucide/svelte/icons/pen-tool';
import Square from '@lucide/svelte/icons/square';
import Type from '@lucide/svelte/icons/type';
import Workflow from '@lucide/svelte/icons/workflow';
import type { ShapeKind } from '#lib/features/documents/types.ts';
import type { Shortcut } from '../core/commands.ts';
import type { DrawingToolId } from '../drawing/drawing.svelte.ts';
import type { StudioIcon } from '../ui/icon.ts';

export type ToolId =
	'select' | 'hand' | 'text' | 'image' | 'rectangle' | 'ellipse' | 'connector' | DrawingToolId;

export interface ToolDefinition {
	id: ToolId;
	label: string;
	icon: StudioIcon;
	shortcut: Shortcut;
	shape?: ShapeKind;
	drawing?: DrawingToolId;
	unavailableReason?: string;
}

export const TOOLS: readonly ToolDefinition[] = [
	{
		id: 'select',
		get label() {
			return m.studio_tool_select();
		},
		icon: MousePointer2,
		shortcut: { key: 'v' }
	},
	{
		id: 'hand',
		get label() {
			return m.studio_tool_hand();
		},
		icon: Hand,
		shortcut: { key: 'h' }
	},
	{
		id: 'text',
		get label() {
			return m.studio_tool_text();
		},
		icon: Type,
		shortcut: { key: 't' }
	},
	{
		id: 'image',
		get label() {
			return m.studio_tool_image();
		},
		icon: ImageIcon,
		shortcut: { key: 'i' }
	},
	{
		id: 'rectangle',
		get label() {
			return m.studio_tool_rectangle();
		},
		icon: Square,
		shortcut: { key: 'r' },
		shape: 'rectangle'
	},
	{
		id: 'ellipse',
		get label() {
			return m.studio_tool_ellipse();
		},
		icon: Circle,
		shortcut: { key: 'o' },
		shape: 'ellipse'
	},
	{
		id: 'pen',
		get label() {
			return m.studio_tool_pen();
		},
		icon: PenTool,
		shortcut: { key: 'p' },
		drawing: 'pen'
	},
	{
		id: 'pencil',
		get label() {
			return m.studio_tool_pencil();
		},
		icon: Pencil,
		shortcut: { key: 'p', shift: true },
		drawing: 'pencil'
	},
	{
		id: 'connector',
		get label() {
			return m.studio_tool_connector();
		},
		icon: Workflow,
		shortcut: { key: 'l' }
	}
];

export function findTool(id: ToolId): ToolDefinition {
	return TOOLS.find((tool) => tool.id === id) ?? TOOLS[0];
}
