// SPDX-License-Identifier: AGPL-3.0-only

import type { Component } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page, userEvent } from 'vitest/browser';
import { toPlainText } from '#lib/features/documents/content.ts';
import { generateUuidV7 } from '#lib/features/documents/ids.ts';
import type { TableNode } from '#lib/features/documents/types.ts';
import { closePage, openPage, query, signInTestAccount } from '#lib/testing/page-harness.ts';
import { FakeDraftServer, FakeLeases, FakeLocalDrafts } from '../drafts/fake-services.ts';
import { createNewDocument } from '../drafts/new-document.ts';
import { openDocument } from '../drafts/open-document.ts';
import { setStudioSession, StudioSession } from '../session/studio-session.svelte.ts';
import StudioShell from '../shell/StudioShell.svelte';
import { readColumnShares } from './table-widths.ts';

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

interface Position {
	x: number;
	y: number;
}

const WINDOW_WIDTH = 1440;

let session: StudioSession;

async function openShell() {
	const server = new FakeDraftServer();
	const services = {
		api: server,
		profileDocuments: server.profileDocuments,
		local: new FakeLocalDrafts(),
		lease: new FakeLeases().open(),
		writer: 'writer',
		createDocument: () => createNewDocument(generateUuidV7, 'article')
	};
	const result = await openDocument({ kind: 'new', id: 'new-1' }, services, false);
	if (result.kind !== 'ready') throw new Error(`Opening ended with ${result.kind}`);
	const ShellInStudio: Component = (internals) => {
		session = new StudioSession({
			opening: result.opening,
			services,
			onBound: () => undefined,
			onSignedIn: () => undefined,
			reopen: () => undefined,
			reloadAfterRedaction: () => undefined
		});
		setStudioSession(session);
		return StudioShell(internals, {});
	};
	await openPage(WINDOW_WIDTH, ShellInStudio, {});
}

function readTable(document = session.document): TableNode {
	const node = Object.values(document.nodes).find(({ type }) => type === 'table');
	if (!node) throw new Error('The document has no table');
	return node as TableNode;
}

function readTexts(document = session.document): string[][] {
	return readTable(document).rows.map(({ cells }) =>
		cells.map(({ content }) => toPlainText(content))
	);
}

function findCell(row: number, column: number): HTMLElement {
	const { id } = readTable().rows[row].cells[column];
	return query(`.stage [data-cell-id="${id}"]`);
}

async function insertTable() {
	session.panels.leftTab = 'insert';
	await page.getByRole('button', { name: /^Table/ }).click();
	await expect.element(page.getByRole('textbox', { name: 'Cell text' })).toHaveFocus();
}

function centerOf(row: number, column: number): Position {
	const cell = findCell(row, column).getBoundingClientRect();
	const cells = query('[data-table-editor] .cells').getBoundingClientRect();
	return { x: cell.x + cell.width / 2 - cells.x, y: cell.y + cell.height / 2 - cells.y };
}

async function dragCells(
	sourcePosition: Position,
	targetPosition: Position,
	source: Element = query('[data-table-editor] .cells')
) {
	const cells = query('[data-table-editor] .cells');
	await userEvent.dragAndDrop(source, cells, { sourcePosition, targetPosition });
}

function paste(content: Record<string, string>) {
	const clipboardData = new DataTransfer();
	for (const [type, value] of Object.entries(content)) clipboardData.setData(type, value);
	const event = new ClipboardEvent('paste', { clipboardData, bubbles: true, cancelable: true });
	document.activeElement?.dispatchEvent(event);
}

beforeEach(async () => {
	localStorage.clear();
	signInTestAccount();
	await openShell();
	await insertTable();
});

afterEach(async () => {
	await closePage();
	localStorage.clear();
});

describe('table editing', () => {
	it('writes while moving through the cells and adds a row at the end', async () => {
		await userEvent.keyboard('Name{Tab}Height{Tab}Year{Tab}A{Tab}B{Tab}C{Tab}D{Tab}E{Tab}F');
		expect(readTexts()[2]).toEqual(['D', 'E', '']);
		expect(readTexts(session.readCurrentDocument())[2]).toEqual(['D', 'E', 'F']);

		await userEvent.keyboard('{Tab}G');
		expect(readTexts(session.readCurrentDocument())).toEqual([
			['Name', 'Height', 'Year'],
			['A', 'B', 'C'],
			['D', 'E', 'F'],
			['G', '', '']
		]);
		await userEvent.keyboard('{Escape}');
		await userEvent.keyboard('{Escape}');
		expect(session.tableEditor).toBeUndefined();
		expect(readTexts()[3]).toEqual(['G', '', '']);
		await expect.element(page.getByRole('application', { name: 'Canvas' })).toHaveFocus();
	});

	it('selects a range by dragging, clears it and brings it back', async () => {
		await userEvent.keyboard('Name{Tab}Height{Tab}Year{Tab}A{Tab}B{Tab}C{Tab}D{Tab}E{Tab}F');
		await dragCells(centerOf(1, 1), centerOf(2, 2));
		expect(session.tableEditor?.range).toEqual({ row: 1, column: 1, rowspan: 2, colspan: 2 });

		await userEvent.keyboard('{Delete}');
		expect(readTexts().slice(1)).toEqual([
			['A', '', ''],
			['D', '', '']
		]);
		await userEvent.keyboard('{Control>}z{/Control}');
		expect(readTexts()[2]).toEqual(['D', 'E', 'F']);

		await userEvent.keyboard('{Shift>}{ArrowUp}{/Shift}');
		expect(session.tableEditor?.range).toEqual({ row: 1, column: 1, rowspan: 1, colspan: 2 });
		await page.getByRole('button', { name: 'Merge cells' }).click();
		expect(readTexts()[1]).toEqual(['A', 'B C']);
		await userEvent.keyboard('new');
		expect(readTexts(session.readCurrentDocument())[1]).toEqual(['A', 'new']);
	});

	it('pastes spreadsheet cells without unsafe content', async () => {
		await userEvent.click(findCell(0, 0), { position: { x: 2, y: 2 } });
		await expect.element(page.getByRole('textbox', { name: 'Cell text' })).toHaveFocus();
		await userEvent.keyboard('{Escape}{ArrowDown}');
		paste({
			'text/plain': 'ignored',
			'text/html': `<meta><style>td { color: red }</style><table><tbody>
				<tr><td><b>Bold</b></td><td><a href="javascript:alert(1)">Bad</a></td></tr>
				<tr><td colspan="2" align="right"><a href="https://example.org/">Good</a><img src="x" onerror="alert(1)"></td></tr>
			</tbody></table>`
		});
		const { rows } = readTable();
		expect(rows[1].cells.map(({ content }) => content)).toEqual([
			[{ type: 'text', text: 'Bold', marks: [{ type: 'strong' }] }],
			[{ type: 'text', text: 'Bad' }],
			[]
		]);
		expect(rows[2].cells).toHaveLength(2);
		expect(rows[2].cells[0]).toMatchObject({
			colspan: 2,
			align: 'end',
			content: [
				{ type: 'text', text: 'Good', marks: [{ type: 'link', href: 'https://example.org/' }] }
			]
		});

		await userEvent.click(query('[data-table-editor] .cells'), { position: centerOf(0, 2) });
		paste({ 'text/plain': '1\t2\n3\t4' });
		expect(readTexts()[0]).toEqual(['', '', '1', '2']);
		expect(readTable().columns).toHaveLength(4);
	});

	it('changes column widths by dragging a border', async () => {
		await dragCells({ x: 4, y: 10 }, centerOf(1, 1), query('[data-table-editor] .border'));
		const [first, second, third] = readColumnShares(readTable());
		expect(first).toBeCloseTo(50, 0);
		expect(second).toBeCloseTo(100 / 6, 0);
		expect(third).toBeCloseTo(100 / 3, 0);
	});

	it('moves a row by dragging its handle and undoes it from inside a cell', async () => {
		await userEvent.keyboard('Name{Tab}{Tab}{Tab}A{Tab}{Tab}{Tab}B{Escape}');
		const handle = page.getByRole('button', { name: 'Select row 2', exact: true });
		const lastRow = centerOf(2, 0);
		await dragCells({ x: 4, y: 4 }, { ...lastRow, y: lastRow.y + 4 }, handle.element());
		expect(readTexts().map(([first]) => first)).toEqual(['Name', 'B', 'A']);

		await userEvent.keyboard('{Enter}{Control>}z{/Control}');
		expect(readTexts().map(([first]) => first)).toEqual(['Name', 'A', 'B']);
	});
});
