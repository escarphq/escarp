// SPDX-License-Identifier: AGPL-3.0-only

import type { DocumentNode } from '#lib/features/documents/types.ts';
import { hasOnlyFields, isCopyableContent } from './copyable-content.ts';

const COLUMN_FIELDS: ReadonlySet<string> = new Set(['width']);
const ROW_FIELDS: ReadonlySet<string> = new Set(['cells']);
const LINE_FIELDS: ReadonlySet<string> = new Set(['show', 'color', 'width']);
const CELL_FIELDS: ReadonlySet<string> = new Set([
	'id',
	'content',
	'colspan',
	'rowspan',
	'align',
	'valign',
	'fill'
]);

function isCopyableCell(cell: unknown): boolean {
	return hasOnlyFields(cell, CELL_FIELDS) && isCopyableContent((cell as DocumentNode).content);
}

function isCopyableRow(row: unknown): boolean {
	if (!hasOnlyFields(row, ROW_FIELDS)) return false;
	const { cells } = row as DocumentNode;
	return Array.isArray(cells) && cells.every(isCopyableCell);
}

export function isCopyableTable({ columns, rows, lines }: DocumentNode): boolean {
	return (
		Array.isArray(rows) &&
		rows.every(isCopyableRow) &&
		Array.isArray(columns) &&
		columns.every((column) => hasOnlyFields(column, COLUMN_FIELDS)) &&
		(lines === undefined || hasOnlyFields(lines, LINE_FIELDS))
	);
}
