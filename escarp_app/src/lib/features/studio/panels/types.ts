// SPDX-License-Identifier: AGPL-3.0-only

import type { NodeId } from '#lib/features/documents/types.ts';
import type { ElementIcon } from '../elements/registry.ts';

export interface LayerNote {
	label: string;
	detail: string;
}

export interface LayerRow {
	id: NodeId;
	label: string;
	typeLabel: string;
	icon: ElementIcon;
	locked: boolean;
	note: LayerNote | undefined;
	depth: number;
	parentId: NodeId | undefined;
	position: number;
	siblings: number;
	hasChildren: boolean;
	expanded: boolean;
}

export type SelectionMode = 'replace' | 'toggle' | 'range';
