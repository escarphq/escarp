// SPDX-License-Identifier: AGPL-3.0-only

import type { NodeId } from '#lib/features/documents/types.ts';
import type { ElementIcon } from '../elements/registry.ts';

export interface ElementEntry {
	id: NodeId;
	label: string;
	typeLabel: string;
	icon: ElementIcon;
	locked: boolean;
}

export interface LayerRow extends ElementEntry {
	depth: number;
	parentId: NodeId | undefined;
	position: number;
	siblings: number;
	hasChildren: boolean;
	expanded: boolean;
}

export type SelectionMode = 'replace' | 'toggle' | 'range';
