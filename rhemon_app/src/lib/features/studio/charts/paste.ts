// SPDX-License-Identifier: AGPL-3.0-only

import type { ChartValue } from '#lib/features/documents/charts.ts';
import { MAX_CHART_CATEGORIES, MAX_CHART_SERIES } from '#lib/features/documents/limits.ts';
import {
	cleanChartLabel,
	extendChartData,
	isChartDataEmpty,
	setSeriesName,
	type ChartData
} from './chart-data.ts';
import { findDecimalSeparator, parseChartNumber, type DecimalSeparator } from './number-input.ts';
import { isNumberText, isWordText, type TextTable } from './tabular-text.ts';

export const CATEGORY_COLUMN = -1;
export const HEADER_ROW = -1;

const YEAR = /^(?:1\d|20|21)\d{2}$/u;

export interface CellPosition {
	row: number;
	column: number;
}

export interface PasteResult {
	data: ChartData;
	values: number;
	unreadable: number;
	cutRows: number;
	cutSeries: number;
}

interface PlacedTable {
	names: readonly string[];
	labels: readonly string[] | undefined;
	cells: TextTable;
	row: number;
	column: number;
}

function isYearSequence(cells: readonly string[]): boolean {
	if (cells.length < 2 || !cells.every((cell) => YEAR.test(cell))) return false;
	const years = cells.map(Number);
	const direction = Math.sign(years[1] - years[0]);
	return years.slice(1).every((year, index) => Math.sign(year - years[index]) === direction);
}

function hasHeader(table: TextTable, firstValueColumn: number): boolean {
	if (table.length < 2) return false;
	const heads = table[0].slice(firstValueColumn);
	if (firstValueColumn === 1 && heads.length > 0 && table[0][0] === '') return true;
	if (isYearSequence(heads)) return true;
	const body = table.slice(1).map((row) => row.slice(firstValueColumn));
	const named = heads.some(isWordText) && !heads.some(isNumberText);
	return named && body.some((row) => row.some(isNumberText));
}

function splitTable(table: TextTable, position: CellPosition): PlacedTable {
	const labeled = position.column === CATEGORY_COLUMN;
	const firstValueColumn = labeled ? 1 : 0;
	const headed =
		position.row === HEADER_ROW || (position.row === 0 && hasHeader(table, firstValueColumn));
	const body = headed ? table.slice(1) : table;
	return {
		names: headed ? table[0].slice(firstValueColumn) : [],
		labels: labeled ? body.map(([label]) => label) : undefined,
		cells: body.map((row) => row.slice(firstValueColumn)),
		row: Math.max(position.row, 0),
		column: labeled ? 0 : position.column
	};
}

function findTarget(data: ChartData, table: TextTable, position: CellPosition): CellPosition {
	if (!isChartDataEmpty(data)) return position;
	if (table[0].length > 1) return { row: 0, column: CATEGORY_COLUMN };
	const numeric = table.some(([cell]) => isNumberText(cell));
	return numeric ? position : { row: 0, column: CATEGORY_COLUMN };
}

function chooseSeparator(cells: TextTable, fallback: DecimalSeparator): DecimalSeparator {
	const found = cells.flatMap((row) => row.filter(isNumberText).map(findDecimalSeparator));
	const commas = found.filter((separator) => separator === ',').length;
	const points = found.filter((separator) => separator === '.').length;
	if (commas === points) return fallback;
	return commas > points ? ',' : '.';
}

export function pasteTable(
	data: ChartData,
	table: TextTable,
	position: CellPosition,
	fallback: DecimalSeparator
): PasteResult {
	const placed = splitTable(table, findTarget(data, table, position));
	const { cells, row: firstRow, column: firstColumn } = placed;
	const separator = chooseSeparator(cells, fallback);
	const rows = firstRow + cells.length;
	const columns = firstColumn + (cells[0]?.length ?? placed.names.length);
	const extended = extendChartData(data, rows, columns);
	let values = 0;
	let unreadable = 0;

	function readCell(text: string): ChartValue {
		const parsed = parseChartNumber(text, separator);
		if (parsed.kind === 'invalid') {
			unreadable += 1;
			return null;
		}
		if (parsed.value !== null) values += 1;
		return parsed.value;
	}

	const filled: ChartData = {
		categories: extended.categories.map((category, row) => {
			const label = placed.labels?.[row - firstRow];
			return label === undefined ? category : cleanChartLabel(label);
		}),
		series: extended.series.map((series, column) => ({
			...series,
			values: series.values.map((value, row) => {
				const text = cells[row - firstRow]?.[column - firstColumn];
				return text === undefined ? value : readCell(text);
			})
		}))
	};
	const named = placed.names
		.slice(0, MAX_CHART_SERIES - firstColumn)
		.reduce<ChartData>(
			(result, name, index) => setSeriesName(result, firstColumn + index, name),
			filled
		);
	return {
		data: named,
		values,
		unreadable,
		cutRows: Math.max(rows - MAX_CHART_CATEGORIES, 0),
		cutSeries: Math.max(columns - MAX_CHART_SERIES, 0)
	};
}
