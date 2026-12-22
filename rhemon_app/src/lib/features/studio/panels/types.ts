// SPDX-License-Identifier: AGPL-3.0-only

import type { NodeId } from '#lib/features/documents/types.ts';
import type { LayerLock } from '../canvas/locks.ts';
import type { ElementIcon } from '../elements/registry.ts';

export interface LayerNote {
	label: string;
	detail: string;
}

export interface StackPlace {
	position: number;
	count: number;
}

export interface LayerRow {
	id: NodeId;
	label: string;
	typeLabel: string;
	icon: ElementIcon;
	uneditable: boolean;
	lock: LayerLock | undefined;
	lockable: boolean;
	note: LayerNote | undefined;
	depth: number;
	parentId: NodeId | undefined;
	containerId: NodeId | undefined;
	stack: StackPlace | undefined;
	stackEditable: boolean;
	position: number;
	siblings: number;
	hasChildren: boolean;
	expanded: boolean;
}

export type DropZone = 'before' | 'after' | 'into';

export type SelectionMode = 'replace' | 'toggle' | 'range';
