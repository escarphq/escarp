// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, describe, expect, it, vi } from 'vitest';
import { page, userEvent } from 'vitest/browser';
import ArticleTabs from '#lib/features/articles/ArticleTabs.svelte';
import {
	answerError,
	installFakeApi,
	type ApiAnswer
} from '#lib/features/console/testing/fake-api.ts';
import { closePage, openPage, signOutTestAccount } from '#lib/testing/page-harness.ts';

const PATH = '/api/v1/account/restriction';

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

async function openAnyPage(width: number, answer: ApiAnswer) {
	const calls = installFakeApi({ [`GET ${PATH}`]: answer });
	await openPage(width, ArticleTabs, { address: { slug: 'granite' }, active: null });
	await vi.waitFor(() => expect(calls.map(({ path }) => path)).toContain(PATH));
}

afterEach(closePage);

describe('the notice for a restricted account', () => {
	it('shows reason, end and what is still possible', async () => {
		await openAnyPage(320, () =>
			Response.json({
				restriction: {
					id: '1',
					reason: 'Repeated vandalism',
					created_at: '2026-12-20T10:00:00Z',
					expires_at: '2099-12-24T17:00:00Z'
				}
			})
		);

		await expect
			.element(page.getByText(/Your account is restricted until December 24, 2099/))
			.toBeVisible();
		await expect.element(page.getByText('Reason: Repeated vandalism')).toBeVisible();
		await userEvent.click(page.getByText('What you can still do'));
		await expect.element(page.getByText(/You can still read everything/)).toBeVisible();
		expect(document.documentElement.scrollWidth).toBe(320);
	});

	it.each([
		['an unrestricted account', () => Response.json({ restriction: null })],
		['an API without restrictions', () => answerError(404, 'not_found')]
	])('shows nothing for %s', async (_, answer) => {
		await openAnyPage(1280, answer);
		await new Promise((resolve) => setTimeout(resolve, 100));

		expect(document.querySelector('aside')).toBeNull();
	});

	it('does not ask while signed out', async () => {
		signOutTestAccount();
		const paths: string[] = [];
		const answerSignedOut = globalThis.fetch;
		vi.stubGlobal('fetch', (input: string, init?: RequestInit) => {
			paths.push(input);
			return answerSignedOut(input, init);
		});
		await openPage(1280, ArticleTabs, { address: { slug: 'granite' }, active: null });

		expect(paths).not.toContain(PATH);
	});
});
