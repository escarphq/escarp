// SPDX-License-Identifier: AGPL-3.0-only

import type { Component } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page, userEvent } from 'vitest/browser';
import { generateUuidV7 } from '#lib/features/documents/ids.ts';
import type { ArticleDocument, FactEntry, NodeId } from '#lib/features/documents/types.ts';
import { EditorHarness, findField } from '#lib/features/simple-editor/testing.ts';
import {
	closePage,
	createArticle,
	openPage,
	query,
	signInTestAccount
} from '#lib/testing/page-harness.ts';
import ArticlePage from '../../../../routes/articles/[[language=content_language]]/[slug]/+page.svelte';
import { FakeDraftServer, FakeLeases, FakeLocalDrafts } from '../drafts/fake-services.ts';
import { createNewDocument } from '../drafts/new-document.ts';
import { openDocument, type StudioTarget } from '../drafts/open-document.ts';
import { setStudioSession, StudioSession } from '../session/studio-session.svelte.ts';
import StudioShell from '../shell/StudioShell.svelte';

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));
vi.mock('$app/navigation', () => ({
	goto: vi.fn(() => Promise.resolve()),
	afterNavigate: () => {},
	beforeNavigate: () => {},
	onNavigate: () => {}
}));

const WINDOW_WIDTH = 1400;
const NARROW = 320;
const ROOT = '0198f2d0-0000-7000-8000-000000000001';
const TITLE = '0198f2d0-0000-7000-8000-000000000002';
const FACTS = '0198f2d0-0000-7000-8000-000000000003';
const BORN = '0198f2d0-0000-7000-8000-000000000004';
const SOURCE = '0198f2d0-0000-7000-8000-000000000005';
const CITATION = '0198f2d0-0000-7000-8000-000000000006';

let session: StudioSession;
let server: FakeDraftServer;

async function openStudio(target: StudioTarget) {
	server = new FakeDraftServer();
	const services = {
		api: server,
		profileDocuments: server.profileDocuments,
		local: new FakeLocalDrafts(),
		lease: new FakeLeases().open(),
		writer: 'writer',
		createDocument: () => createNewDocument(generateUuidV7, 'article')
	};
	const result = await openDocument(target, services, false);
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

function createFactsArticle(): ArticleDocument {
	return {
		schema: 1,
		root: ROOT,
		nodes: {
			[ROOT]: { type: 'article', children: [TITLE, FACTS] },
			[TITLE]: { type: 'heading', content: [{ type: 'text', text: 'Granite' }] },
			[FACTS]: {
				type: 'facts',
				entries: [
					{
						id: BORN,
						label: [{ type: 'text', text: 'Formed' }],
						value: [
							{ type: 'text', text: 'Slowly' },
							{ type: 'citation', id: CITATION, sources: [SOURCE] }
						],
						later: { kept: 'entry' }
					}
				],
				later: { kept: 'node' }
			}
		},
		sources: { [SOURCE]: { csl: { title: 'Rocks of the world' } } }
	};
}

function findFacts(): { id: NodeId; entries: FactEntry[] } {
	const found = Object.entries(session.document.nodes).find(([, node]) => node.type === 'facts');
	if (!found) throw new Error('The document has no key facts');
	return { id: found[0], entries: found[1].entries as FactEntry[] };
}

function listTexts(selector: string): string[] {
	return Array.from(document.querySelectorAll(selector), (element) =>
		(element.textContent ?? '').trim()
	);
}

async function readSavedDocument(): Promise<ArticleDocument> {
	await vi.waitFor(() => expect(session.sync.status.kind).toBe('saved'), { timeout: 10_000 });
	return server.only().document;
}

beforeEach(() => {
	localStorage.clear();
	signInTestAccount();
});

afterEach(async () => {
	await closePage();
	localStorage.clear();
});

describe('key facts in Studio', () => {
	it('are inserted from the library and edited entry by entry with the keyboard', async () => {
		await openStudio({ kind: 'new', id: 'new-1' });
		session.panels.leftTab = 'insert';
		await page.getByRole('button', { name: 'Key facts', exact: true }).click();
		await expect.element(page.getByRole('textbox', { name: 'Label' })).toHaveFocus();

		await userEvent.keyboard('Born{Enter}');
		await expect
			.element(page.getByRole('button', { name: 'Label of entry 1: Born' }))
			.toHaveFocus();
		await userEvent.keyboard('{Tab}{Enter}');
		await expect.element(page.getByRole('textbox', { name: 'Value' })).toHaveFocus();
		await userEvent.keyboard('{Control>}b{/Control}1820{Tab}');
		expect(findFacts().entries[0]).toMatchObject({
			label: [{ type: 'text', text: 'Born' }],
			value: [{ type: 'text', text: '1820', marks: [{ type: 'strong' }] }]
		});

		await page.getByRole('button', { name: 'Add entry' }).click();
		await expect.element(page.getByRole('textbox', { name: 'Label' })).toHaveFocus();
		await userEvent.keyboard('Died{Escape}');
		await page.getByRole('button', { name: 'Move entry 2 up' }).click();
		await expect.element(page.getByRole('button', { name: 'Move entry 1 up' })).toHaveFocus();
		await expect.poll(() => listTexts('.stage .facts dt')).toEqual(['Died', 'Born']);

		await userEvent.keyboard('{Control>}z{/Control}');
		await expect.poll(() => listTexts('.stage .facts dt')).toEqual(['Born', 'Died']);
		await page.getByRole('button', { name: 'Remove entry 1' }).click();
		await expect
			.element(page.getByRole('button', { name: 'Label of entry 1: Died' }))
			.toHaveFocus();
		expect(findFacts().entries.map(({ label }) => label)).toEqual([
			[{ type: 'text', text: 'Died' }]
		]);

		const saved = await readSavedDocument();
		expect(saved.nodes[findFacts().id]).toEqual(session.document.nodes[findFacts().id]);
	});

	it('cite a new source from an entry', async () => {
		await openStudio({ kind: 'new', id: 'new-1' });
		session.panels.leftTab = 'insert';
		await page.getByRole('button', { name: 'Key facts', exact: true }).click();
		await expect.element(page.getByRole('textbox', { name: 'Label' })).toHaveFocus();
		await userEvent.keyboard('Born');
		await page.getByRole('button', { name: /^Cite source/ }).click();
		const dialog = page.getByRole('dialog', { name: 'Cite a source' });
		await dialog.getByRole('textbox', { name: 'Title' }).fill('Parish register');
		await dialog.getByRole('button', { name: 'Insert citation' }).click();
		await expect.element(dialog).not.toBeInTheDocument();
		await expect.element(page.getByRole('textbox', { name: 'Label' })).toHaveFocus();
		await userEvent.keyboard('{Escape}');

		const [sourceId] = Object.keys(session.document.sources);
		expect(findFacts().entries[0].label).toEqual([
			{ type: 'text', text: 'Born' },
			{ type: 'citation', id: expect.any(String) as string, sources: [sourceId] }
		]);
	});

	it('keep citations and unknown fields from Studio to the simple editor and the reader', async () => {
		await openStudio({ kind: 'article', article: createArticle(createFactsArticle()) });
		const viewport = query('.viewport');
		const term = query('.stage .facts dt').getBoundingClientRect();
		const origin = viewport.getBoundingClientRect();
		await userEvent.dblClick(page.elementLocator(viewport), {
			position: { x: term.left + 4 - origin.left, y: term.top + 4 - origin.top }
		});
		await expect.element(page.getByRole('textbox', { name: 'Label' })).toHaveFocus();
		await userEvent.keyboard(' in{Tab}{Enter}');
		await expect.element(page.getByRole('textbox', { name: 'Value' })).toHaveFocus();
		await userEvent.keyboard(' today{Escape}');

		const fromStudio = await readSavedDocument();
		expect(fromStudio.nodes[FACTS]).toEqual({
			...createFactsArticle().nodes[FACTS],
			entries: [
				{
					id: BORN,
					label: [{ type: 'text', text: 'Formed in' }],
					value: [
						{ type: 'text', text: 'Slowly' },
						{ type: 'citation', id: CITATION, sources: [SOURCE] },
						{ type: 'text', text: ' today' }
					],
					later: { kept: 'entry' }
				}
			]
		});
		await closePage();

		const simple = new EditorHarness();
		await simple.openArticle(fromStudio);
		findField(`${FACTS}/${BORN}/label`).focus();
		await vi.waitFor(() =>
			expect(document.activeElement?.classList.contains('ProseMirror')).toBe(true)
		);
		await userEvent.keyboard('{Control>}{End}{/Control} granite');
		const fromSimple = await simple.readSaved();
		expect(fromSimple.nodes[FACTS]).toEqual({
			...fromStudio.nodes[FACTS],
			entries: [
				{
					...(fromStudio.nodes[FACTS].entries as FactEntry[])[0],
					label: [{ type: 'text', text: 'Formed in granite' }]
				}
			]
		});
		await closePage();

		const article = createArticle(fromSimple);
		signInTestAccount();
		await openPage(NARROW, ArticlePage, {
			params: { slug: article.slug },
			data: { article, versions: null, media: {}, formulas: new Map() }
		});
		const facts = page.getByRole('complementary', { name: 'Key facts' });
		await expect.element(facts.getByRole('term')).toHaveTextContent('Formed in granite');
		expect(listTexts('aside.facts dd')[0].replace(/\s+/g, ' ')).toBe('Slowly\u2060[1] today');
	});
});
