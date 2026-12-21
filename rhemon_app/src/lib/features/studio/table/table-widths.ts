// SPDX-License-Identifier: AGPL-3.0-only

import { MAX_COLUMN_WEIGHT, resolveColumnShares } from '#lib/features/documents/tables.ts';
import type { TableNode } from '#lib/features/documents/types.ts';
import { omitFields, readTableModel } from './table-model.ts';

const FULL_SHARE = 100;
const MIN_COLUMN_SHARE = 1;

export function readColumnShares(node: TableNode): number[] {
	return resolveColumnShares(node.columns, readTableModel(node).columns.length);
}

function writeColumnShares(node: TableNode, shares: readonly number[]): TableNode {
	const { columns } = readTableModel(node);
	return {
		...node,
		columns: columns.map((column, index) => ({
			...column,
			width: Math.max(Math.round((shares[index] / FULL_SHARE) * MAX_COLUMN_WEIGHT), 1)
		}))
	};
}

export function moveColumnBorder(node: TableNode, border: number, change: number): TableNode {
	const shares = readColumnShares(node);
	const before = shares[border - 1];
	const after = shares[border];
	const smallest = Math.min(MIN_COLUMN_SHARE, before, after);
	const limited = Math.min(Math.max(change, smallest - before), after - smallest);
	return writeColumnShares(
		node,
		shares.with(border - 1, before + limited).with(border, after - limited)
	);
}

export function setColumnShare(node: TableNode, column: number, share: number): TableNode {
	const shares = readColumnShares(node);
	const others = shares.length - 1;
	if (others === 0) return node;
	const wanted = Math.min(share, FULL_SHARE - others * MIN_COLUMN_SHARE);
	const scale = (FULL_SHARE - wanted) / (FULL_SHARE - shares[column]);
	return writeColumnShares(
		node,
		shares.map((value, index) => (index === column ? wanted : value * scale))
	);
}

export function distributeColumns(node: TableNode, column: number, count: number): TableNode {
	const { columns } = readTableModel(node);
	if (count === columns.length) {
		return { ...node, columns: columns.map((entry) => omitFields(entry, ['width'])) };
	}
	const shares = readColumnShares(node);
	const total = shares.slice(column, column + count).reduce((sum, share) => sum + share, 0);
	return writeColumnShares(
		node,
		shares.map((share, index) =>
			index >= column && index < column + count ? total / count : share
		)
	);
}
