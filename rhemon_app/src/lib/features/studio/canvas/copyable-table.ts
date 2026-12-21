// SPDX-License-Identifier: AGPL-3.0-only

import { MAX_TABLE_COLUMNS, MAX_TABLE_ROWS } from '#lib/features/documents/limits.ts';
import {
	MAX_COLUMN_WEIGHT,
	MAX_TABLE_LINE_WIDTH,
	MIN_COLUMN_WEIGHT,
	resolveTableGrid
} from '#lib/features/documents/tables.ts';
import type { DocumentNode, TableNode } from '#lib/features/documents/types.ts';
import { isCopyableContent } from './copyable-content.ts';
import {
	createChoiceRule,
	createIntegerRule,
	createListRule,
	createNumberRule,
	createPositiveRule,
	createRecordRule,
	isColor,
	isElementId,
	type FieldRules
} from './value-rules.ts';

const isCell = createRecordRule(
	{ id: isElementId, content: isCopyableContent },
	{
		colspan: createIntegerRule(1, MAX_TABLE_COLUMNS),
		rowspan: createIntegerRule(1, MAX_TABLE_ROWS),
		align: createChoiceRule('start', 'center', 'end'),
		valign: createChoiceRule('top', 'middle', 'bottom'),
		fill: isColor
	}
);

export const TABLE_FIELDS: FieldRules = {
	columns: createListRule(
		createRecordRule(
			{},
			{ width: createNumberRule({ min: MIN_COLUMN_WEIGHT, max: MAX_COLUMN_WEIGHT }) }
		),
		1,
		MAX_TABLE_COLUMNS
	),
	rows: createListRule(
		createRecordRule({ cells: createListRule(isCell, 0, MAX_TABLE_COLUMNS) }),
		1,
		MAX_TABLE_ROWS
	)
};

export const OPTIONAL_TABLE_FIELDS: FieldRules = {
	headerRows: createIntegerRule(0, MAX_TABLE_ROWS),
	headerColumns: createIntegerRule(0, MAX_TABLE_COLUMNS),
	lines: createRecordRule(
		{ show: createChoiceRule('all', 'rows', 'outline', 'none') },
		{ color: isColor, width: createPositiveRule(MAX_TABLE_LINE_WIDTH) }
	)
};

export function isConsistentTable(node: DocumentNode): boolean {
	const { columns, rows, headerRows = 0, headerColumns = 0 } = node as TableNode;
	if (headerRows > rows.length || headerColumns > columns.length) return false;
	const { cells, columnCount } = resolveTableGrid(node);
	const covered = cells.reduce((area, { rowspan, colspan }) => area + rowspan * colspan, 0);
	return (
		columnCount === columns.length &&
		covered === columns.length * rows.length &&
		cells.every(
			({ cell, rowspan, colspan }) =>
				(cell.rowspan ?? 1) === rowspan && (cell.colspan ?? 1) === colspan
		)
	);
}
