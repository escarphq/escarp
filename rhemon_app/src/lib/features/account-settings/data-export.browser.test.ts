// SPDX-License-Identifier: AGPL-3.0-only

import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { page } from 'vitest/browser';
import { closePage, openPage, signInTestAccount } from '#lib/testing/page-harness.ts';
import DataExport from './DataExport.svelte';

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

const EXPORT = '{"format":"rhemon-account-export"}';
const PHONE_WIDTH = 320;

const requestExport = vi.fn<typeof fetch>();
const saved = vi.fn<(name: string, content: Promise<string>) => void>();

beforeEach(async () => {
	const files = new Map<string, Blob>();
	signInTestAccount();
	vi.spyOn(URL, 'createObjectURL').mockImplementation((file) => {
		files.set('blob:export', file as Blob);
		return 'blob:export';
	});
	vi.spyOn(HTMLAnchorElement.prototype, 'click').mockImplementation(function (
		this: HTMLAnchorElement
	) {
		saved(this.download, files.get(this.href)?.text() ?? Promise.resolve(''));
	});
	await openPage(PHONE_WIDTH, DataExport, { username: 'ada' });
	vi.stubGlobal('fetch', requestExport);
});

afterEach(async () => {
	await closePage();
	vi.unstubAllGlobals();
	vi.restoreAllMocks();
	requestExport.mockReset();
	saved.mockReset();
});

const downloadButton = page.getByRole('button', { name: 'Download your data' });

it('saves the export under a name that contains the username', async () => {
	requestExport.mockResolvedValue(new Response(EXPORT));

	await downloadButton.click();

	await expect.element(page.getByText(/handed to your browser/)).toBeVisible();
	expect(requestExport.mock.calls[0][0]).toBe('/api/v1/account/export');
	expect(saved.mock.calls[0][0]).toBe('rhemon-export-ada.json');
	await expect(saved.mock.calls[0][1]).resolves.toBe(EXPORT);
	expect(document.documentElement.scrollWidth).toBeLessThanOrEqual(PHONE_WIDTH);
});

it('explains the limit and saves nothing', async () => {
	requestExport.mockResolvedValue(
		Response.json(
			{ error: { code: 'rate_limited', message: '' } },
			{ status: 429, headers: { 'Retry-After': '1800' } }
		)
	);

	await downloadButton.click();

	await expect.element(page.getByText('Your data could not be exported')).toBeVisible();
	await expect.element(page.getByText(/30 minutes/)).toBeVisible();
	expect(saved).not.toHaveBeenCalled();
});

it('saves nothing when the download breaks off', async () => {
	const broken = new ReadableStream<Uint8Array>({
		start(controller) {
			controller.enqueue(new TextEncoder().encode('{"format"'));
			controller.error(new Error('closed'));
		}
	});
	requestExport.mockResolvedValue(new Response(broken));

	await downloadButton.click();

	await expect.element(page.getByText('Your data could not be exported')).toBeVisible();
	await expect.element(downloadButton).toBeEnabled();
	expect(saved).not.toHaveBeenCalled();
});
