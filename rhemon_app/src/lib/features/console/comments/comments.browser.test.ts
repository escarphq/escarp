// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page, userEvent } from 'vitest/browser';
import { page as appPage } from '$app/state';
import { closePage } from '#lib/testing/page-harness.ts';
import { openConsolePage } from '../testing/console-page.ts';
import {
	answerError,
	answerPermissions,
	CSRF_TOKEN,
	installFakeApi,
	listWrites,
	type ApiAnswer,
	type ApiCall
} from '../testing/fake-api.ts';
import CommentModeration from './CommentModeration.svelte';

const VISIBLE_ID = '0198f2d0-0000-7000-8000-000000000701';
const REMOVED_ID = '0198f2d0-0000-7000-8000-000000000702';
const AUTHOR_ID = '0198f2d0-0000-7000-8000-000000000201';
const LIST_PATH = '/api/v1/comments';

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

let calls: ApiCall[];
let comments: Record<string, unknown>[];
const initialRoute = appPage.route;

function createComment(changes: Record<string, unknown> = {}) {
	return {
		id: VISIBLE_ID,
		article: {
			id: '0198f2d0-0000-7000-8000-000000000801',
			language: 'en',
			slug: 'ada-lovelace',
			title: 'Ada Lovelace',
			title_redacted: false,
			text_kind: 'encyclopedic'
		},
		parent_id: null,
		author: { id: AUTHOR_ID, username: 'mallory' },
		created_at: '2026-12-20T10:00:00Z',
		edited_at: null,
		state: 'visible',
		deleted: null,
		deleted_at: null,
		excerpt: 'Buy cheap watches',
		excerpt_truncated: true,
		...changes
	};
}

function createRemovedComment(changes: Record<string, unknown> = {}) {
	return createComment({
		id: REMOVED_ID,
		state: 'removed',
		deleted: 'moderator',
		deleted_at: '2026-12-21T10:00:00Z',
		excerpt: 'Leaked private text',
		excerpt_truncated: false,
		...changes
	});
}

function serve(permissions: string[], answers: Record<string, ApiAnswer> = {}): void {
	calls = installFakeApi({
		'GET /api/v1/account/permissions': answerPermissions(permissions),
		[`GET ${LIST_PATH}`]: () => Response.json({ comments, next_cursor: null }),
		...answers
	});
}

beforeEach(() => {
	comments = [];
	appPage.route = { id: '/console/comments' };
});

afterEach(async () => {
	appPage.route = initialRoute;
	await closePage();
});

describe('comment moderation', () => {
	it('is only offered with the permission to moderate discussions', async () => {
		serve(['media.remove']);
		await openConsolePage(1280, CommentModeration, {});

		await expect.element(page.getByText('No access')).toBeVisible();
		expect(calls.some(({ path }) => path.startsWith(LIST_PATH))).toBe(false);
	});

	it('shows excerpts of visible comments only and never a removed title', async () => {
		comments = [
			createComment(),
			createRemovedComment({
				article: { ...createComment().article, title: 'Secret title', title_redacted: true }
			})
		];
		serve(['discussions.moderate']);
		await openConsolePage(320, CommentModeration, {});

		await expect.element(page.getByText(/^Buy cheap watches/)).toBeVisible();
		await expect.element(page.getByRole('link', { name: 'Ada Lovelace' })).toBeVisible();
		await expect.element(page.getByRole('link', { name: 'Title removed' })).toBeVisible();
		expect(page.getByText('Leaked private text').elements()).toEqual([]);
		expect(page.getByText('Secret title').elements()).toEqual([]);
		await expect
			.element(page.getByRole('button', { name: /^Restore: comment by mallory/ }))
			.toBeVisible();
		expect(document.documentElement.scrollWidth).toBe(320);
	});

	it('removes a comment after a confirmation and reloads the list', async () => {
		comments = [createComment()];
		serve(['discussions.moderate'], {
			[`POST ${LIST_PATH}/${VISIBLE_ID}/removal`]: () => {
				comments = [createRemovedComment({ id: VISIBLE_ID })];
				return Response.json({});
			}
		});
		await openConsolePage(1280, CommentModeration, {});
		await userEvent.click(page.getByRole('button', { name: /^Remove: comment by mallory/ }));
		const dialog = page.getByRole('dialog');
		await expect.element(dialog).toHaveAccessibleDescription(/neutral note/);

		await userEvent.click(dialog.getByRole('button', { name: 'Remove comment' }));

		await expect.element(page.getByText('The comment was removed.')).toBeVisible();
		await vi.waitFor(() => expect(document.activeElement?.textContent).toBe('Comments'));
		await vi.waitFor(() => expect(page.getByText(/^Buy cheap watches/).elements()).toEqual([]));
		expect(listWrites(calls)).toEqual([
			{
				method: 'POST',
				path: `${LIST_PATH}/${VISIBLE_ID}/removal`,
				csrfToken: CSRF_TOKEN,
				body: { erase: false }
			}
		]);
	});

	it('loads the removed text only when it is asked for', async () => {
		comments = [createRemovedComment()];
		serve(['discussions.moderate'], {
			[`GET ${LIST_PATH}/${REMOVED_ID}/moderation`]: () =>
				Response.json({
					body: [{ type: 'paragraph', content: [{ type: 'text', text: 'Original words' }] }]
				})
		});
		await openConsolePage(1280, CommentModeration, {});
		const show = page.getByRole('button', { name: 'Show removed text' });
		await expect.element(show).toBeVisible();
		expect(calls.some(({ path }) => path.endsWith('/moderation'))).toBe(false);

		await userEvent.click(show);

		const text = page.getByRole('region', { name: 'Removed text' });
		await expect.element(text.getByText('Original words')).toBeVisible();
		await expect
			.element(page.getByRole('button', { name: 'Hide removed text' }))
			.toHaveAttribute('aria-expanded', 'true');
		expect(calls.filter(({ path }) => path.endsWith('/moderation'))).toHaveLength(1);
	});

	it('explains a refused restoration and reloads the list', async () => {
		comments = [createRemovedComment()];
		serve(['discussions.moderate'], {
			[`DELETE ${LIST_PATH}/${REMOVED_ID}/removal`]: () => answerError(409, 'comment_erased')
		});
		await openConsolePage(1280, CommentModeration, {});
		await userEvent.click(page.getByRole('button', { name: /^Restore: comment by mallory/ }));
		const dialog = page.getByRole('dialog');
		await userEvent.click(dialog.getByRole('button', { name: 'Restore' }));

		await expect.element(dialog.getByText('The text of this comment was erased.')).toBeVisible();
		await vi.waitFor(() =>
			expect(calls.filter(({ path }) => path.startsWith(`${LIST_PATH}?`))).toHaveLength(2)
		);
	});

	it('filters by author and by article', async () => {
		comments = [createComment()];
		serve(['discussions.moderate']);
		await openConsolePage(1280, CommentModeration, {});
		await userEvent.click(page.getByRole('button', { name: 'Only comments by mallory' }));
		await expect.element(page.getByRole('button', { name: 'Show all authors' })).toBeVisible();

		await userEvent.fill(page.getByLabelText('Article'), 'https://rhemon.example/help');
		await userEvent.click(page.getByRole('button', { name: 'Show', exact: true }));
		await expect.element(page.getByText(/Paste the link of an article/)).toBeVisible();

		await userEvent.fill(page.getByLabelText('Article'), '/articles/en/ada-lovelace');
		await userEvent.click(page.getByRole('button', { name: 'Show', exact: true }));
		await vi.waitFor(() =>
			expect(calls.map(({ path }) => path)).toContain(
				`${LIST_PATH}?limit=25&article=en%3Aada-lovelace&author=${AUTHOR_ID}`
			)
		);
	});
});
