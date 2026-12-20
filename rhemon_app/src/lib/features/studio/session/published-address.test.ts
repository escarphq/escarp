// SPDX-License-Identifier: AGPL-3.0-only

import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { Account } from '#lib/features/auth/api.ts';
import { ADA, BEN, failWith, FakeDraftServer } from '../drafts/fake-services.ts';
import { PublishedAddress, type PublishedAddressOptions } from './published-address.svelte.ts';

const ARTICLE = { id: 'article-1', slug: 'granite', title: 'Granite', language: 'de' };
const TO_ARABIC = { language: 'ar', slug: 'granite', reason: '' };
const TO_ARABIC_ROCK = { language: 'ar', slug: 'granite-rock', reason: 'Already used' };

let server: FakeDraftServer;
const changeLanguage = vi.fn<PublishedAddressOptions['changeLanguage']>();
const changeSlug = vi.fn<PublishedAddressOptions['changeSlug']>();
const refreshArticle = vi.fn<PublishedAddressOptions['refreshArticle']>();

function openAddress(language = ARTICLE.language, account: Account | null = ADA) {
	return new PublishedAddress({
		article: { ...ARTICLE, language },
		loadCredentials: server.loadCredentials,
		readAccount: () => account,
		changeLanguage,
		changeSlug,
		refreshArticle
	});
}

beforeEach(() => {
	server = new FakeDraftServer();
	changeLanguage.mockReset().mockResolvedValue({ ok: true });
	changeSlug.mockReset().mockResolvedValue({ ok: true });
	refreshArticle.mockReset().mockResolvedValue(undefined);
});

describe('language of a published article', () => {
	it('is changed from the language that was shown and keeps the address', async () => {
		const address = openAddress();
		expect(await address.changeLanguage(TO_ARABIC)).toEqual({ kind: 'changed' });
		expect(changeLanguage).toHaveBeenCalledWith('csrf-account-ada', 'article-1', {
			language: 'ar',
			expectedLanguage: 'de'
		});
		expect(address.language).toBe('ar');
		expect(address.slug).toBe('granite');
		expect(refreshArticle).toHaveBeenCalledWith('article-1');
	});

	it('is set for an article without a language', async () => {
		const address = openAddress('');
		expect(address.language).toBe('und');
		await address.changeLanguage({ ...TO_ARABIC, language: 'tw' });
		expect(changeLanguage).toHaveBeenCalledWith(expect.anything(), 'article-1', {
			language: 'tw',
			expectedLanguage: 'und'
		});
	});

	it('is changed together with a different address in one request', async () => {
		const address = openAddress();
		expect(await address.changeLanguage(TO_ARABIC_ROCK)).toEqual({ kind: 'changed' });
		expect(changeLanguage).toHaveBeenCalledTimes(1);
		expect(changeLanguage).toHaveBeenCalledWith(expect.anything(), 'article-1', {
			language: 'ar',
			expectedLanguage: 'de',
			address: { slug: 'granite-rock', expectedSlug: 'granite', reason: 'Already used' }
		});
		expect(address.language).toBe('ar');
		expect(address.slug).toBe('granite-rock');
	});

	it.each([
		failWith(409, 'slug_taken'),
		failWith(429, 'article_address_limit', undefined, 7200),
		failWith(400, 'invalid_reason')
	])('changes neither language nor address after %j', async (failure) => {
		changeLanguage.mockResolvedValueOnce({ ok: false, failure });
		const address = openAddress();
		expect((await address.changeLanguage(TO_ARABIC_ROCK)).kind).not.toBe('changed');
		expect(address.language).toBe('de');
		expect(address.slug).toBe('granite');
		expect(refreshArticle).not.toHaveBeenCalled();
	});

	it('is never replaced when someone else changed it first', async () => {
		changeLanguage.mockResolvedValueOnce({
			ok: false,
			failure: failWith(409, 'language_conflict', { current_language: 'fr' })
		});
		const address = openAddress();
		expect(await address.changeLanguage(TO_ARABIC)).toEqual({ kind: 'language-conflict' });
		expect(address.language).toBe('fr');
		expect(changeLanguage).toHaveBeenCalledTimes(1);
		await address.changeLanguage(TO_ARABIC);
		expect(changeLanguage).toHaveBeenLastCalledWith(expect.anything(), 'article-1', {
			language: 'ar',
			expectedLanguage: 'fr'
		});
	});

	it('never replaces an address that someone else changed first', async () => {
		changeLanguage.mockResolvedValueOnce({
			ok: false,
			failure: failWith(409, 'slug_conflict', { current_slug: 'granit' })
		});
		const address = openAddress();
		expect(await address.changeLanguage(TO_ARABIC_ROCK)).toEqual({ kind: 'slug-conflict' });
		expect(address.slug).toBe('granit');
		expect(address.language).toBe('de');
		expect(changeLanguage).toHaveBeenCalledTimes(1);
	});

	it('repeats the same request after an interruption', async () => {
		changeLanguage.mockResolvedValueOnce({ ok: false, failure: { kind: 'unreachable' } });
		const address = openAddress();
		expect(await address.changeLanguage(TO_ARABIC_ROCK)).toEqual({ kind: 'unconfirmed' });
		expect(address.language).toBe('de');
		expect(address.slug).toBe('granite');
		expect(await address.changeLanguage(TO_ARABIC_ROCK)).toEqual({ kind: 'changed' });
		expect(changeLanguage.mock.calls[1]).toEqual(changeLanguage.mock.calls[0]);
	});

	it('adopts what the server reports after the change', async () => {
		refreshArticle.mockImplementation((reference) =>
			Promise.resolve(reference === ARTICLE.id ? { language: 'fr', slug: 'granit' } : undefined)
		);
		const address = openAddress();
		await address.changeLanguage(TO_ARABIC);
		await vi.waitFor(() => expect(address.slug).toBe('granit'));
		expect(address.language).toBe('fr');
	});

	it('ignores a late report about an earlier change', async () => {
		const early = Promise.withResolvers<{ language: string; slug: string }>();
		const reports = [early.promise];
		refreshArticle.mockImplementation((reference) =>
			reference === ARTICLE.id
				? (reports.shift() ?? Promise.resolve(undefined))
				: Promise.resolve(undefined)
		);
		const address = openAddress();
		await address.changeLanguage(TO_ARABIC);
		await address.changeLanguage({ ...TO_ARABIC, language: 'fr' });
		early.resolve({ language: 'ar', slug: 'granite' });
		await early.promise;
		await Promise.resolve();
		expect(reports).toHaveLength(0);
		expect(address.language).toBe('fr');
	});

	it('is not changed by a signed-out or different account', async () => {
		const address = openAddress();
		server.account = null;
		expect(await address.changeLanguage(TO_ARABIC)).toMatchObject({
			failure: { code: 'unauthenticated' }
		});
		server.account = BEN;
		expect(await address.changeLanguage(TO_ARABIC)).toMatchObject({
			failure: { code: 'account_changed' }
		});
		expect(changeLanguage).not.toHaveBeenCalled();
	});

	it('is changed by an account that signed in after opening the article', async () => {
		server.account = BEN;
		expect(await openAddress('de', null).changeLanguage(TO_ARABIC)).toEqual({ kind: 'changed' });
	});
});

describe('address of a published article', () => {
	const TO_ROCK = { slug: 'granite-rock', reason: 'More specific' };

	it('is changed on its own and keeps the language', async () => {
		const address = openAddress();
		expect(await address.changeSlug(TO_ROCK)).toEqual({ kind: 'changed' });
		expect(changeSlug).toHaveBeenCalledExactlyOnceWith('csrf-account-ada', 'article-1', {
			slug: 'granite-rock',
			expectedSlug: 'granite',
			expectedLanguage: 'de',
			reason: 'More specific'
		});
		expect(changeLanguage).not.toHaveBeenCalled();
		expect(address.slug).toBe('granite-rock');
		expect(address.language).toBe('de');
	});

	it('refreshes the article under its id, its earlier and its new address', async () => {
		await openAddress().changeSlug(TO_ROCK);
		expect(refreshArticle.mock.calls.flat().sort()).toEqual([
			'article-1',
			'de:granite',
			'de:granite-rock'
		]);
	});

	it('can return to an earlier address', async () => {
		const address = openAddress();
		await address.changeSlug(TO_ROCK);
		expect(await address.changeSlug({ slug: 'granite', reason: 'Shorter' })).toEqual({
			kind: 'changed'
		});
		expect(changeSlug).toHaveBeenLastCalledWith(expect.anything(), 'article-1', {
			slug: 'granite',
			expectedSlug: 'granite-rock',
			expectedLanguage: 'de',
			reason: 'Shorter'
		});
		expect(address.slug).toBe('granite');
	});

	it.each([
		['language_conflict', { current_language: 'fr' }, 'language-conflict', 'fr', 'granite'],
		['slug_conflict', { current_slug: 'granit' }, 'slug-conflict', 'de', 'granit']
	])('takes over what changed elsewhere after %s', async (code, details, kind, language, slug) => {
		changeSlug.mockResolvedValueOnce({ ok: false, failure: failWith(409, code, details) });
		const address = openAddress();
		expect(await address.changeSlug(TO_ROCK)).toEqual({ kind });
		expect(address.language).toBe(language);
		expect(address.slug).toBe(slug);
		expect(changeSlug).toHaveBeenCalledTimes(1);
		await address.changeSlug(TO_ROCK);
		expect(changeSlug).toHaveBeenLastCalledWith(
			expect.anything(),
			'article-1',
			expect.objectContaining({ expectedLanguage: language, expectedSlug: slug })
		);
	});

	it.each([
		[failWith(409, 'slug_taken'), 'slug-taken'],
		[{ kind: 'unreachable' } as const, 'unconfirmed'],
		[failWith(429, 'rate_limited', undefined, 7200), 'failed']
	])('stays the same after %j', async (failure, kind) => {
		changeSlug.mockResolvedValueOnce({ ok: false, failure });
		const address = openAddress();
		expect((await address.changeSlug(TO_ROCK)).kind).toBe(kind);
		expect(address.slug).toBe('granite');
		expect(refreshArticle).not.toHaveBeenCalled();
	});
});
