// SPDX-License-Identifier: AGPL-3.0-only

import type { Component } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page, userEvent } from 'vitest/browser';
import { closePage, openPage, signInTestAccount } from '#lib/testing/page-harness.ts';
import { generateUuidV7 } from '#lib/features/documents/ids.ts';
import type { ArticleDocument, DocumentNode, NodeId } from '#lib/features/documents/types.ts';
import { FakeDraftServer, FakeLeases, FakeLocalDrafts } from '../drafts/fake-services.ts';
import { createNewDocument } from '../drafts/new-document.ts';
import { openDocument } from '../drafts/open-document.ts';
import { setStudioSession, StudioSession } from '../session/studio-session.svelte.ts';
import StudioShell from '../shell/StudioShell.svelte';

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

const WINDOW_WIDTH = 1400;
const RENDERING = { timeout: 10_000 };

const canvas = page.getByRole('application', { name: 'Canvas' });
const source = page.getByRole('textbox', { name: 'LaTeX source' });

let session: StudioSession;

function createNew(): ArticleDocument {
	return createNewDocument(generateUuidV7, 'article');
}

async function openShell(createDocument = createNew) {
	const server = new FakeDraftServer();
	const services = {
		api: server,
		profileDocuments: server.profileDocuments,
		local: new FakeLocalDrafts(),
		lease: new FakeLeases().open(),
		writer: 'writer',
		createDocument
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

function createCostlyFormula(index: number): string {
	return `\\begin{matrix}${'&'.repeat(180)}${'\\\\1'.repeat(99)}\\end{matrix}%${index}`;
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
		await expect
			.element(page.getByRole('status').filter({ hasText: 'Type LaTeX' }), RENDERING)
			.toBeVisible();

		await userEvent.keyboard('y = ');
		await page.getByRole('button', { name: 'Fraction', exact: true }).click();
		await expect.element(source).toHaveFocus();
		await userEvent.keyboard('a');
		expect(findFormula()?.tex).toBe('y = \\frac{a}{}');
		await userEvent.keyboard('{Control>}z{/Control}');
		expect(findFormula()?.tex).not.toBe('y = \\frac{a}{}');

		await source.fill('\\frac{a}{b');
		await expect
			.element(
				page.getByRole('status').filter({ hasText: 'The formula is not finished.' }),
				RENDERING
			)
			.toBeVisible();
		await expect.element(source).toHaveAttribute('aria-invalid', 'true');
		await source.fill('\\frac{a}{b}');
		await expect.poll(findStageFormula, RENDERING).not.toBeNull();

		const sources: number[] = [];
		const observer = new MutationObserver(() => {
			sources.push(document.querySelectorAll('.stage .formula pre').length);
		});
		observer.observe(document.querySelector('.stage')!, { childList: true, subtree: true });
		await source.fill('\\frac{a}{bc}');
		await expect.poll(() => findStageFormula()?.textContent, RENDERING).toBe('abc');
		await source.fill('\\frac{a}{b}');
		await expect.poll(() => findStageFormula()?.textContent, RENDERING).toBe('ab');
		observer.disconnect();
		expect(Math.max(...sources)).toBe(0);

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

describe('a document with too much mathematics', () => {
	it('stays editable', async () => {
		const formulas = Array.from({ length: 60 }, (_, index): [NodeId, DocumentNode] => [
			generateUuidV7(),
			{ type: 'formula', tex: createCostlyFormula(index) }
		]);
		await closePage();
		signInTestAccount();
		await openShell(() => {
			const created = createNew();
			const root = created.nodes[created.root];
			const children = [...(root.children as NodeId[]), ...formulas.map(([id]) => id)];
			return {
				...created,
				nodes: {
					...created.nodes,
					...Object.fromEntries(formulas),
					[created.root]: { ...root, children, layouts: undefined }
				}
			};
		});

		await expect
			.poll(() => document.querySelectorAll('.stage .formula math').length, RENDERING)
			.toBe(2);
		expect(document.querySelectorAll('.stage .formula pre')).toHaveLength(58);

		session.startEditing(formulas[0][0]);
		await expect.element(source).toHaveFocus();
		await source.fill('a+b');
		await expect
			.poll(() => document.querySelector('.stage .formula math')?.textContent, RENDERING)
			.toBe('a+b');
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

		await expect.poll(() => document.querySelector('.studio-math math'), RENDERING).not.toBeNull();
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
