// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, describe, expect, it, vi } from 'vitest';
import { userEvent } from 'vitest/browser';
import { goto } from '$app/navigation';
import {
	createChangeBody,
	createComparisonBody,
	createLayoutChangeBody,
	createRevisionBody,
	createSourceChangeBody,
	EDIT_REVISION_ID,
	HEAD_REVISION_ID,
	PARENT_REVISION_ID,
	ROOT_REVISION_ID
} from '#lib/testing/comparison-fixtures.ts';
import {
	ACCOUNT_NAME,
	closePage,
	openPage,
	query,
	signInTestAccount,
	signOutTestAccount,
	TEST_AVATAR_COLOR
} from '#lib/testing/page-harness.ts';
import { readComparison } from './api.ts';
import ComparisonPage from './ComparisonPage.svelte';

const WIDTH = 1280;
const NARROW_WIDTH = 320;
const NEWER_HEAD_ID = '01a28e00-0000-7000-8000-000000000005';
const REVERT_PATH = `/api/v1/articles/en%3Agranite/revisions/${EDIT_REVISION_ID}/revert`;
const TEXT_CHANGE = 'node:text:content';
const SOURCE_CHANGE = 'source:atlas';
const LAYOUT_CHANGE = 'node:figure:presentation';
const LICENCE = { key: 'CC-BY-SA-4.0', terms_version: '1' };

vi.mock('$app/env/public', () => ({
	RHEMON_TERMS_URL: undefined,
	RHEMON_PRIVACY_URL: undefined,
	RHEMON_LEGAL_NOTICE_URL: undefined,
	RHEMON_SOURCE_CODE_URL: undefined,
	RHEMON_STUDIO_ENABLED: true
}));
vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));
vi.mock('$app/navigation', () => ({
	goto: vi.fn(() => Promise.resolve()),
	invalidateAll: vi.fn(() => Promise.resolve()),
	afterNavigate: () => {},
	beforeNavigate: () => {},
	onNavigate: () => {}
}));

afterEach(async () => {
	await closePage();
	vi.mocked(goto).mockClear();
});

interface Preview {
	base_revision_id: string;
	changes: { id: string; status: string; reason: string | null }[];
}

function createPreview(base = HEAD_REVISION_ID, textStatus = 'applicable'): Preview {
	return {
		base_revision_id: base,
		changes: [
			{ id: TEXT_CHANGE, status: textStatus, reason: null },
			{ id: SOURCE_CHANGE, status: 'applicable', reason: null },
			{ id: LAYOUT_CHANGE, status: 'conflict', reason: 'changed_since' }
		]
	};
}

function createError(code: string, status = 409, details?: unknown): Response {
	return Response.json({ error: { code, message: '', details } }, { status });
}

function createPublished(): Response {
	return Response.json(
		{
			id: '0198f2d0-0000-7000-8000-000000000010',
			slug: 'granite',
			language: 'en',
			title: 'Granite',
			revision: createRevisionBody(NEWER_HEAD_ID, HEAD_REVISION_ID),
			document: { schema: 1, root: 'root', nodes: {}, sources: {} }
		},
		{ status: 201 }
	);
}

function stubApi(options: {
	previews?: (() => Response)[];
	publications?: (() => Response)[];
	consentRequired?: boolean;
}) {
	signInTestAccount();
	const previews = options.previews ?? [() => Response.json(createPreview())];
	const publications = options.publications ?? [createPublished];
	const fetch = vi.fn((path: string, init?: RequestInit) => {
		if (init?.method === 'POST') return Promise.resolve((publications.shift() as () => Response)());
		if (path === REVERT_PATH) return Promise.resolve((previews.shift() as () => Response)());
		if (path === '/api/v1/auth/session') {
			return Promise.resolve(Response.json({ csrf_token: 'token' }));
		}
		if (path.endsWith('/licence-consent')) {
			const required = options.consentRequired ?? false;
			return Promise.resolve(
				Response.json({ required, licence: LICENCE, reason: required ? 'missing' : null })
			);
		}
		if (path === '/api/v1/account') {
			return Promise.resolve(
				Response.json({
					account: {
						id: '0198f2d0-0000-7000-8000-000000000030',
						username: ACCOUNT_NAME,
						display_name: 'Ada',
						default_avatar_color: TEST_AVATAR_COLOR
					}
				})
			);
		}
		return Promise.resolve(Response.json({}));
	});
	vi.stubGlobal('fetch', fetch);
	return fetch;
}

async function openComparison(width = WIDTH, overrides: Record<string, unknown> = {}) {
	const body = createComparisonBody(
		[createChangeBody(), createSourceChangeBody(), createLayoutChangeBody(LAYOUT_CHANGE)],
		overrides
	);
	const comparison = readComparison(body);
	if (!comparison) throw new Error('The comparison is invalid');
	await openPage(width, ComparisonPage, {
		comparison,
		headRevisionId: HEAD_REVISION_ID,
		nextRevisionId: HEAD_REVISION_ID,
		media: {}
	});
}

function findButton(name: string): HTMLButtonElement | undefined {
	return Array.from(document.querySelectorAll('button')).find((button) =>
		button.textContent.trim().startsWith(name)
	);
}

async function openRevertDialog(): Promise<HTMLElement> {
	findButton('Choose changes to undo')?.click();
	await vi.waitFor(() => query('dialog[open] input[name="changes"]'));
	return query('dialog[open]');
}

function findChange(id: string): HTMLInputElement {
	return query(`dialog[open] input[value="${id}"]`) as HTMLInputElement;
}

function listSentChanges(fetch: ReturnType<typeof stubApi>): unknown[] {
	return fetch.mock.calls
		.filter(([, init]) => init?.method === 'POST')
		.map(([, init]) => JSON.parse(init?.body as string) as unknown);
}

async function submit(): Promise<void> {
	await vi.waitFor(() => expect(findButton('Undo ')?.ariaDisabled).not.toBe('true'));
	query('dialog[open] button[type="submit"]').click();
}

describe('undoing changes', () => {
	it('is offered only to signed-in accounts and only for a single edit', async () => {
		signOutTestAccount();
		await openComparison();
		expect(findButton('Choose changes to undo')).toBeUndefined();
		await closePage();

		signInTestAccount();
		await openComparison(WIDTH, {
			from: createRevisionBody(ROOT_REVISION_ID, null)
		});
		expect(findButton('Choose changes to undo')).toBeUndefined();
	});

	it('publishes only the chosen changes and opens the article', async () => {
		const fetch = stubApi({});
		await openComparison();
		const dialog = await openRevertDialog();
		await vi.waitFor(() => expect(document.activeElement).toBe(query('dialog[open] .all input')));
		expect(dialog.textContent).toContain('1 change cannot be undone');
		expect(dialog.textContent).toContain('This part was changed again later.');

		findChange(SOURCE_CHANGE).focus();
		await userEvent.keyboard(' ');
		await submit();

		await vi.waitFor(() =>
			expect(goto).toHaveBeenCalledWith('/articles/en/granite', { invalidateAll: true })
		);
		expect(listSentChanges(fetch)).toEqual([
			{ base_revision_id: HEAD_REVISION_ID, changes: [TEXT_CHANGE] }
		]);
	});

	it('asks for a choice before it sends anything', async () => {
		const fetch = stubApi({});
		await openComparison();
		await openRevertDialog();

		(query('dialog[open] .all input') as HTMLInputElement).click();
		await submit();

		await vi.waitFor(() =>
			expect(query('dialog[open]').textContent).toContain('Choose at least one change.')
		);
		expect(document.activeElement).toBe(query('dialog[open] .all input'));
		expect(listSentChanges(fetch)).toEqual([]);
	});

	it('asks for the licence before it sends anything', async () => {
		const fetch = stubApi({ consentRequired: true });
		await openComparison();
		await openRevertDialog();
		await vi.waitFor(() => query('dialog[open] input[name="licence-consent"]'));

		await submit();

		const consent = query('dialog[open] input[name="licence-consent"]') as HTMLInputElement;
		await vi.waitFor(() => expect(document.activeElement).toBe(consent));
		expect(listSentChanges(fetch)).toEqual([]);

		consent.click();
		await submit();
		await vi.waitFor(() => expect(goto).toHaveBeenCalled());
		expect(listSentChanges(fetch)).toMatchObject([{ licence: LICENCE }]);
	});

	it('checks the changes again after a newer publication and keeps the choice', async () => {
		const fetch = stubApi({
			previews: [
				() => Response.json(createPreview()),
				() => Response.json(createPreview(NEWER_HEAD_ID))
			],
			publications: [() => createError('revision_conflict'), createPublished]
		});
		await openComparison();
		await openRevertDialog();
		findChange(SOURCE_CHANGE).click();
		await submit();

		await vi.waitFor(() =>
			expect(query('dialog[open] [role="alert"]').textContent).toContain('newer version')
		);
		expect(findChange(TEXT_CHANGE).checked).toBe(true);
		expect(findChange(SOURCE_CHANGE).checked).toBe(false);

		await submit();
		await vi.waitFor(() => expect(goto).toHaveBeenCalled());
		expect(listSentChanges(fetch)).toEqual([
			{ base_revision_id: HEAD_REVISION_ID, changes: [TEXT_CHANGE] },
			{ base_revision_id: NEWER_HEAD_ID, changes: [TEXT_CHANGE] }
		]);
	});

	it('marks changes that cannot be undone together', async () => {
		stubApi({
			publications: [
				() =>
					createError('revert_conflict', 409, {
						changes: [{ id: SOURCE_CHANGE, reason: 'invalid_result' }]
					})
			]
		});
		await openComparison();
		await openRevertDialog();
		await submit();

		await vi.waitFor(() => query('dialog[open] [role="alert"]'));
		const marked = findChange(SOURCE_CHANGE);
		expect(marked.checked).toBe(false);
		const reasonId = marked.getAttribute('aria-describedby') ?? '';
		expect(document.getElementById(reasonId)?.textContent).toContain('no longer be valid');
		expect(findChange(TEXT_CHANGE).checked).toBe(true);
		expect(goto).not.toHaveBeenCalled();
	});

	it('offers a retry when the changes cannot be loaded', async () => {
		stubApi({
			previews: [() => createError('unknown', 500), () => Response.json(createPreview())]
		});
		await openComparison();
		findButton('Choose changes to undo')?.click();
		await vi.waitFor(() => expect(findButton('Try again')).toBeDefined());

		findButton('Try again')?.click();

		await vi.waitFor(() => query('dialog[open] input[name="changes"]'));
	});

	it('explains when nothing can be undone and returns the focus', async () => {
		const preview = createPreview(HEAD_REVISION_ID, 'unchanged');
		preview.changes[1].status = 'unchanged';
		stubApi({ previews: [() => Response.json(preview)] });
		await openComparison();
		const opener = findButton('Choose changes to undo');
		opener?.focus();
		await userEvent.keyboard('{Enter}');

		await vi.waitFor(() =>
			expect(query('dialog[open]').textContent).toContain('None of these changes can be undone.')
		);
		expect(document.querySelector('dialog[open] button[type="submit"]')).toBeNull();
		await userEvent.keyboard('{Escape}');
		await vi.waitFor(() => expect(document.querySelector('dialog[open]')).toBeNull());
		expect(document.activeElement).toBe(opener);
	});

	it('fits a narrow screen', async () => {
		stubApi({});
		await openComparison(NARROW_WIDTH);
		expect(document.documentElement.scrollWidth).toBeLessThanOrEqual(NARROW_WIDTH);

		const dialog = await openRevertDialog();
		expect(dialog.scrollWidth).toBeLessThanOrEqual(dialog.clientWidth);
	});
});

describe('the comparison page', () => {
	it('links both versions, the neighbouring changes and another choice', async () => {
		signOutTestAccount();
		await openComparison(WIDTH, { to: createRevisionBody(HEAD_REVISION_ID, EDIT_REVISION_ID) });

		const links = Array.from(document.querySelectorAll('main a')).map((link) =>
			link.getAttribute('href')
		);
		expect(links).toContain('/articles/en/granite');
		expect(links).toContain(`/articles/en/granite/revisions/${PARENT_REVISION_ID}`);
		expect(links).toContain(
			`/articles/en/granite/compare?from=${ROOT_REVISION_ID}&to=${PARENT_REVISION_ID}`
		);
		expect(links).toContain(
			`/articles/en/granite/history?from=${PARENT_REVISION_ID}&to=${HEAD_REVISION_ID}`
		);
	});

	it.each([
		[
			'the same version',
			{ from: createRevisionBody(EDIT_REVISION_ID, null), changes: [] },
			'Same version'
		],
		['no differences', { changes: [] }, 'No differences'],
		['too many changes', { truncated: true }, 'This comparison is incomplete'],
		['the first version', { from: null }, 'This is the first version of the article']
	])('has a clear state for %s', async (_, overrides, text) => {
		signOutTestAccount();
		await openComparison(WIDTH, overrides);

		expect(query('.changes').textContent).toContain(text);
	});

	it('reveals long unchanged text and moves the focus there', async () => {
		signOutTestAccount();
		const unchanged = 'Feldspar and quartz crystals. '.repeat(40);
		await openComparison(WIDTH, {
			changes: [
				createChangeBody({
					text: [
						{ operation: 'insert', kind: 'text', text: 'New. ' },
						{ operation: 'equal', kind: 'text', text: unchanged }
					]
				})
			]
		});
		expect(query('.text-difference').textContent).not.toContain(unchanged.trim());

		const button = findButton('Show unchanged text');
		button?.focus();
		await userEvent.keyboard('{Enter}');

		await vi.waitFor(() =>
			expect(query('.text-difference').textContent).toContain(unchanged.trim())
		);
		expect(query('.text-difference').contains(document.activeElement)).toBe(true);
	});
});
