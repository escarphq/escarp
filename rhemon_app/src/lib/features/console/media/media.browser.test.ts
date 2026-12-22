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
import MediaModeration from './MediaModeration.svelte';

const PRIVATE_ID = '0198f2d0-0000-7000-8000-000000000901';
const PUBLIC_ID = '0198f2d0-0000-7000-8000-000000000902';
const LIST_PATH = '/api/v1/media/moderation';
const RESOLVE_PATH = '/api/v1/media/resolve';

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

let calls: ApiCall[];
let media: Record<string, unknown>[];
const initialRoute = appPage.route;

function createMedia(changes: Record<string, unknown> = {}) {
	return {
		id: PRIVATE_ID,
		owner: { id: '0198f2d0-0000-7000-8000-000000000201', username: 'grace' },
		status: 'ready',
		visibility: 'unpublished',
		released: false,
		created_at: '2026-12-20T10:00:00Z',
		removed_at: null,
		removal_reason: null,
		byte_size: 204_800,
		content_type: 'image/png',
		width: 640,
		height: 480,
		used_by: { revisions: 0, articles: 0, profiles: 0 },
		...changes
	};
}

function answerResolve(): ApiAnswer {
	return () =>
		Response.json({
			media: [
				{
					id: PUBLIC_ID,
					status: 'available',
					media: {
						id: PUBLIC_ID,
						status: 'ready',
						visibility: 'public',
						attribution: { license: 'cc-by-4.0', creator: 'Grace' },
						variants: [
							{
								name: 'small',
								url: `/api/v1/media/${PUBLIC_ID}/variants/small`,
								width: 320,
								height: 240,
								content_type: 'image/webp'
							}
						]
					}
				}
			]
		});
}

function serve(permissions: string[], answers: Record<string, ApiAnswer> = {}): void {
	calls = installFakeApi({
		'GET /api/v1/account/permissions': answerPermissions(permissions),
		[`GET ${LIST_PATH}`]: () => Response.json({ media, next_cursor: null }),
		[`GET ${RESOLVE_PATH}`]: answerResolve(),
		...answers
	});
}

beforeEach(() => {
	media = [];
	appPage.route = { id: '/console/media' };
});

afterEach(async () => {
	appPage.route = initialRoute;
	await closePage();
});

describe('media moderation', () => {
	it('is only offered with the permission to remove media', async () => {
		serve(['discussions.moderate']);
		await openConsolePage(1280, MediaModeration, {});

		await expect.element(page.getByText('No access')).toBeVisible();
		expect(calls.some(({ path }) => path.startsWith('/api/v1/media'))).toBe(false);
	});

	it('lists metadata and previews only public, ready media', async () => {
		media = [
			createMedia(),
			createMedia({
				id: PUBLIC_ID,
				visibility: 'public',
				released: true,
				used_by: { revisions: 2, articles: 1, profiles: 0 }
			})
		];
		serve(['media.remove']);
		await openConsolePage(320, MediaModeration, {});

		await expect.element(page.getByText(PRIVATE_ID)).toBeVisible();
		await expect.element(page.getByText('640 × 480 px').first()).toBeVisible();
		await expect.element(page.getByText('2 revisions in 1 article, 0 profiles')).toBeVisible();
		await vi.waitFor(() =>
			expect(document.querySelectorAll('img[src*="/variants/"]')).toHaveLength(1)
		);
		expect(document.querySelector(`img[src*="${PRIVATE_ID}"]`)).toBeNull();
		expect(
			calls.filter(({ path }) => path.startsWith(RESOLVE_PATH)).map(({ path }) => path)
		).toEqual([`${RESOLVE_PATH}?ids=${PUBLIC_ID}`]);
		expect(document.documentElement.scrollWidth).toBe(320);
	});

	it('removes media only with a reason and records the case reference', async () => {
		media = [createMedia()];
		serve(['media.remove'], {
			[`POST /api/v1/media/${PRIVATE_ID}/removal`]: () => {
				media = [
					createMedia({
						status: 'removed',
						removed_at: '2026-12-22T10:00:00Z',
						removal_reason: 'privacy'
					})
				];
				return new Response(null, { status: 204 });
			}
		});
		await openConsolePage(1280, MediaModeration, {});
		await userEvent.click(page.getByRole('button', { name: 'Remove media' }));
		const dialog = page.getByRole('dialog');
		await expect.element(dialog).toHaveAccessibleDescription(/cannot be undone/);
		await userEvent.click(dialog.getByRole('button', { name: 'Remove media' }));
		await expect.element(dialog.getByText(/Choose a reason for the removal\./)).toBeVisible();
		expect(listWrites(calls)).toEqual([]);

		await userEvent.selectOptions(dialog.getByLabelText('Reason'), 'Privacy');
		await userEvent.fill(dialog.getByLabelText('Case reference (optional)'), 'R-12');
		await userEvent.click(dialog.getByRole('button', { name: 'Remove media' }));

		await expect.element(page.getByText('The media was removed.')).toBeVisible();
		await expect.element(page.getByText('Reason for removal')).toBeVisible();
		await vi.waitFor(() => expect(document.activeElement?.textContent).toBe('Media'));
		expect(listWrites(calls)).toEqual([
			{
				method: 'POST',
				path: `/api/v1/media/${PRIVATE_ID}/removal`,
				csrfToken: CSRF_TOKEN,
				body: { reason: 'privacy', case_reference: 'R-12' }
			}
		]);
	});

	it('explains when the takedown register is missing', async () => {
		media = [createMedia()];
		serve(['media.remove'], {
			[`POST /api/v1/media/${PRIVATE_ID}/removal`]: () =>
				answerError(503, 'redaction_register_unavailable')
		});
		await openConsolePage(1280, MediaModeration, {});
		await userEvent.click(page.getByRole('button', { name: 'Remove media' }));
		const dialog = page.getByRole('dialog');
		await userEvent.selectOptions(dialog.getByLabelText('Reason'), 'Copyright');
		await userEvent.click(dialog.getByRole('button', { name: 'Remove media' }));

		await expect.element(dialog.getByText(/takedown register is not available/)).toBeVisible();
	});

	it('filters by owner and status', async () => {
		media = [createMedia()];
		serve(['media.remove']);
		await openConsolePage(1280, MediaModeration, {});
		await userEvent.click(page.getByRole('button', { name: 'Only media of grace' }));
		await userEvent.selectOptions(page.getByLabelText('Status'), 'Removed');

		await vi.waitFor(() =>
			expect(calls.map(({ path }) => path)).toContain(
				`${LIST_PATH}?limit=25&owner=0198f2d0-0000-7000-8000-000000000201&status=removed`
			)
		);
	});
});
