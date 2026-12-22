// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, describe, expect, it, vi } from 'vitest';
import { goto, invalidateAll } from '$app/navigation';
import { resolve } from '$app/paths';
import {
	ACCOUNT_NAME,
	TEST_AVATAR_COLOR,
	closePage,
	openPage,
	query,
	signInTestAccount,
	signOutTestAccount
} from '#lib/testing/page-harness.ts';
import RevisionHistory from './RevisionHistory.svelte';
import RevisionNotice from './RevisionNotice.svelte';

const WIDTH = 1280;
const ADDRESS = { language: 'en', slug: 'granite' };
const HEAD_REVISION_ID = '01a28e00-0000-7000-8000-000000000003';
const OLD_REVISION_ID = '01a28e00-0000-7000-8000-000000000002';
const SOURCE_REVISION_ID = '01a28e00-0000-7000-8000-000000000001';
const CSRF_TOKEN = 'csrf-token-value';
const CONFLICT_STATUS = 409;
const CREATED_STATUS = 201;
const ARTICLE_PATH = resolve('/articles/[[language=content_language]]/[slug]', ADDRESS);

const oldRevision = {
	id: OLD_REVISION_ID,
	parentId: null,
	author: { id: '0198f2d0-0000-7000-8000-000000000030', username: 'editor', kind: 'user' as const },
	summary: 'Describe the grain size',
	createdAt: '2026-11-05T09:15:00Z'
};

const restoredArticleBody = {
	id: '0198f2d0-0000-7000-8000-000000000010',
	slug: 'granite',
	language: 'en',
	title: 'Granite',
	revision: {
		id: HEAD_REVISION_ID,
		parent_id: OLD_REVISION_ID,
		author: null,
		summary: '',
		created_at: '2026-12-18T10:00:00Z'
	},
	document: {
		schema: 1,
		root: '0198f2d0-0000-7000-8000-000000000010',
		nodes: {},
		sources: {}
	}
};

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
	vi.mocked(invalidateAll).mockClear();
});

function stubSignedInApi(restoreResponse: () => Response) {
	signInTestAccount();
	const fetch = vi.fn((path: string, init?: RequestInit) => {
		if (init?.method === 'POST') return Promise.resolve(restoreResponse());
		if (path === '/api/v1/auth/session') {
			return Promise.resolve(Response.json({ csrf_token: CSRF_TOKEN }));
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

function findButton(name: string): HTMLButtonElement | undefined {
	return Array.from(document.querySelectorAll('button')).find(
		(button) => button.textContent.trim() === name
	);
}

function findLink(name: string): HTMLAnchorElement | undefined {
	return Array.from(document.querySelectorAll('a')).find(
		(link) => link.textContent.trim() === name
	);
}

async function openNotice(revision: Record<string, unknown> = oldRevision): Promise<void> {
	await openPage(WIDTH, RevisionNotice, {
		address: ADDRESS,
		revision: { ...oldRevision, ...revision },
		headRevisionId: HEAD_REVISION_ID
	});
}

async function openRestoreDialog(): Promise<HTMLDialogElement> {
	findButton('Restore this version')?.click();
	await vi.waitFor(() => expect(query('dialog[open]')).toBeInstanceOf(HTMLDialogElement));
	return query('dialog[open]') as HTMLDialogElement;
}

function submitRestore(summary?: string): void {
	if (summary !== undefined) {
		const input = query('dialog[open] input[name="summary"]') as HTMLInputElement;
		input.value = summary;
		input.dispatchEvent(new Event('input', { bubbles: true }));
	}
	query('dialog[open] button[type="submit"]').click();
}

describe('Restore this version', () => {
	it('opens a dialog with the selected version', async () => {
		stubSignedInApi(() => Response.json(restoredArticleBody, { status: CREATED_STATUS }));
		await openNotice();

		const dialog = await openRestoreDialog();

		expect(dialog.textContent).toContain('Restore this version?');
		expect(dialog.textContent).toContain('November 5, 2026, 09:15 UTC');
		expect(dialog.textContent).toContain('editor');
		expect(dialog.textContent).toContain('Describe the grain size');
		expect(dialog.querySelector('label')?.textContent).toContain('Edit summary (optional)');
	});

	it('sends the restore and then opens the article with fresh data', async () => {
		const fetch = stubSignedInApi(() =>
			Response.json(restoredArticleBody, { status: CREATED_STATUS })
		);
		await openNotice();
		await openRestoreDialog();

		submitRestore('Undo vandalism');

		await vi.waitFor(() =>
			expect(goto).toHaveBeenCalledWith(ARTICLE_PATH, { invalidateAll: true })
		);
		const restoreCall = fetch.mock.calls.find(([, init]) => init?.method === 'POST');
		expect(restoreCall?.[0]).toBe(
			`/api/v1/articles/en%3Agranite/revisions/${OLD_REVISION_ID}/restore`
		);
		expect(JSON.parse(restoreCall?.[1]?.body as string)).toEqual({
			base_revision_id: HEAD_REVISION_ID,
			summary: 'Undo vandalism'
		});
		const reloads = fetch.mock.calls.filter(([, init]) => init?.cache === 'reload');
		expect(reloads.length).toBeGreaterThan(0);
		const restoreIndex = fetch.mock.calls.indexOf(restoreCall as (typeof fetch.mock.calls)[number]);
		for (const reload of reloads) {
			expect(fetch.mock.calls.indexOf(reload)).toBeGreaterThan(restoreIndex);
		}
	});

	it('keeps the dialog open and links to the current version after a conflict', async () => {
		stubSignedInApi(() =>
			Response.json(
				{
					error: {
						code: 'revision_conflict',
						message: '',
						details: { head_revision_id: HEAD_REVISION_ID }
					}
				},
				{ status: CONFLICT_STATUS }
			)
		);
		await openNotice();
		const dialog = await openRestoreDialog();

		submitRestore();

		await vi.waitFor(() => query('dialog[open] [role="alert"]'));
		const alert = query('dialog[open] [role="alert"]');
		expect(alert.textContent).toContain('Someone published a newer version');
		const link = Array.from(alert.querySelectorAll('a')).find(
			(candidate) => candidate.textContent.trim() === 'Go to the current revision'
		);
		expect(link?.getAttribute('href')).toBe(ARTICLE_PATH);
		expect(dialog.hasAttribute('open')).toBe(true);
		expect(goto).not.toHaveBeenCalled();
	});

	it('reloads the current state after a conflict so that a retry uses the new head', async () => {
		const fetch = stubSignedInApi(() =>
			Response.json(
				{ error: { code: 'revision_conflict', message: '' } },
				{ status: CONFLICT_STATUS }
			)
		);
		await openNotice();
		await openRestoreDialog();

		submitRestore();

		await vi.waitFor(() => expect(invalidateAll).toHaveBeenCalled());
		expect(fetch.mock.calls.some(([, init]) => init?.cache === 'reload')).toBe(true);
		expect(goto).not.toHaveBeenCalled();
	});

	it('stays open when Escape is pressed while restoring', async () => {
		let answerRestore: (response: Response) => void = () => {};
		stubSignedInApi(() => Response.json({}));
		const pending = new Promise<Response>((resolve) => (answerRestore = resolve));
		const fetch = vi.mocked(globalThis.fetch);
		const answer = fetch.getMockImplementation();
		fetch.mockImplementation((path, init) =>
			init?.method === 'POST' ? pending : (answer?.(path, init) as Promise<Response>)
		);
		await openNotice();
		const dialog = await openRestoreDialog();

		submitRestore();
		await vi.waitFor(() =>
			expect(fetch.mock.calls.some(([, init]) => init?.method === 'POST')).toBe(true)
		);
		dialog.close();

		await vi.waitFor(() => expect(dialog.open).toBe(true));
		answerRestore(
			Response.json(
				{ error: { code: 'revision_is_current', message: '' } },
				{ status: CONFLICT_STATUS }
			)
		);
		await vi.waitFor(() => query('dialog[open] [role="alert"]'));
	});

	it('explains removed images without a link to the current version', async () => {
		stubSignedInApi(() =>
			Response.json(
				{
					error: {
						code: 'media_removed',
						message: '',
						details: { media_ids: ['a', 'b'] }
					}
				},
				{ status: CONFLICT_STATUS }
			)
		);
		await openNotice();
		await openRestoreDialog();

		submitRestore();

		await vi.waitFor(() => query('dialog[open] [role="alert"]'));
		const alert = query('dialog[open] [role="alert"]');
		expect(alert.textContent).toContain('contains 2 images that have been removed');
		expect(alert.querySelector('a')).toBeNull();
	});

	it('closes the dialog on Cancel without sending a restore', async () => {
		const fetch = stubSignedInApi(() =>
			Response.json(restoredArticleBody, { status: CREATED_STATUS })
		);
		await openNotice();
		await openRestoreDialog();

		findButton('Cancel')?.click();

		await vi.waitFor(() => expect(document.querySelector('dialog[open]')).toBeNull());
		expect(fetch.mock.calls.some(([, init]) => init?.method === 'POST')).toBe(false);
	});

	it('is not offered to signed-out readers', async () => {
		signOutTestAccount();
		await openNotice();

		expect(findButton('Restore this version')).toBeUndefined();
	});

	it('is not offered on the current revision', async () => {
		signInTestAccount();
		await openNotice({ id: HEAD_REVISION_ID });

		expect(findButton('Restore this version')).toBeUndefined();
	});

	it('is offered on an old revision to signed-in readers', async () => {
		signInTestAccount();
		await openNotice();

		expect(findButton('Restore this version')).toBeDefined();
	});
});

describe('restored revisions', () => {
	const restoredFrom = {
		revisionId: SOURCE_REVISION_ID,
		createdAt: '2026-10-01T07:00:00Z'
	};
	const restoredLinkName = 'Restored from the version of October 1, 2026, 07:00 UTC';

	it('link to the restored version in the notice', async () => {
		signInTestAccount();
		await openNotice({ restoredFrom });

		expect(findLink(restoredLinkName)?.getAttribute('href')).toBe(
			resolve('/articles/[[language=content_language]]/[slug]/revisions/[revision]', {
				...ADDRESS,
				revision: SOURCE_REVISION_ID
			})
		);
	});

	it('link to the restored version in the history instead of a missing summary', async () => {
		signInTestAccount();
		await openPage(WIDTH, RevisionHistory, {
			page: {
				headRevisionId: HEAD_REVISION_ID,
				slug: 'granite',
				language: 'en',
				title: 'Granite',
				revisions: [{ ...oldRevision, id: HEAD_REVISION_ID, summary: '', restoredFrom }],
				nextCursor: null
			},
			isFirstPage: true
		});

		expect(findLink(restoredLinkName)?.getAttribute('href')).toContain(SOURCE_REVISION_ID);
		expect(document.body.textContent).not.toContain('No edit summary');
	});
});
