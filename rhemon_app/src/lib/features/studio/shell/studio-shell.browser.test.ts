// SPDX-License-Identifier: AGPL-3.0-only

import type { Component } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page, userEvent } from 'vitest/browser';
import { closePage, openPage, signInTestAccount } from '#lib/testing/page-harness.ts';
import { generateUuidV7 } from '#lib/features/documents/ids.ts';
import { insertShape } from '../canvas/actions.ts';
import { FakeDraftServer, FakeLeases, FakeLocalDrafts } from '../drafts/fake-services.ts';
import { createNewDocument } from '../drafts/new-document.ts';
import { openDocument } from '../drafts/open-document.ts';
import { setStudioSession, StudioSession } from '../session/studio-session.svelte.ts';
import StudioShell from './StudioShell.svelte';

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

const WINDOW_WIDTH = 1400;

const canvas = page.getByRole('application', { name: 'Canvas' });
const fileMenu = page.getByRole('menuitem', { name: 'File', exact: true });
const editMenu = page.getByRole('menuitem', { name: 'Edit', exact: true });
const viewMenu = page.getByRole('menuitem', { name: 'View', exact: true });

let session: StudioSession;

async function openShell(redactionReloaded = false) {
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
			reloadAfterRedaction: () => undefined,
			redactionReloaded
		});
		setStudioSession(session);
		return StudioShell(internals, {});
	};
	await openPage(WINDOW_WIDTH, ShellInStudio, {});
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

describe('reload after a redaction', () => {
	it('explains why unsaved changes are gone until it is dismissed', async () => {
		await closePage();
		signInTestAccount();
		await openShell(true);
		const notice = page.getByRole('dialog', { name: 'Content removed' });
		await expect.element(notice.getByText(/Studio opened the current version/)).toBeVisible();
		await notice.getByRole('button', { name: 'Close' }).click();
		await expect.element(notice).not.toBeInTheDocument();
	});
});

describe('menu bar', () => {
	it('moves between menus with the arrow keys and has a single tab stop', async () => {
		(fileMenu.element() as HTMLElement).focus();
		await userEvent.keyboard('{ArrowRight}');
		await expect.element(editMenu).toHaveFocus();
		await userEvent.keyboard('{End}');
		await expect.element(page.getByRole('menuitem', { name: 'Help', exact: true })).toHaveFocus();
		await userEvent.keyboard('{ArrowRight}');
		await expect.element(fileMenu).toHaveFocus();
		await expect.element(fileMenu).toHaveAttribute('tabindex', '0');
		await expect.element(editMenu).toHaveAttribute('tabindex', '-1');
	});

	it('navigates inside a menu and returns to the menu button on Escape', async () => {
		(fileMenu.element() as HTMLElement).focus();
		await userEvent.keyboard('{ArrowDown}');
		const menu = page.getByRole('menu', { name: 'File' });
		await expect.element(menu.getByRole('menuitem').first()).toHaveFocus();
		await userEvent.keyboard('{End}');
		await expect.element(menu.getByRole('menuitem', { name: 'Exit Studio' })).toHaveFocus();
		await userEvent.keyboard('{ArrowRight}');
		await expect.element(page.getByRole('menu', { name: 'Edit' })).toBeVisible();
		await userEvent.keyboard('{Escape}');
		await expect.element(page.getByRole('menu')).not.toBeInTheDocument();
		await expect.element(editMenu).toHaveFocus();
	});
});

describe('single-key shortcuts', () => {
	it('can be switched off in the View menu and stay off', async () => {
		await userEvent.keyboard('r');
		expect(session.tool).toBe('rectangle');
		await userEvent.keyboard('{Escape}');
		expect(session.tool).toBe('select');

		(viewMenu.element() as HTMLElement).focus();
		await userEvent.keyboard('{ArrowDown}{End}');
		await expect
			.element(page.getByRole('menuitemcheckbox', { name: 'Single-key shortcuts' }))
			.toHaveFocus();
		await userEvent.keyboard('{Enter}');
		expect(session.singleKeyShortcuts).toBe(false);
		expect(localStorage.getItem('rhemon-studio-single-key-shortcuts')).toBe('off');

		await userEvent.keyboard('r');
		expect(session.tool).toBe('select');
		await userEvent.keyboard('{Alt>}1{/Alt}');
		expect(session.panels.leftTab).toBe('layers');
	});
});

describe('focus', () => {
	it('moves to the canvas after the focused layer is deleted', async () => {
		insertShape(session.editor, 'rectangle');
		const row = page.getByRole('treeitem', { name: /Rectangle/ });
		await row.click();
		await expect.element(row).toHaveFocus();
		await userEvent.keyboard('{Delete}');
		await expect.element(page.getByRole('treeitem', { name: /Rectangle/ })).not.toBeInTheDocument();
		await expect.element(canvas).toHaveFocus();
	});

	it('returns to the canvas when Escape finishes a text edit', async () => {
		const heading = session.titleHeadingId;
		if (heading === undefined) throw new Error('The new article has no title heading');
		session.startTextEdit(heading);
		const editor = page.getByRole('textbox', { name: 'Heading text' });
		await expect.element(editor).toHaveFocus();
		await userEvent.keyboard('{Escape}');
		expect(session.editor.textEdit).toBeUndefined();
		await expect.element(canvas).toHaveFocus();
	});
});

describe('announcements', () => {
	it('announces tool hints in a polite status region', async () => {
		await userEvent.keyboard('h');
		await expect
			.element(page.getByRole('status').filter({ hasText: 'Drag to move the canvas.' }))
			.toBeVisible();
	});
});
