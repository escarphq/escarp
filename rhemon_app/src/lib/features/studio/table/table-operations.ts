// SPDX-License-Identifier: AGPL-3.0-only

import { setNodeField, type Operation } from '#lib/features/documents/operations.ts';
import type { NodeId, TableNode } from '#lib/features/documents/types.ts';

const EDITED_FIELDS = ['columns', 'rows', 'headerRows', 'headerColumns', 'lines'] as const;

export function describeTableChange(id: NodeId, previous: TableNode, next: TableNode): Operation[] {
	return EDITED_FIELDS.filter((field) => {
		if (previous[field] === next[field]) return false;
		return JSON.stringify(previous[field]) !== JSON.stringify(next[field]);
	}).map((field) => setNodeField(id, field, next[field]));
}
