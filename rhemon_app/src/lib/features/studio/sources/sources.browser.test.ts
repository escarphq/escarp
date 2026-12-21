// SPDX-License-Identifier: AGPL-3.0-only

import type { Component } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page, userEvent } from 'vitest/browser';
import { findCitableSource } from '#lib/features/documents/citations.ts';
import { generateUuidV7 } from '#lib/features/documents/ids.ts';
import type { ArticleDocument, NodeId, TableNode } from '#lib/features/documents/types.ts';
import { closePage, openPage, signInTestAccount } from '#lib/testing/page-harness.ts';
import { FakeDraftServer, FakeLeases, FakeLocalDrafts } from '../drafts/fake-services.ts';
import { createNewDocument } from '../drafts/new-document.ts';
import { openDocument } from '../drafts/open-document.ts';
import { setStudioSession, StudioSession } from '../session/studio-session.svelte.ts';
import StudioShell from '../shell/StudioShell.svelte';

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

const WINDOW_WIDTH = 1400;
const SOURCE_TITLE = 'Igneous Rocks';

const citationDialog = page.getByRole('dialog', { name: 'Cite a source' });
const headingText = page.getByRole('textbox', { name: 'Heading text' });

let session: StudioSession;
let server: FakeDraftServer;

async function openShell() {
	server = new FakeDraftServer();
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

function readTitleHeading(): NodeId {
	const heading = session.titleHeadingId;
	if (heading === undefined) throw new Error('The new article has no title heading');
	return heading;
}

function readHeadingContent(document: ArticleDocument = session.document): unknown {
	return document.nodes[readTitleHeading()].content;
}

function readCellContent(): unknown {
	const table = Object.values(session.document.nodes).find(({ type }) => type === 'table');
	if (table?.type !== 'table') throw new Error('The document has no table');
	return (table as TableNode).rows[0].cells[0].content;
}

beforeEach(async () => {
	localStorage.clear();
	signInTestAccount();
	await openShell();
});

afterEach(async () => {
	await closePage();
	localStorage.clear();
});

describe('sources in Studio', () => {
	it('cites a new source while writing, saves it and undoes it step by step', async () => {
		session.startTextEdit(readTitleHeading());
		await expect.element(headingText).toHaveFocus();
		await userEvent.keyboard('Granite');
		await userEvent.keyboard('{Alt>}{Shift>}c{/Shift}{/Alt}');
		await expect.element(citationDialog).toBeVisible();
		await citationDialog.getByRole('textbox', { name: 'Title' }).fill(SOURCE_TITLE);
		await citationDialog.getByRole('button', { name: 'Insert citation' }).click();
		await expect.element(citationDialog).not.toBeInTheDocument();
		await expect.element(headingText).toHaveFocus();
		await userEvent.keyboard('{Enter}');
		expect(session.editor.textEdit).toBeUndefined();

		const [sourceId] = Object.keys(session.document.sources);
		expect(findCitableSource(session.document, sourceId)?.csl.title).toBe(SOURCE_TITLE);
		expect(readHeadingContent()).toEqual([
			{ type: 'text', text: 'Granite' },
			{ type: 'citation', id: expect.any(String) as string, sources: [sourceId] }
		]);
		await expect
			.element(page.getByRole('region', { name: 'References' }).getByText(SOURCE_TITLE))
			.toBeVisible();

		await session.sync.flush();
		expect(server.only().document.sources).toEqual(session.document.sources);

		session.editor.store.undo();
		expect(readHeadingContent()).toEqual([]);
		expect(Object.keys(session.document.sources)).toEqual([sourceId]);
		session.editor.store.undo();
		expect(session.document.sources).toEqual({});
	});

	it('cites in a table cell, shows where and removes the source with its citations', async () => {
		session.panels.leftTab = 'insert';
		await page.getByRole('button', { name: /^Table/ }).click();
		const cell = page.getByRole('textbox', { name: 'Cell text' });
		await expect.element(cell).toHaveFocus();
		await userEvent.keyboard('Quartz');
		await page.getByRole('button', { name: /^Cite source/ }).click();
		await citationDialog.getByRole('textbox', { name: 'Title' }).fill(SOURCE_TITLE);
		await citationDialog.getByRole('button', { name: 'Insert citation' }).click();
		await expect.element(cell).toHaveFocus();

		await userEvent.keyboard('{ArrowLeft}{Enter}');
		const editDialog = page.getByRole('dialog', { name: 'Edit citation' });
		await editDialog.getByRole('textbox', { name: 'Place in the source' }).fill('p. 4');
		await editDialog.getByRole('button', { name: 'Update citation' }).click();
		await expect.element(cell).toHaveFocus();
		await userEvent.keyboard('{Escape}{Escape}');
		const [sourceId] = Object.keys(session.document.sources);
		expect(readCellContent()).toEqual([
			{ type: 'text', text: 'Quartz' },
			{ type: 'citation', id: expect.any(String) as string, sources: [sourceId], locator: 'p. 4' }
		]);

		session.panels.leftTab = 'assets';
		const row = page
			.getByRole('tabpanel', { name: 'Assets' })
			.getByRole('listitem')
			.filter({ hasText: SOURCE_TITLE });
		await row.getByText(SOURCE_TITLE).click();
		await expect.element(row.getByText('Cited once in:')).toBeVisible();
		await row.getByRole('button', { name: `Remove source: ${SOURCE_TITLE}` }).click();
		const confirm = page.getByRole('dialog', { name: 'Remove this source?' });
		await expect.element(confirm.getByText(/cites this source once/)).toBeVisible();
		await confirm.getByRole('button', { name: 'Remove source' }).click();

		expect(session.document.sources).toEqual({});
		expect(readCellContent()).toEqual([{ type: 'text', text: 'Quartz' }]);
		await expect.element(page.getByText('No sources yet.')).toBeVisible();

		session.editor.store.undo();
		expect(Object.keys(session.document.sources)).toEqual([sourceId]);
		expect(readCellContent()).toHaveLength(2);
	});
});
