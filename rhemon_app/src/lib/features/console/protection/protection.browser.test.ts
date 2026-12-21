// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page, userEvent } from 'vitest/browser';
import { closePage } from '#lib/testing/page-harness.ts';
import { openConsolePage } from '../testing/console-page.ts';
import {
	answerError,
	answerPermissions,
	installFakeApi,
	listWrites,
	type ApiAnswer,
	type ApiCall
} from '../testing/fake-api.ts';
import ArticleProtectionDetails from './ArticleProtectionDetails.svelte';
import ProtectionOverview from './ProtectionOverview.svelte';

const ARTICLE_ID = '0193f1a0-0000-7000-8000-000000000010';
const PROTECTION_PATH = `/api/v1/articles/${ARTICLE_ID}/protection`;
const ARTICLE = {
	id: ARTICLE_ID,
	language: 'en',
	slug: 'granite',
	title: 'Granite',
	title_redacted: false,
	text_kind: 'article'
};
const EXPIRES_AT = '2099-12-24T17:00:30Z';

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

let calls: ApiCall[];
let entries: Record<string, unknown>[];

function createEntry(changes: Record<string, unknown> = {}) {
	return {
		id: 'p1',
		reason: 'Edit war',
		internal_note: 'Case 12',
		created_by: null,
		created_at: '2026-12-20T10:00:00Z',
		expires_at: null,
		ended_by: null,
		ended_at: null,
		end_kind: null,
		...changes
	};
}

function answerState(): Response {
	const active = entries.find(({ end_kind: endKind }) => endKind === null);
	return Response.json({
		article: ARTICLE,
		protection: active
			? {
					id: active.id,
					reason: active.reason,
					created_at: active.created_at,
					expires_at: active.expires_at
				}
			: null,
		can_edit: true
	});
}

function serve(answers: Record<string, ApiAnswer> = {}): void {
	calls = installFakeApi({
		'GET /api/v1/account/permissions': answerPermissions(['articles.protect']),
		[`GET ${PROTECTION_PATH}`]: answerState,
		[`GET ${PROTECTION_PATH}s`]: () =>
			Response.json({ article: ARTICLE, protections: entries, next_cursor: null }),
		'GET /api/v1/protections': () =>
			Response.json({
				protections: entries.map((entry) => ({ ...entry, article: ARTICLE })),
				next_cursor: null
			}),
		...answers
	});
}

beforeEach(() => {
	entries = [];
});

afterEach(closePage);

describe('protecting an article', () => {
	it('protects, changes and lifts', async () => {
		serve({
			[`PUT ${PROTECTION_PATH}`]: ({ body }) => {
				entries = [
					createEntry({ id: `p${entries.length + 1}`, ...(body as Record<string, unknown>) }),
					...entries.map((entry) => ({
						...entry,
						ended_at: '2026-12-21T10:00:00Z',
						end_kind: 'replaced'
					}))
				];
				return Response.json({});
			},
			[`DELETE ${PROTECTION_PATH}`]: () => {
				entries = entries.map((entry) => ({
					...entry,
					ended_at: '2026-12-21T11:00:00Z',
					end_kind: entry.end_kind ?? 'lifted'
				}));
				return new Response(null, { status: 204 });
			}
		});
		await openConsolePage(1280, ArticleProtectionDetails, { article: ARTICLE_ID });
		await expect.element(page.getByText('This article is not protected.')).toBeVisible();

		await userEvent.click(page.getByRole('button', { name: 'Protect article' }));
		await userEvent.selectOptions(page.getByLabelText('Duration'), 'unlimited');
		await userEvent.fill(page.getByLabelText('Reason'), 'Edit war');
		await userEvent.click(page.getByRole('button', { name: 'Protect article' }));
		await expect.element(page.getByText('The article is now protected.')).toBeVisible();
		await expect
			.element(page.getByText('This article is protected without an end date.'))
			.toBeVisible();

		await userEvent.click(page.getByRole('button', { name: 'Change protection' }));
		await expect.element(page.getByLabelText('Reason')).toHaveValue('Edit war');
		await expect.element(page.getByLabelText('Duration')).toHaveValue('unlimited');
		await userEvent.fill(page.getByLabelText('Reason'), 'Repeated edit war');
		await userEvent.click(page.getByRole('button', { name: 'Change protection' }));
		await expect.element(page.getByText('The protection was changed.')).toBeVisible();
		await expect.element(page.getByText('Replaced', { exact: true }).first()).toBeVisible();

		await userEvent.click(page.getByRole('button', { name: 'Lift protection' }));
		await userEvent.click(
			page.getByRole('dialog').getByRole('button', { name: 'Lift protection' })
		);
		await expect.element(page.getByText('The protection was lifted.')).toBeVisible();
		await expect.element(page.getByText('This article is not protected.')).toBeVisible();
		expect(listWrites(calls).map(({ method, body }) => [method, body])).toEqual([
			['PUT', { reason: 'Edit war', internal_note: null, expires_at: null }],
			['PUT', { reason: 'Repeated edit war', internal_note: null, expires_at: null }],
			['DELETE', undefined]
		]);
	});

	it('keeps an unchanged end to the second and shows field errors of the server', async () => {
		entries = [createEntry({ expires_at: EXPIRES_AT })];
		serve({
			[`PUT ${PROTECTION_PATH}`]: () => answerError(400, 'invalid_protection', { field: 'reason' })
		});
		await openConsolePage(320, ArticleProtectionDetails, { article: ARTICLE_ID });

		await userEvent.click(page.getByRole('button', { name: 'Change protection' }));
		await expect.element(page.getByLabelText('Internal note (optional)')).toHaveValue('Case 12');
		await userEvent.click(page.getByRole('button', { name: 'Change protection' }));

		await expect.element(page.getByText(/Shorten the reason/)).toBeVisible();
		expect(listWrites(calls).at(0)?.body).toMatchObject({ expires_at: EXPIRES_AT });
		expect(document.documentElement.scrollWidth).toBe(320);
	});

	it('says when the article does not exist', async () => {
		serve({ [`GET ${PROTECTION_PATH}`]: () => answerError(404, 'not_found') });
		await openConsolePage(1280, ArticleProtectionDetails, { article: ARTICLE_ID });

		await expect.element(page.getByText('The article does not exist.')).toBeVisible();
	});
});

describe('the protection area', () => {
	it('lists protected articles and still opens an address without search', async () => {
		entries = [createEntry({ expires_at: EXPIRES_AT })];
		serve({
			'GET /api/v1/search': () => answerError(503, 'search_not_configured')
		});
		await openConsolePage(320, ProtectionOverview, {});

		await expect.element(page.getByRole('link', { name: 'Granite' })).toBeVisible();
		await userEvent.fill(page.getByLabelText('Title or address'), 'Granite rocks');
		await userEvent.click(page.getByRole('button', { name: 'Search articles' }));
		await expect.element(page.getByText('The article search is not available')).toBeVisible();
		expect(document.documentElement.scrollWidth).toBe(320);

		await userEvent.selectOptions(page.getByLabelText('Show'), 'all');
		await vi.waitFor(() =>
			expect(calls.map(({ path }) => path)).toContain('/api/v1/protections?limit=25&state=all')
		);
	});
});
