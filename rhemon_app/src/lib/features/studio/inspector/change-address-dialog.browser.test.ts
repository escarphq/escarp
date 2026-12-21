// SPDX-License-Identifier: AGPL-3.0-only

import { mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page } from 'vitest/browser';
import { ADA, failWith, FakeDraftServer } from '../drafts/fake-services.ts';
import {
	PublishedAddress,
	type PublishedAddressOptions
} from '../session/published-address.svelte.ts';
import PublishedAddressFields from './PublishedAddressFields.svelte';

const ARTICLE = { id: 'article-1', slug: 'berlin', title: 'Berlin', language: 'de' };

const changeSlug = vi.fn<PublishedAddressOptions['changeSlug']>();
const dialog = page.getByRole('dialog');
const open = page.getByRole('button', { name: 'Change address…' });
const address = page.getByLabelText('Address', { exact: true });
const reason = page.getByLabelText('Reason for the new address');
const submit = page.getByRole('button', { name: 'Change address', exact: true });
const alert = page.getByRole('alert');

let mounted: Record<string, unknown> | undefined;

function describeUrl(path: string): string {
	return new URL(path, location.href).href;
}

function mountFields(language = ARTICLE.language) {
	mounted = mount(PublishedAddressFields, {
		target: document.body,
		props: {
			address: new PublishedAddress({
				article: { ...ARTICLE, language },
				loadCredentials: new FakeDraftServer().loadCredentials,
				readAccount: () => ADA,
				changeLanguage: vi.fn(),
				changeSlug,
				refreshArticle: () => Promise.resolve(undefined)
			})
		}
	});
}

async function enterChange(slug: string): Promise<void> {
	mountFields();
	await open.click();
	await address.fill(slug);
	await reason.fill('More specific');
}

beforeEach(() => void changeSlug.mockReset().mockResolvedValue({ ok: true }));

afterEach(async () => {
	if (mounted) await unmount(mounted);
	mounted = undefined;
});

describe('changing the address of a published article', () => {
	it('shows the current and the new address and takes the new one over', async () => {
		mountFields();
		await expect.element(page.getByText('/articles/de/berlin', { exact: true })).toBeVisible();
		await open.click();
		await expect.element(address).toHaveFocus();
		await expect.element(address).toHaveValue('berlin');
		await expect.element(page.getByText(describeUrl('/articles/de/berlin'))).toBeVisible();
		await expect.element(submit).toBeDisabled();
		await address.fill(' berlin-city ');
		await expect.element(page.getByText(describeUrl('/articles/de/berlin-city'))).toBeVisible();
		await reason.fill(' More specific ');
		await submit.click();
		await expect.element(dialog).not.toBeInTheDocument();
		expect(changeSlug).toHaveBeenCalledExactlyOnceWith(expect.anything(), 'article-1', {
			slug: 'berlin-city',
			expectedSlug: 'berlin',
			expectedLanguage: 'de',
			reason: 'More specific'
		});
		await expect.element(page.getByText('/articles/de/berlin-city', { exact: true })).toBeVisible();
	});

	it('requires a reason of at most 200 characters', async () => {
		mountFields();
		await open.click();
		await address.fill('berlin-city');
		await submit.click();
		await expect.element(reason).toHaveAccessibleDescription('Explain why the address changes.');
		await expect.element(reason).toHaveFocus();
		await expect.element(reason).toHaveAttribute('maxlength', '200');
		expect(changeSlug).not.toHaveBeenCalled();
	});

	it.each([
		['', 'Enter an address for the article.'],
		['Berlin City', 'Use lowercase letters, digits and single hyphens between them.'],
		['a'.repeat(101), 'Use at most 100 characters.'],
		['01a28861-2eb4-7eae-969b-b9d355036e99', 'An address must not look like an article ID.'],
		['01a288612eb47eae969bb9d355036e99', 'An address must not look like an article ID.']
	])('explains why %j is not possible', async (slug, problem) => {
		await enterChange(slug);
		await submit.click();
		await expect.element(address).toHaveAccessibleDescription(problem);
		await expect.element(address).toHaveFocus();
		expect(changeSlug).not.toHaveBeenCalled();
	});

	it('asks for another address when the entered one is taken', async () => {
		changeSlug.mockResolvedValueOnce({ ok: false, failure: failWith(409, 'slug_taken') });
		await enterChange('berlin-city');
		await submit.click();
		await expect.element(alert).toMatchTextContent(/uses this address or used it before/);
		await expect.element(address).toHaveAccessibleDescription('Already taken in German.');
		await expect.element(submit).toBeDisabled();
		await address.fill('berlin-capital');
		await expect.element(alert).not.toBeInTheDocument();
		await submit.click();
		await expect.element(dialog).not.toBeInTheDocument();
		expect(changeSlug).toHaveBeenLastCalledWith(
			expect.anything(),
			'article-1',
			expect.objectContaining({ slug: 'berlin-capital', reason: 'More specific' })
		);
	});

	it.each([
		[{ kind: 'unreachable' } as const, /it is unclear whether the change was made/],
		[failWith(429, 'article_address_limit', undefined, 7200), /2 hours, or return to one of its/],
		[failWith(429, 'rate_limited', undefined, 7200), /too often. Try again in 2 hours/],
		[failWith(409, 'language_conflict', { current_language: 'fr' }), /changed to French/],
		[failWith(409, 'slug_conflict', { current_slug: 'berlin-old' }), /\/articles\/de\/berlin-old/]
	])('keeps every input after %j', async (failure, notice) => {
		changeSlug.mockResolvedValueOnce({ ok: false, failure });
		await enterChange('berlin-city');
		await submit.click();
		await expect.element(alert).toMatchTextContent(notice);
		await expect.element(address).toHaveValue('berlin-city');
		await expect.element(reason).toHaveValue('More specific');
		await submit.click();
		await expect.element(dialog).not.toBeInTheDocument();
	});

	it('needs a language first', async () => {
		mountFields('');
		await expect.element(page.getByText('/articles/berlin', { exact: true })).toBeVisible();
		await expect.element(open).not.toBeInTheDocument();
		await expect
			.element(page.getByText('Set the language of the article first to change its address.'))
			.toBeVisible();
	});
});
