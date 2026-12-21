// SPDX-License-Identifier: AGPL-3.0-only

import type { Component } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page, userEvent } from 'vitest/browser';
import type { ArticleDocument, NodeId } from '#lib/features/documents/types.ts';
import { closePage, openPage, signInTestAccount } from '#lib/testing/page-harness.ts';
import { FakeDraftServer, FakeLeases, FakeLocalDrafts } from '../drafts/fake-services.ts';
import { openDocument } from '../drafts/open-document.ts';
import { createMedia, FakeMediaServer } from '../media/fake-media.ts';
import { setStudioSession, StudioSession } from '../session/studio-session.svelte.ts';
import StudioShell from '../shell/StudioShell.svelte';
import { findByType, findProblems, FIXTURES } from './clipboard-fixtures.ts';
import { CLIPBOARD_TYPE } from './clipboard-format.ts';

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

const WINDOW_WIDTH = 1400;
const { lakeBaikal, platonicSolids } = FIXTURES;

const canvas = page.getByRole('application', { name: 'Canvas' });
const editMenu = page.getByRole('menuitem', { name: 'Edit', exact: true });

let session: StudioSession;
let mediaServer: FakeMediaServer;

async function openShell(document: ArticleDocument) {
	const server = new FakeDraftServer();
	const services = {
		api: server,
		profileDocuments: server.profileDocuments,
		local: new FakeLocalDrafts(),
		lease: new FakeLeases().open(),
		writer: 'writer',
		createDocument: () => structuredClone(document)
	};
	const result = await openDocument({ kind: 'new', id: 'new-1' }, services, false);
	if (result.kind !== 'ready') throw new Error(`Opening ended with ${result.kind}`);
	const ShellInStudio: Component = (internals) => {
		session = new StudioSession({
			opening: result.opening,
			services,
			mediaApi: mediaServer,
			onBound: () => undefined,
			onSignedIn: () => undefined,
			reopen: () => undefined,
			reloadAfterRedaction: () => undefined
		});
		setStudioSession(session);
		return StudioShell(internals, {});
	};
	await openPage(WINDOW_WIDTH, ShellInStudio, {});
	await vi.waitFor(() => expect(session.editor.boxes.size).toBeGreaterThan(1));
}

async function select(...ids: NodeId[]) {
	session.editor.selection.replace(ids);
	(canvas.element() as HTMLElement).focus();
	await vi.waitFor(() => expect(session.editor.selectedIds).toHaveLength(ids.length));
}

async function press(key: 'c' | 'x' | 'v' | 'z' | 'a') {
	await userEvent.keyboard(`{Control>}${key}{/Control}`);
}

async function openEditMenu(entry: string) {
	(editMenu.element() as HTMLElement).focus();
	await userEvent.keyboard('{ArrowDown}');
	return page.getByRole('menu', { name: 'Edit' }).getByText(entry, { exact: true });
}

async function runFromEditMenu(entry: string) {
	await (await openEditMenu(entry)).click();
}

function countNodes(): number {
	return Object.keys(session.document.nodes).length;
}

function pastePayload(payload: string) {
	const clipboardData = new DataTransfer();
	clipboardData.setData(CLIPBOARD_TYPE, payload);
	canvas
		.element()
		.dispatchEvent(new ClipboardEvent('paste', { clipboardData, bubbles: true, cancelable: true }));
}

beforeEach(async () => {
	localStorage.clear();
	signInTestAccount();
	mediaServer = new FakeMediaServer();
	await openShell(platonicSolids);
});

afterEach(async () => {
	await closePage();
	localStorage.clear();
});

describe('shortcuts on the canvas', () => {
	it('copies and pastes the selected elements in one undo step', async () => {
		const before = session.document;
		const ids = [findByType(before, 'table'), findByType(before, 'chart')];
		await select(...ids);

		await press('c');
		expect(session.document).toBe(before);
		await press('v');

		const pasted = session.editor.selectedIds;
		expect(pasted.map((id) => session.document.nodes[id].type).sort()).toEqual(['chart', 'table']);
		expect(pasted.some((id) => ids.includes(id))).toBe(false);
		expect(findProblems(session.document)).toEqual([]);

		await press('z');
		expect(session.document.nodes).toEqual(before.nodes);
	});

	it('cuts in one undo step and pastes back in the same place', async () => {
		const before = session.document;
		const chart = findByType(before, 'chart');
		await select(chart);

		await press('x');
		expect(session.document.nodes).not.toHaveProperty(chart);
		await press('v');

		const [pasted] = session.editor.selectedIds;
		const { x, y, width, height } = session.editor.frameOf(pasted)!;
		expect(before.nodes[chart].frames).toMatchObject({ wide: { x, y, width, height } });
		await press('z');
		await press('z');
		expect(session.document.nodes).toEqual(before.nodes);
	});

	it('explains why a heading cannot be cut', async () => {
		const before = session.document;
		await select(findByType(before, 'heading'));

		await press('x');

		expect(session.document).toBe(before);
		await expect.element(page.getByText(/^Heading cannot be cut/)).toBeVisible();
	});

	it('works while a button or a layer has the focus', async () => {
		const formula = findByType(session.document, 'formula');
		const before = countNodes();
		await select(formula);
		(page.getByRole('button', { name: 'Zoom in' }).element() as HTMLElement).focus();
		await press('c');
		const layer = page.getByRole('treeitem', { selected: true }).first();
		(layer.element() as HTMLElement).focus();
		await press('v');

		expect(countNodes()).toBe(before + 1);
	});

	it('refuses foreign data without changing the document', async () => {
		const before = session.document;

		pastePayload('{"format":"rhemon-elements","version":1,"nodes":{"a":{"type":"script"}}}');

		await expect.element(page.getByText(/cannot be pasted/)).toBeVisible();
		expect(session.document).toBe(before);
	});
});

describe('shortcuts while typing', () => {
	it('keep their meaning in a text on the canvas', async () => {
		const text = findByType(session.document, 'text');
		const before = countNodes();
		await select(findByType(session.document, 'chart'));
		await press('c');

		session.startTextEdit(text);
		const textbox = page.getByRole('textbox', { name: 'Text', exact: true });
		await expect.element(textbox).toHaveFocus();
		await press('a');
		await press('x');
		await expect.element(textbox).toHaveTextContent('');
		await press('v');

		await vi.waitFor(() => expect(textbox.element().textContent).not.toBe(''));
		expect(countNodes()).toBe(before);
	});

	it('keep their meaning in a table cell', async () => {
		const table = findByType(session.document, 'table');
		const before = countNodes();
		await select(table);
		await press('c');
		session.startTableEdit(table);
		await expect.element(page.getByRole('textbox', { name: 'Cell text' })).toHaveFocus();
		await userEvent.keyboard('{Escape}');
		await vi.waitFor(() =>
			expect(document.activeElement?.closest('[data-table-editor]')).toBeTruthy()
		);
		await press('v');
		await press('c');
		await press('v');

		expect(session.tableEditor).toBeDefined();
		expect(countNodes()).toBe(before);
	});

	it('keep their meaning in an input field and paste readable text there', async () => {
		const chart = findByType(session.document, 'chart');
		const before = countNodes();
		await select(chart);
		await press('c');
		const field = page.getByRole('textbox', { name: 'X position' });
		await field.click();
		await press('a');
		await press('v');

		await vi.waitFor(() =>
			expect((field.element() as HTMLInputElement).value).toContain(
				session.document.nodes[chart].title as string
			)
		);
		expect(countNodes()).toBe(before);
	});
});

describe('another article', () => {
	it('takes over elements, sources and only the images the account can use', async () => {
		const { nodes } = platonicSolids;
		const figure = findByType(platonicSolids, 'figure');
		const table = findByType(platonicSolids, 'table');
		await select(table, figure);
		await press('c');
		await closePage();
		signInTestAccount();
		await openShell(lakeBaikal);
		await select(findByType(lakeBaikal, 'text'));

		await press('v');
		await expect.element(page.getByText(/^Images that you cannot use were left out/)).toBeVisible();
		expect(session.editor.selectedIds).toHaveLength(1);
		expect(session.document.nodes[session.editor.selectedIds[0]].type).toBe('table');
		expect(findProblems(session.document)).toEqual([]);

		const media = nodes[figure].media as string;
		mediaServer.add({ ...createMedia(1), id: media });
		await press('v');
		await vi.waitFor(() => expect(session.editor.selectedIds).toHaveLength(2));
		expect(Object.values(session.document.nodes).some((node) => node.media === media)).toBe(true);
	});
});

describe('menus', () => {
	it('copy and paste without asking for the clipboard', async () => {
		const before = countNodes();
		const paste = await openEditMenu('Paste');
		expect(paste.element().closest('[aria-disabled="true"]')).not.toBeNull();
		await userEvent.keyboard('{Escape}');

		await select(findByType(session.document, 'formula'));
		await runFromEditMenu('Copy');
		await runFromEditMenu('Paste');
		expect(countNodes()).toBe(before + 1);

		await press('v');
		expect(countNodes()).toBe(before + 2);
	});
});
