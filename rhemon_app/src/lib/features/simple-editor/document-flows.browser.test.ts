// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page, userEvent } from 'vitest/browser';
import { goto } from '$app/navigation';
import { failWith } from '#lib/features/studio/drafts/fake-services.ts';
import { closePage, query } from '#lib/testing/page-harness.ts';
import { createMedia } from '#lib/features/studio/media/fake-media.ts';
import { createFlowArticle, createRichArticle } from './fixtures.ts';
import { EditorHarness, findField, readSaveState } from './testing.ts';

interface FakeNavigation {
	type: 'link' | 'leave';
	shallow: boolean;
	to: { url: URL } | null;
	cancel: () => void;
}

const navigation = vi.hoisted(() => ({
	guards: [] as ((navigation: unknown) => void)[]
}));

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));
vi.mock('$app/navigation', () => ({
	goto: vi.fn(() => Promise.resolve()),
	afterNavigate: () => {},
	beforeNavigate: (guard: (navigation: unknown) => void) => navigation.guards.push(guard),
	onNavigate: () => {}
}));

const TARGET = new URL('/articles/en/basalt', location.href);

let harness: EditorHarness;

beforeEach(() => {
	navigation.guards.length = 0;
	vi.mocked(goto).mockClear();
	harness = new EditorHarness();
});

afterEach(async () => {
	await closePage();
	vi.restoreAllMocks();
});

async function typeInto(key: string, text: string): Promise<void> {
	findField(key).focus();
	await vi.waitFor(() => expect(document.activeElement).toBe(query('.simple-field.editing')));
	await userEvent.keyboard('{Control>}{End}{/Control}');
	await userEvent.keyboard(text);
}

function leaveFor(type: FakeNavigation['type'] = 'link') {
	const cancel = vi.fn();
	const to = type === 'link' ? { url: TARGET } : null;
	for (const guard of navigation.guards) guard({ type, shallow: false, to, cancel });
	return cancel;
}

const publishButton = page.getByRole('button', { name: 'Publish' });

async function publish(summary?: string): Promise<void> {
	await publishButton.click();
	const dialog = page.getByRole('dialog', { name: 'Publish' });
	if (summary !== undefined) await dialog.getByLabelText('Summary of your changes').fill(summary);
	await dialog.getByRole('button', { name: 'Publish' }).click();
}

describe('publishing', () => {
	it('publishes an edit with its summary and keeps everything Studio made', async () => {
		const media = harness.media.add(
			createMedia(1, { visibility: 'public', releasedAt: '2026-12-19T10:00:00Z', variants: [] })
		);
		const document = createRichArticle(media.id);
		const article = await harness.openArticle(document);
		await typeInto('origin-text', ' Slowly.');
		await publish('Explain the pace');
		await expect.element(page.getByText(/is published/)).toBeVisible();

		expect(harness.server.published).toHaveLength(1);
		const [published] = harness.server.published;
		const { 'origin-text': edited, ...untouched } = published.nodes;
		const { 'origin-text': before, ...original } = document.nodes;
		expect(JSON.stringify(untouched)).toBe(JSON.stringify(original));
		expect(JSON.stringify(published.sources)).toBe(JSON.stringify(document.sources));
		expect(edited).not.toEqual(before);

		await page.getByRole('button', { name: 'View article' }).click();
		await vi.waitFor(() =>
			expect(goto).toHaveBeenCalledWith(expect.stringMatching(/^\/articles\//), {
				invalidateAll: true
			})
		);
		expect(article.document).toEqual(document);
	});

	it('writes and publishes a new article', async () => {
		vi.spyOn(window, 'fetch').mockResolvedValue(new Response(null, { status: 404 }));
		await harness.open({ kind: 'new', id: 'new-1' });
		const [title, lead] = Array.from(document.querySelectorAll<HTMLElement>('[data-edit-field]'));
		await typeInto(title.dataset.editField ?? '', 'Basalt');
		await typeInto(lead.dataset.editField ?? '', 'Basalt is a dark rock.');
		await publishButton.click();
		const dialog = page.getByRole('dialog', { name: 'Publish' });
		await dialog.getByLabelText('Address').fill('basalt');
		await dialog.getByRole('combobox', { name: 'Language' }).selectOptions('en');
		await dialog.getByRole('button', { name: 'Publish' }).click();
		await expect.element(page.getByRole('button', { name: 'View article' })).toBeVisible();

		const [published] = harness.server.published;
		expect(published.nodes[published.root]).not.toHaveProperty('layouts');
		expect(
			Object.values(published.nodes)
				.map(({ type }) => type)
				.toSorted()
		).toEqual(['article', 'heading', 'text']);
		expect(JSON.stringify(published)).toContain('Basalt is a dark rock.');
	});

	it('explains that the article changed since and overwrites nothing', async () => {
		await harness.openArticle(createFlowArticle());
		await typeInto('lead', ' And old.');
		await harness.readSaved();
		harness.server.headRevisionId = 'revision-elsewhere';
		await publish();

		await expect
			.element(page.getByText(/The article was changed after you started this draft/))
			.toBeVisible();
		await expect
			.element(page.getByRole('button', { name: 'Replace with my version' }))
			.toBeVisible();
		expect(harness.server.published).toHaveLength(0);
		expect(JSON.stringify(harness.server.only().document)).toContain('And old.');
	});
});

describe('drafts', () => {
	it('continues the draft of an article', async () => {
		const article = await harness.openArticle(createFlowArticle());
		await typeInto('lead', ' And old.');
		await harness.readSaved();
		await closePage();

		await harness.open({ kind: 'article', article });
		expect(findField('lead').textContent).toContain('And old.');
	});

	it('asks what to do when the draft changed elsewhere', async () => {
		await harness.openArticle(createFlowArticle());
		await typeInto('lead', ' And old.');
		await harness.readSaved();
		const { draft, document: saved } = harness.server.only();
		harness.server.changeElsewhere(draft.id, saved);
		await userEvent.keyboard(' Very.');

		await expect
			.element(page.getByText(/This draft was changed in another tab/), { timeout: 10_000 })
			.toBeVisible();
		await expect.element(page.getByRole('button', { name: 'Keep my version' })).toBeVisible();
		expect(JSON.stringify(harness.server.only().document)).not.toContain('Very.');
	});

	it('keeps the text and says so when the sign-in is lost', async () => {
		await harness.openArticle(createFlowArticle());
		harness.server.account = null;
		await typeInto('lead', ' And old.');

		await vi.waitFor(() => expect(['troubled', 'paused']).toContain(readSaveState()), {
			timeout: 10_000
		});
		await vi.waitFor(() => expect(query('.banner').textContent).toMatch(/sign/i));
		expect(document.body.textContent).toContain('And old.');
	});

	it('reports a failed save and tries again', async () => {
		harness.server.interrupt('create', failWith(500, 'internal_error'));
		await harness.openArticle(createFlowArticle());
		await typeInto('lead', ' And old.');
		await vi.waitFor(() => expect(readSaveState()).toBe('troubled'), { timeout: 10_000 });

		await page.getByRole('button', { name: 'Try again' }).click();
		expect(JSON.stringify(await harness.readSaved())).toContain('And old.');
	});
});

describe('leaving', () => {
	it('lets readers go when nothing was changed', async () => {
		await harness.openArticle(createFlowArticle());

		expect(leaveFor()).not.toHaveBeenCalled();
	});

	it('saves first and continues to the chosen page', async () => {
		await harness.openArticle(createFlowArticle());
		await typeInto('lead', ' And old.');

		expect(leaveFor()).toHaveBeenCalledOnce();
		await vi.waitFor(() => expect(goto).toHaveBeenCalledWith(TARGET));
		expect(JSON.stringify(harness.server.only().document)).toContain('And old.');
	});

	it('asks before it leaves changes behind that could not be saved', async () => {
		const confirm = vi.spyOn(window, 'confirm').mockReturnValue(false);
		await harness.openArticle(createFlowArticle());
		harness.server.online = false;
		await typeInto('lead', ' And old.');

		expect(leaveFor()).toHaveBeenCalledOnce();
		await vi.waitFor(() => expect(confirm).toHaveBeenCalledOnce(), { timeout: 10_000 });
		expect(confirm.mock.calls[0][0]).toContain('kept in this browser');
		expect(goto).not.toHaveBeenCalled();
	});

	it('warns before the tab is closed', async () => {
		await harness.openArticle(createFlowArticle());
		await typeInto('lead', ' And old.');

		expect(leaveFor('leave')).toHaveBeenCalledOnce();
	});
});

describe('switching to Studio', () => {
	it('saves first and opens the same article there', async () => {
		const { id } = await harness.openArticle(createFlowArticle());
		await typeInto('lead', ' And old.');
		await page.getByRole('button', { name: 'More actions' }).click();
		await page.getByRole('menuitem', { name: 'Open in Studio' }).click();

		await vi.waitFor(() => expect(goto).toHaveBeenCalledExactlyOnceWith(`/studio/${id}`));
		expect(JSON.stringify(harness.server.only().document)).toContain('And old.');
		expect(readSaveState()).toBe('saved');
	});

	it('opens the draft of a new article there', async () => {
		await harness.open({ kind: 'new', id: 'new-1' });
		await typeInto(query('[data-edit-field]').dataset.editField ?? '', 'Basalt');
		await page.getByRole('button', { name: 'More actions' }).click();
		await page.getByRole('menuitem', { name: 'Open in Studio' }).click();

		await vi.waitFor(() => expect(goto).toHaveBeenCalledOnce());
		const { id } = harness.server.only().draft;
		expect(goto).toHaveBeenCalledWith(`/studio/drafts/${id}`);
	});
});
