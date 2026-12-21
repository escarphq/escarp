// SPDX-License-Identifier: AGPL-3.0-only

import { parseChartNumber } from './number-input.ts';

export type TextTable = readonly (readonly string[])[];

const QUOTE = '"';
const DECIMAL_COMMA_LINE = /^\s*[+−–-]?\d[\d.]*,\d+\s*%?\s*$/u;

function parseDelimited(text: string, delimiter: string): string[][] {
	const rows: string[][] = [];
	let row: string[] = [];
	let cell = '';
	let quoted = false;

	function finishCell() {
		row.push(cell.trim());
		cell = '';
	}

	function finishRow() {
		finishCell();
		rows.push(row);
		row = [];
	}

	for (let index = 0; index < text.length; index += 1) {
		const character = text[index];
		if (quoted) {
			if (character !== QUOTE) cell += character;
			else if (text[index + 1] === QUOTE) {
				cell += QUOTE;
				index += 1;
			} else quoted = false;
		} else if (character === QUOTE && cell.trim() === '') {
			cell = '';
			quoted = true;
		} else if (character === delimiter) finishCell();
		else if (character === '\n') finishRow();
		else cell += character;
	}
	if (cell !== '' || row.length > 0) finishRow();
	return rows;
}

function findDelimiter(text: string): string {
	if (text.includes('\t')) return '\t';
	if (text.includes(';')) return ';';
	const lines = text.split('\n').filter((line) => line.trim() !== '');
	return lines.every((line) => DECIMAL_COMMA_LINE.test(line)) ? '\t' : ',';
}

export function readTextTable(text: string): TextTable {
	const normalized = text.replace(/^\uFEFF/u, '').replace(/\r\n?/gu, '\n');
	const rows = parseDelimited(normalized, findDelimiter(normalized));
	const last = rows.findLastIndex((row) => row.some((cell) => cell !== ''));
	const width = Math.max(...rows.map((row) => row.length), 0);
	return rows
		.slice(0, last + 1)
		.map((row) => Array.from({ length: width }, (_, column) => row[column] ?? ''));
}

export function isNumberText(text: string): boolean {
	const parsed = parseChartNumber(text, '.');
	return parsed.kind === 'value' && parsed.value !== null;
}

export function isWordText(text: string): boolean {
	return parseChartNumber(text, '.').kind === 'invalid';
}
