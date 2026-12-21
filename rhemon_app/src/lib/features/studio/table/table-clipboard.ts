// SPDX-License-Identifier: AGPL-3.0-only

import { DOMParser as EditorParser, Slice } from 'prosemirror-model';
import { toPlainText } from '#lib/features/documents/content.ts';
import { MAX_TABLE_COLUMNS, MAX_TABLE_ROWS } from '#lib/features/documents/limits.ts';
import {
	resolveTableGrid,
	type CellArea,
	type PlacedCell
} from '#lib/features/documents/tables.ts';
import type { CellAlign, Inline, TableCell } from '#lib/features/documents/types.ts';
import { createClipboardSerializer } from '../text/clipboard.ts';
import { createHeadingDocument, IdRegistry, readInlines } from '../text/convert.ts';
import { parseSingleLineText, sanitizePastedSlice } from '../text/paste.ts';
import { headingSchema } from '../text/schema.ts';
import type { PastedCell, PastedTable } from './table-cells.ts';
import type { CreateId } from './table-model.ts';

interface ClipboardContext {
	createId: CreateId;
	identities: readonly string[];
}

const CELL_SEPARATOR = '\t';
const QUOTE = '"';
const ROW_BREAK = /\r\n?|\n/;
const BLOCK_ELEMENTS = 'br, p, div, li, h1, h2, h3, h4, h5, h6';
const IGNORED_ELEMENTS = 'script, style, template';
const ALIGNMENTS: Readonly<Record<string, CellAlign>> = {
	center: 'center',
	right: 'end',
	end: 'end'
};

function readContent(slice: Slice, { createId, identities }: ClipboardContext): Inline[] {
	const kept = sanitizePastedSlice(slice, { createId, identities, mode: 'clipboard' });
	const parent = headingSchema.nodes.doc.create(null, kept.content);
	return readInlines(parent, new IdRegistry(createId));
}

function trimContent(content: Inline[]): Inline[] {
	const isBlank = (inline: Inline | undefined) =>
		inline?.type === 'text' && (inline.text as string).trim() === '';
	let start = 0;
	let end = content.length;
	while (start < end && isBlank(content[start])) start += 1;
	while (end > start && isBlank(content[end - 1])) end -= 1;
	return content.slice(start, end).map((inline, index, { length }) => {
		if (inline.type !== 'text') return inline;
		const text = inline.text as string;
		const leading = index === 0 ? text.trimStart() : text;
		return { ...inline, text: index === length - 1 ? leading.trimEnd() : leading };
	});
}

function readElementContent(element: Element, context: ClipboardContext): Inline[] {
	const parser = EditorParser.fromSchema(headingSchema);
	return trimContent(readContent(new Slice(parser.parse(element).content, 0, 0), context));
}

function parseClipboardHtml(html: string): Document {
	const parsed = new DOMParser().parseFromString(html, 'text/html');
	for (const element of parsed.querySelectorAll(IGNORED_ELEMENTS)) element.remove();
	for (const element of parsed.querySelectorAll(BLOCK_ELEMENTS)) element.after(' ');
	return parsed;
}

function readAlign(cell: HTMLTableCellElement): CellAlign | undefined {
	return ALIGNMENTS[cell.style.textAlign || cell.align];
}

function readHtmlTable(table: HTMLTableElement, context: ClipboardContext): PastedTable {
	const elements = new Map<string, HTMLTableCellElement>();
	const rows = [...table.rows].slice(0, MAX_TABLE_ROWS + 1).map((row) => ({
		cells: [...row.cells].slice(0, MAX_TABLE_COLUMNS + 1).map((cell) => {
			const id = String(elements.size);
			elements.set(id, cell);
			return { id, colspan: cell.colSpan, rowspan: cell.rowSpan };
		})
	}));
	const columnCount = Math.max(
		...rows.map(({ cells }) => cells.reduce((count, { colspan }) => count + colspan, 0))
	);
	const columns = Array.from({ length: Math.min(columnCount, MAX_TABLE_COLUMNS + 1) }, () => ({}));
	const grid = resolveTableGrid({ type: 'table', columns, rows });
	const cells = grid.cells.map(({ cell, ...area }): PastedCell => {
		const element = elements.get(cell.id as string);
		const align = element && readAlign(element);
		return {
			...area,
			content: element ? readElementContent(element, context) : [],
			...(align === undefined ? {} : { align })
		};
	});
	return { rowCount: grid.rowCount, columnCount: grid.columnCount, cells };
}

export function splitSeparatedText(text: string): string[][] {
	const rows: string[][] = [[]];
	let field = '';
	let quoted = false;
	const finishField = () => {
		rows[rows.length - 1].push(field);
		field = '';
	};
	const normalized = text.replace(/\r\n?/g, '\n').replace(/\n$/, '');
	for (let index = 0; index < normalized.length; index += 1) {
		const character = normalized[index];
		if (quoted) {
			if (character !== QUOTE) field += character;
			else if (normalized[index + 1] === QUOTE) {
				field += QUOTE;
				index += 1;
			} else quoted = false;
		} else if (character === QUOTE && field === '' && closesQuote(normalized, index)) {
			quoted = true;
		} else if (character === CELL_SEPARATOR) finishField();
		else if (character === '\n') {
			finishField();
			rows.push([]);
		} else field += character;
	}
	finishField();
	return rows;
}

function closesQuote(text: string, start: number): boolean {
	let end = text.indexOf(QUOTE, start + 1);
	while (end !== -1 && text[end + 1] === QUOTE) end = text.indexOf(QUOTE, end + 2);
	return end !== -1 && [undefined, CELL_SEPARATOR, '\n'].includes(text[end + 1]);
}

function readTextTable(text: string, context: ClipboardContext): PastedTable {
	const rows = splitSeparatedText(text)
		.slice(0, MAX_TABLE_ROWS + 1)
		.map((fields) => fields.slice(0, MAX_TABLE_COLUMNS + 1));
	const columnCount = Math.max(...rows.map((fields) => fields.length));
	return {
		rowCount: rows.length,
		columnCount,
		cells: rows.flatMap((fields, row) =>
			Array.from({ length: columnCount }, (_, column) => ({
				row,
				column,
				rowspan: 1,
				colspan: 1,
				content: readContent(
					parseSingleLineText(headingSchema, (fields[column] ?? '').trim()),
					context
				)
			}))
		)
	};
}

export function readCopiedTable(
	data: DataTransfer,
	context: ClipboardContext
): PastedTable | undefined {
	const html = data.getData('text/html');
	const table = html === '' ? null : parseClipboardHtml(html).querySelector('table');
	if (table && table.rows.length > 0) return readHtmlTable(table, context);
	const text = data.getData('text/plain');
	return text.includes(CELL_SEPARATOR) ? readTextTable(text, context) : undefined;
}

export function readCopiedCells(
	data: DataTransfer,
	context: ClipboardContext
): PastedTable | undefined {
	const table = readCopiedTable(data, context);
	if (table) return table;
	const text = data.getData('text/plain');
	const html = data.getData('text/html');
	if (html !== '' && !ROW_BREAK.test(text.trim())) {
		const content = readElementContent(parseClipboardHtml(html).body, context);
		return {
			rowCount: 1,
			columnCount: 1,
			cells: [{ row: 0, column: 0, rowspan: 1, colspan: 1, content }]
		};
	}
	return text === '' ? undefined : readTextTable(text, context);
}

function serializeCell(
	{ cell, rowspan, colspan }: PlacedCell<TableCell>,
	identities: readonly string[]
): HTMLTableCellElement {
	const element = document.createElement('td');
	const content = createHeadingDocument(headingSchema, cell.content, () => '').content;
	const serializer = createClipboardSerializer(headingSchema, () => identities);
	element.append(serializer.serializeFragment(content, { document }));
	if (rowspan > 1) element.rowSpan = rowspan;
	if (colspan > 1) element.colSpan = colspan;
	if (cell.align) element.style.textAlign = cell.align;
	return element;
}

export function writeCopiedCells(
	data: DataTransfer,
	cells: readonly PlacedCell<TableCell>[],
	area: CellArea,
	identities: readonly string[]
) {
	const table = document.createElement('table');
	const lines = Array.from({ length: area.rowspan }, (_, index) => {
		const row = table.insertRow();
		const fields = Array.from({ length: area.colspan }, () => '');
		for (const placed of cells) {
			if (placed.row !== area.row + index) continue;
			row.append(serializeCell(placed, identities));
			fields[placed.column - area.column] = toPlainText(placed.cell.content);
		}
		return fields.join(CELL_SEPARATOR);
	});
	data.setData('text/html', table.outerHTML);
	data.setData('text/plain', lines.join('\n'));
}
