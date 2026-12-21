// SPDX-License-Identifier: AGPL-3.0-only

import { mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page } from 'vitest/browser';
import { ADA, failWith, FakeDraftServer } from '../drafts/fake-services.ts';
import {
	PublishedAddress,
	type PublishedAddressOptions
} from '../session/published-address.svelte.ts';
import ChangeLanguageDialog from './ChangeLanguageDialog.svelte';

const ARTICLE = { id: 'article-1', slug: 'berlin', title: 'Berlin', language: 'en' };
const TAKEN = { ok: false, failure: failWith(409, 'slug_taken') } as const;

const changeLanguage = vi.fn<PublishedAddressOptions['changeLanguage']>();
const onclose = vi.fn();
const address = page.getByLabelText('Address', { exact: true });
const reason = page.getByLabelText('Reason for the new address');
const language = page.getByRole('combobox');
const submit = page.getByRole('button', { name: 'Change to German' });

let mounted: Record<string, unknown> | undefined;

function describeUrl(path: string): string {
	return new URL(path, location.href).href;
}

async function openTakenAddress(): Promise<void> {
	changeLanguage.mockResolvedValueOnce(TAKEN);
	await language.selectOptions('de');
	await submit.click();
	await expect.element(address).toBeVisible();
}

beforeEach(() => {
	changeLanguage.mockReset().mockResolvedValue({ ok: true });
	onclose.mockReset();
	mounted = mount(ChangeLanguageDialog, {
		target: document.body,
		props: {
			address: new PublishedAddress({
				article: ARTICLE,
				loadCredentials: new FakeDraftServer().loadCredentials,
				readAccount: () => ADA,
				changeLanguage,
				changeSlug: vi.fn(),
				refreshArticle: () => Promise.resolve(undefined)
			}),
			onclose
		}
	});
});

afterEach(async () => {
	if (mounted) await unmount(mounted);
	mounted = undefined;
});

describe('changing the language of a published article', () => {
	it('keeps the address and shows where the article will be', async () => {
		await language.selectOptions('de');
		await expect.element(page.getByText(describeUrl('/articles/de/berlin'))).toBeVisible();
		await expect.element(address).not.toBeInTheDocument();
		await expect.element(reason).not.toBeInTheDocument();
		await submit.click();
		await vi.waitFor(() => expect(onclose).toHaveBeenCalled());
		expect(changeLanguage).toHaveBeenCalledExactlyOnceWith(expect.anything(), 'article-1', {
			language: 'de',
			expectedLanguage: 'en'
		});
	});

	it('asks for another address when the current one is taken', async () => {
		await openTakenAddress();
		expect(onclose).not.toHaveBeenCalled();
		await expect.element(page.getByRole('alert')).toMatchTextContent(/^Nothing was changed/);
		await expect.element(address).toHaveValue('berlin');
		await expect.element(address).toHaveFocus();
		await expect.element(address).toHaveAccessibleDescription('Already taken in German.');
		await expect.element(submit).toBeDisabled();

		await address.fill('berlin-city');
		await expect.element(page.getByRole('alert')).not.toBeInTheDocument();
		await expect.element(page.getByText(describeUrl('/articles/de/berlin-city'))).toBeVisible();
		await submit.click();
		await expect.element(reason).toHaveAccessibleDescription('Explain why the address changes.');
		await expect.element(reason).toHaveFocus();
		expect(changeLanguage).toHaveBeenCalledTimes(1);

		await reason.fill('  The German address is taken ');
		await submit.click();
		await vi.waitFor(() => expect(onclose).toHaveBeenCalled());
		expect(changeLanguage).toHaveBeenLastCalledWith(expect.anything(), 'article-1', {
			language: 'de',
			expectedLanguage: 'en',
			address: {
				slug: 'berlin-city',
				expectedSlug: 'berlin',
				reason: 'The German address is taken'
			}
		});
	});

	it('limits the reason to 200 characters', async () => {
		await openTakenAddress();
		await address.fill('berlin-city');
		await expect.element(reason).toHaveAttribute('maxlength', '200');
	});

	it('refuses an address in the wrong format before asking the server', async () => {
		await openTakenAddress();
		await address.fill('Berlin City');
		await reason.fill('Taken');
		await submit.click();
		await expect.element(address).toHaveAttribute('aria-invalid', 'true');
		expect(changeLanguage).toHaveBeenCalledTimes(1);
	});

	it.each([
		[{ kind: 'unreachable' } as const, /it is unclear whether the change was made/],
		[failWith(409, 'slug_taken'), /another article in German uses this address or used it before/],
		[
			failWith(429, 'article_address_limit', undefined, 7200),
			/^Nothing was changed\. This article.*2 hours/
		],
		[failWith(409, 'language_conflict', { current_language: 'fr' }), /changed to French/],
		[failWith(409, 'slug_conflict', { current_slug: 'berlin-old' }), /\/articles\/en\/berlin-old/]
	])('stays open with every input after %j', async (failure, notice) => {
		await openTakenAddress();
		await address.fill('berlin-city');
		await reason.fill('Taken');
		changeLanguage.mockResolvedValueOnce({ ok: false, failure });
		await submit.click();
		await expect.element(page.getByRole('alert')).toMatchTextContent(notice);
		expect(onclose).not.toHaveBeenCalled();
		await expect.element(language).toHaveValue('de');
		await expect.element(address).toHaveValue('berlin-city');
		await expect.element(reason).toHaveValue('Taken');
	});

	it('offers the original address again for another language', async () => {
		await openTakenAddress();
		await language.selectOptions('fr');
		await page.getByRole('button', { name: 'Change to French' }).click();
		await vi.waitFor(() => expect(onclose).toHaveBeenCalled());
		expect(changeLanguage).toHaveBeenLastCalledWith(expect.anything(), 'article-1', {
			language: 'fr',
			expectedLanguage: 'en'
		});
	});

	it('links the existing version when the language already has one', async () => {
		changeLanguage.mockResolvedValueOnce({
			ok: false,
			failure: failWith(409, 'translation_exists', { article_id: 'article-9' })
		});
		await language.selectOptions('de');
		await submit.click();
		const existing = page.getByRole('link', { name: 'a version in that language' });
		await expect.element(existing).toHaveAttribute('href', '/articles/article-9');
		await expect.element(existing).toHaveAttribute('target', '_blank');
		await expect
			.element(page.getByRole('alert'))
			.toMatchTextContent(/^Nothing was changed, because this article already has/);
		expect(onclose).not.toHaveBeenCalled();
		expect(changeLanguage).toHaveBeenCalledTimes(1);
		await expect.element(language).toHaveValue('de');
		await expect.element(address).not.toBeInTheDocument();
		await expect.element(submit).toBeEnabled();
		await expect.element(page.getByText('From English to German.')).toBeVisible();
	});
});
