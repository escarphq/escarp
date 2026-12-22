// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, describe, expect, it, vi } from 'vitest';
import { page, userEvent } from 'vitest/browser';
import type { ArticleDocument, DocumentNode, SourceId } from '#lib/features/documents/types.ts';
import { createMedia } from '#lib/features/studio/media/fake-media.ts';
import { closePage, query } from '#lib/testing/page-harness.ts';
import { createDesignedArticle, createFlowArticle, createRichArticle } from './fixtures.ts';
import {
	DESKTOP_WIDTH,
	EditorHarness,
	findField,
	findRow,
	listRowKeys,
	PHONE_WIDTH,
	readSaveState
} from './testing.ts';

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));
vi.mock('$app/navigation', () => ({
	goto: vi.fn(() => Promise.resolve()),
	afterNavigate: () => {},
	beforeNavigate: () => {},
	onNavigate: () => {}
}));

afterEach(closePage);

const UNEDITABLE_ROW = 'uneditable-badge';
const UNSUPPORTED_NODES = ['badge', 'mystery'];

async function openRichArticle(width = DESKTOP_WIDTH) {
	const harness = new EditorHarness();
	const media = harness.media.add(
		createMedia(1, { visibility: 'public', releasedAt: '2026-12-19T10:00:00Z', variants: [] })
	);
	const document = createRichArticle(media.id);
	await harness.openArticle(document, width);
	return { harness, document };
}

function findEditor(): HTMLElement {
	return query('.simple-field.editing .ProseMirror, .simple-field.ProseMirror');
}

async function focusField(key: string): Promise<void> {
	findField(key).focus();
	await vi.waitFor(() => expect(document.activeElement).toBe(findEditor()));
}

async function typeAtEnd(key: string, value: string): Promise<void> {
	await focusField(key);
	await userEvent.keyboard('{Control>}{End}{/Control}');
	await userEvent.keyboard(value);
}

async function chooseRowAction(key: string, action: string): Promise<void> {
	findRow(key).querySelector<HTMLElement>('[data-row-actions]')?.click();
	await vi.waitFor(() => query(`[data-entry="${action}"]`));
	query(`[data-entry="${action}"]`).click();
}

async function insertBlock(block: string): Promise<void> {
	query('[data-tool="insert"]').click();
	await vi.waitFor(() => query(`[data-entry="${block}"]`));
	query(`[data-entry="${block}"]`).click();
}

function withoutNodes(
	{ nodes, ...rest }: ArticleDocument,
	ids: readonly string[]
): Omit<ArticleDocument, 'nodes'> & { nodes: Record<string, DocumentNode> } {
	return {
		...rest,
		nodes: Object.fromEntries(Object.entries(nodes).filter(([id]) => !ids.includes(id)))
	};
}

describe('opening an article', () => {
	it('shows the hints of a new article below each other', async () => {
		await new EditorHarness().open({ kind: 'new', id: 'new-1' }, PHONE_WIDTH);

		const [title, text] = Array.from(
			document.querySelectorAll<HTMLElement>('[data-edit-field][data-empty]')
		).map((field) => ({
			bounds: field.getBoundingClientRect(),
			fontSize: Number.parseFloat(getComputedStyle(field).fontSize)
		}));
		expect(title.bounds.height).toBeGreaterThanOrEqual(title.fontSize);
		expect(text.bounds.height).toBeGreaterThanOrEqual(text.fontSize);
		expect(text.bounds.top).toBeGreaterThanOrEqual(title.bounds.bottom);
	});

	it('shows the content in reading order and saves nothing on its own', async () => {
		const { harness } = await openRichArticle();

		expect(listRowKeys()).toEqual([
			'title',
			'lead',
			'facts',
			'picture',
			UNEDITABLE_ROW,
			'origin-heading',
			'origin-text'
		]);
		const initial = readSaveState();
		await focusField('lead');
		await focusField('origin-text');
		expect(readSaveState()).toBe(initial);
		expect(harness.server.count('create')).toBe(0);
	});

	it('keeps the stored document byte-identical when an edit is taken back', async () => {
		const { harness, document } = await openRichArticle();
		await typeAtEnd('origin-text', '!');
		await userEvent.keyboard('{Backspace}');
		await typeAtEnd('title', '!');
		await userEvent.keyboard('{Backspace}');
		await typeAtEnd('lead', '!');
		expect(JSON.stringify(await harness.readSaved())).not.toBe(JSON.stringify(document));
		await userEvent.keyboard('{Backspace}');
		await focusField('origin-text');

		await vi.waitFor(
			() => expect(JSON.stringify(harness.server.only().document)).toBe(JSON.stringify(document)),
			{ timeout: 10_000 }
		);
	});
});

describe('editing text', () => {
	it('changes only the edited element', async () => {
		const { harness, document } = await openRichArticle();
		await typeAtEnd('origin-text', ' Slowly.');

		const saved = await harness.readSaved();
		expect(JSON.stringify(withoutNodes(saved, ['origin-text']))).toBe(
			JSON.stringify(withoutNodes(document, ['origin-text']))
		);
		expect(saved.nodes['origin-text']).toEqual({
			type: 'text',
			blocks: [
				{
					id: 'origin-text-block-0',
					type: 'paragraph',
					content: [{ type: 'text', text: 'It forms from magma. Slowly.' }]
				}
			]
		});
	});

	it('keeps unknown content inside an edited paragraph', async () => {
		const { harness } = await openRichArticle();
		await typeAtEnd('lead', ' and mica');

		const saved = await harness.readSaved();
		expect(JSON.stringify(saved.nodes.lead)).toContain('{"type":"sparkle","glow":3}');
		expect(JSON.stringify(saved.nodes.lead)).toContain('Feldspar and mica');
		for (const id of UNSUPPORTED_NODES) expect(saved.nodes).toHaveProperty(id);
	});

	it('undoes and redoes across fields', async () => {
		await openRichArticle();
		await typeAtEnd('title', ' rock');
		await focusField('origin-text');
		expect(findField('title').textContent.trim()).toBe('Granite rock');

		await userEvent.keyboard('{Control>}z{/Control}');
		await vi.waitFor(() => expect(findRow('title').textContent.trim()).toBe('Granite'));
		await userEvent.keyboard('{Control>}y{/Control}');
		await vi.waitFor(() => expect(findRow('title').textContent.trim()).toBe('Granite rock'));
	});

	it('continues below a heading with Enter', async () => {
		const harness = new EditorHarness();
		await harness.openArticle(createFlowArticle());
		await focusField('depth-heading');
		await userEvent.keyboard('{Enter}');
		await userEvent.keyboard('First. ');

		const saved = await harness.readSaved();
		expect(JSON.stringify(saved.nodes['depth-text'])).toContain('First. It cools slowly.');
	});
});

describe('elements only Studio can edit', () => {
	it('appear as uneditable and link to Studio', async () => {
		await openRichArticle();

		const uneditable = findRow(UNEDITABLE_ROW);
		expect(uneditable.textContent).toContain('Shape');
		expect(uneditable.textContent).toContain('Unknown element');
		expect(uneditable.querySelector('[data-row-actions]')).toBeNull();
		await expect
			.element(page.elementLocator(uneditable).getByRole('button', { name: 'Open in Studio' }))
			.toBeVisible();
	});

	it('keep a section that contains them from being deleted', async () => {
		const document = createRichArticle('01900000-0000-7000-8000-000000000001');
		const { article: root, origin, ...nodes } = document.nodes;
		const harness = new EditorHarness();
		await harness.openArticle({
			...document,
			nodes: {
				...nodes,
				article: { ...root, children: ['title', 'lead', 'facts', 'picture', 'origin'] },
				origin: { ...origin, children: ['origin-heading', 'origin-text', 'badge', 'mystery'] }
			}
		});

		findRow('origin-heading').querySelector<HTMLElement>('[data-row-actions]')?.click();
		await vi.waitFor(() => query('[data-entry="delete"]'));
		expect(query('[data-entry="delete"]').getAttribute('aria-disabled')).toBe('true');
		query('[data-entry="delete"]').click();
		expect(listRowKeys()).toContain('origin-heading');
	});

	it('stay in place when an element is added to a free layout', async () => {
		const harness = new EditorHarness();
		const document = createDesignedArticle();
		await harness.openArticle(document);
		await focusField('lead');
		await insertBlock('section');
		await userEvent.keyboard('Use');

		const saved = await harness.readSaved();
		for (const id of ['title', 'lead', 'badge']) {
			expect(saved.nodes[id]).toEqual(document.nodes[id]);
		}
		const added = Object.entries(saved.nodes).filter(([id]) => !(id in document.nodes));
		const placed = added.filter(([, { type }]) => type !== 'section');
		expect(placed).not.toHaveLength(0);
		for (const [, node] of placed) expect(node.frames).toHaveProperty('wide');
	});
});

describe('sections and blocks', () => {
	it('adds, renames and moves a section', async () => {
		const harness = new EditorHarness();
		await harness.openArticle(createFlowArticle());
		await typeAtEnd('origin-heading', ' and age');
		await chooseRowAction('origin-heading', 'down');
		await vi.waitFor(() => expect(listRowKeys().indexOf('use-heading')).toBe(2));

		const saved = await harness.readSaved();
		expect(saved.nodes.article.children).toEqual(['title', 'lead', 'use', 'origin']);
		expect(saved.nodes['origin-heading'].content).toEqual([
			{ type: 'text', text: 'Origin and age' }
		]);
		await vi.waitFor(() =>
			expect(findRow('origin-heading').contains(document.activeElement)).toBe(true)
		);
	});

	it('deletes a text and offers to take it back', async () => {
		await openRichArticle();
		await chooseRowAction('origin-text', 'delete');
		await vi.waitFor(() => expect(listRowKeys()).not.toContain('origin-text'));

		await page.getByRole('button', { name: 'Undo' }).click();
		await vi.waitFor(() => expect(listRowKeys()).toContain('origin-text'));
	});

	it('edits key facts', async () => {
		const { harness } = await openRichArticle();
		await typeAtEnd('facts/fact-2/value', ' at most');
		query('[data-add-fact]').click();
		await vi.waitFor(() => expect(document.activeElement).toBe(findEditor()));
		await userEvent.keyboard('Colour');

		const saved = await harness.readSaved();
		const entries = saved.nodes.facts.entries as { label: unknown; value: unknown }[];
		expect(entries).toHaveLength(3);
		expect(entries[1].value).toEqual([{ type: 'text', text: '2.7 g/cm³ at most' }]);
		expect(entries[2].label).toEqual([{ type: 'text', text: 'Colour' }]);
	});

	it('edits the alternative text and the caption of an image', async () => {
		const { harness } = await openRichArticle();
		await page.getByRole('textbox', { name: 'Alternative text' }).fill('A grey stone');
		await typeAtEnd('picture', ' Polished.');

		const { picture } = (await harness.readSaved()).nodes;
		expect(picture.alt).toBe('A grey stone');
		expect(picture.caption).toEqual([{ type: 'text', text: 'A block. Polished.' }]);
	});
});

describe('sources', () => {
	it('adds a new source and cites it at the cursor', async () => {
		const { harness } = await openRichArticle();
		await typeAtEnd('origin-text', ' ');
		query('[data-tool="cite"]').click();
		await page.getByRole('button', { name: 'Add new source' }).click();
		await page.getByRole('combobox', { name: 'Type' }).selectOptions('Book');
		await page.getByRole('button', { name: 'Insert citation' }).click();
		await expect
			.element(page.getByRole('textbox', { name: 'Title', exact: true }).last())
			.toHaveAttribute('aria-invalid', 'true');

		const dialog = page.getByRole('dialog');
		await dialog.getByRole('textbox', { name: 'Title' }).fill('Magma');
		await dialog.getByRole('textbox', { name: 'Authors' }).fill('Curie, Marie');
		await page.getByRole('button', { name: 'Insert citation' }).click();

		const saved = await harness.readSaved();
		const added = Object.keys(saved.sources).find((id) => id !== 'book' && id !== 'page');
		expect(saved.sources[added as SourceId].csl).toMatchObject({
			type: 'book',
			title: 'Magma',
			author: [{ family: 'Curie', given: 'Marie' }]
		});
		expect(JSON.stringify(saved.nodes['origin-text'])).toContain(`"sources":["${added}"]`);
		expect(document.activeElement).toBe(findEditor());
	});

	it('removes a cited source together with its citations', async () => {
		const { harness } = await openRichArticle();
		await page.getByRole('button', { name: 'Remove source: Rocks of the world' }).click();
		await expect.element(page.getByText(/The article cites this source once/)).toBeVisible();
		await page.getByRole('button', { name: 'Remove source', exact: true }).click();

		const saved = await harness.readSaved();
		expect(saved.sources).not.toHaveProperty('book');
		expect(JSON.stringify(saved.nodes)).not.toContain('citation');
		expect(JSON.stringify(saved.nodes.lead)).toContain('sparkle');
	});
});

describe('links', () => {
	const LINK = { type: 'link', href: 'https://example.org/magma' };

	it('links the selected text and removes the link again', async () => {
		const { harness } = await openRichArticle();
		await focusField('origin-text');
		await userEvent.keyboard('{Control>}a{/Control}{Control>}k{/Control}');
		const address = page.getByRole('textbox', { name: 'Link address' });
		await address.fill('javascript:alert(1)');
		await page.getByRole('button', { name: 'Apply' }).click();
		await expect.element(address).toHaveAttribute('aria-invalid', 'true');
		await address.fill(LINK.href);
		await page.getByRole('button', { name: 'Apply' }).click();

		const linked = await harness.readSaved();
		expect(JSON.stringify(linked.nodes['origin-text'])).toContain(JSON.stringify([LINK]));

		query('[data-tool="link"]').click();
		await page.getByRole('button', { name: 'Remove link' }).click();
		await vi.waitFor(() => expect(readSaveState()).not.toBe('saved'));
		const unlinked = await harness.readSaved();
		expect(JSON.stringify(unlinked.nodes['origin-text'])).not.toContain(LINK.href);
	});

	it('explains an unavailable search and inserts a found article', async () => {
		const { harness } = await openRichArticle();
		const found = {
			id: '0198f2d0-0000-7000-8000-000000000099',
			slug: 'basalt',
			language: 'de',
			title: 'Basalt',
			updated_at: '2026-12-01T12:00:00Z',
			excerpt: []
		};
		const answers = [
			Response.json({ error: { code: 'service_busy', message: '' } }, { status: 503 }),
			Response.json({ articles: [found], next_cursor: null })
		];
		vi.stubGlobal('fetch', () => Promise.resolve(answers.shift()));
		await typeAtEnd('origin-text', ' ');
		query('[data-tool="link"]').click();
		await page.getByText('Rhemon article').click();
		await page.getByRole('searchbox', { name: /article/ }).fill('basalt');
		const search = page.getByRole('dialog').getByRole('button', { name: 'Search' });
		await search.click();
		await expect.element(page.getByText(/Paste the address of the article instead/)).toBeVisible();
		await search.click();
		await page.getByRole('button', { name: /Basalt/ }).click();

		const href = new URL('/articles/de/basalt', location.href).href;
		const { blocks } = (await harness.readSaved()).nodes['origin-text'] as {
			blocks: { content: unknown[] }[];
		};
		expect(blocks[0].content.at(-1)).toEqual({
			type: 'text',
			text: 'Basalt',
			marks: [{ type: 'link', href }]
		});
	});
});

describe('the toolbar', () => {
	it('works with the keyboard and returns to the text', async () => {
		const { harness } = await openRichArticle();
		await focusField('origin-text');
		await userEvent.keyboard('{Control>}a{/Control}{Alt>}{F10}{/Alt}');
		expect(document.activeElement).toBe(query('[data-tool="strong"]'));
		await userEvent.keyboard('{ArrowRight}');
		expect(document.activeElement).toBe(query('[data-tool="emphasis"]'));
		await userEvent.keyboard('{Enter}');
		expect(document.activeElement).toBe(findEditor());
		expect(query('[data-tool="emphasis"]').getAttribute('aria-pressed')).toBe('true');
		await userEvent.keyboard('{Alt>}{F10}{/Alt}');
		expect(document.activeElement).toBe(query('[data-tool="emphasis"]'));
		await userEvent.keyboard('{End}');
		expect(document.activeElement).toBe(query('[data-tool="insert"]'));
		await userEvent.keyboard('{Escape}');
		expect(document.activeElement).toBe(findEditor());

		const saved = await harness.readSaved();
		expect(JSON.stringify(saved.nodes['origin-text'])).toContain(
			'{"type":"text","text":"It forms from magma.","marks":[{"type":"emphasis"}]}'
		);
	});

	it('has one tab stop', async () => {
		await openRichArticle();

		const stops = document.querySelectorAll('[data-tool][tabindex="0"]');
		expect(stops).toHaveLength(1);
	});

	it.each([PHONE_WIDTH, DESKTOP_WIDTH])('fits a width of %i pixels', async (width) => {
		await openRichArticle(width);
		await focusField('lead');

		expect(document.documentElement.scrollWidth).toBeLessThanOrEqual(width);
		for (const control of document.querySelectorAll('[data-editor-bar] button')) {
			const { left, right } = control.getBoundingClientRect();
			expect(left).toBeGreaterThanOrEqual(0);
			expect(right).toBeLessThanOrEqual(width);
		}
	});
});

describe('the preview', () => {
	it('shows the current text with the reader and returns to the editor', async () => {
		await openRichArticle();
		await typeAtEnd('origin-text', ' Slowly.');
		await page.getByRole('button', { name: 'Preview' }).click();

		await expect.element(page.getByRole('heading', { name: 'References' })).toBeVisible();
		expect(query('[data-node-id="origin-text"]').textContent).toContain('Slowly.');
		await page.getByRole('button', { name: 'Reader view' }).click();
		await page.getByRole('button', { name: 'Edit', exact: true }).click();
		expect(findField('origin-text').textContent).toContain('Slowly.');
	});
});
