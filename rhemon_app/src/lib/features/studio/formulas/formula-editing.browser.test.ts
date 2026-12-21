// SPDX-License-Identifier: AGPL-3.0-only

import type { Component } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page, userEvent } from 'vitest/browser';
import { closePage, openPage, signInTestAccount } from '#lib/testing/page-harness.ts';
import { generateUuidV7 } from '#lib/features/documents/ids.ts';
import { FakeDraftServer, FakeLeases, FakeLocalDrafts } from '../drafts/fake-services.ts';
import { createNewDocument } from '../drafts/new-document.ts';
import { openDocument } from '../drafts/open-document.ts';
import { setStudioSession, StudioSession } from '../session/studio-session.svelte.ts';
import StudioShell from '../shell/StudioShell.svelte';

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

const WINDOW_WIDTH = 1400;

const canvas = page.getByRole('application', { name: 'Canvas' });
const source = page.getByRole('textbox', { name: 'LaTeX source' });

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

function findFormula() {
	return Object.values(session.document.nodes).find(({ type }) => type === 'formula');
}

function findStageFormula(): Element | null {
	return document.querySelector('.stage .formula math');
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

describe('formula block', () => {
	it('is inserted from the library, written with the building blocks and described', async () => {
		session.panels.leftTab = 'insert';
		await page.getByRole('button', { name: 'Formula', exact: false }).first().click();
		await expect.element(source).toHaveFocus();
		await expect.element(page.getByRole('status').filter({ hasText: 'Type LaTeX' })).toBeVisible();

		await userEvent.keyboard('y = ');
		await page.getByRole('button', { name: 'Fraction', exact: true }).click();
		await expect.element(source).toHaveFocus();
		await userEvent.keyboard('a');
		expect(findFormula()?.tex).toBe('y = \\frac{a}{}');
		await userEvent.keyboard('{Control>}z{/Control}');
		expect(findFormula()?.tex).not.toBe('y = \\frac{a}{}');

		await source.fill('\\frac{a}{b');
		await expect
			.element(page.getByRole('status').filter({ hasText: 'The formula is not finished.' }))
			.toBeVisible();
		await expect.element(source).toHaveAttribute('aria-invalid', 'true');
		await source.fill('\\frac{a}{b}');
		await expect.poll(findStageFormula).not.toBeNull();

		await page.getByRole('textbox', { name: 'Spoken description' }).fill('a over b');
		await source.click();
		expect(findFormula()).toMatchObject({ tex: '\\frac{a}{b}', alt: 'a over b' });
		expect(findStageFormula()?.getAttribute('aria-label')).toBe('a over b');

		await userEvent.keyboard('{Escape}');
		await expect.element(canvas).toHaveFocus();
		await userEvent.keyboard('{Enter}');
		await expect.element(source).toHaveFocus();
	});
});

describe('inline formula', () => {
	it('is inserted and edited inside the text editor', async () => {
		const heading = session.titleHeadingId;
		if (heading === undefined) throw new Error('The new article has no title heading');
		session.startTextEdit(heading);
		const textbox = page.getByRole('textbox', { name: 'Heading text' });
		await expect.element(textbox).toHaveFocus();
		await userEvent.keyboard('Root ');
		await userEvent.keyboard('{Alt>}={/Alt}');
		const popover = page.getByRole('dialog', { name: 'Insert formula' });
		await expect.element(source).toHaveFocus();
		await userEvent.keyboard('x^2');
		await userEvent.keyboard('{Enter}');
		await expect.element(popover).not.toBeInTheDocument();
		await expect.element(textbox).toHaveFocus();
		await userEvent.keyboard(' is');

		await userEvent.click(document.querySelector('.studio-math math')!);
		await expect.element(page.getByRole('dialog', { name: 'Edit formula' })).toBeVisible();
		await expect.element(source).toHaveValue('x^2');
		await source.fill('x^3');
		await canvas.click({ position: { x: 20, y: 400 } });

		await expect.poll(() => session.editor.textEdit).toBeUndefined();
		expect(session.document.nodes[heading].content).toEqual([
			{ type: 'text', text: expect.stringContaining('Root ') as string },
			{ type: 'math', tex: 'x^3' },
			{ type: 'text', text: ' is' }
		]);
	});
});
