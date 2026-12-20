// SPDX-License-Identifier: AGPL-3.0-only

import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { Account } from '#lib/features/auth/api.ts';
import { ADA, BEN, failWith, FakeDraftServer } from '../drafts/fake-services.ts';
import { PublishedLanguage, type PublishedLanguageOptions } from './published-language.svelte.ts';

const ARTICLE = { id: 'article-1', slug: 'granite', title: 'Granite', language: 'de' };
const TO_ARABIC = { language: 'ar', slug: 'granite', reason: '' };
const TO_ARABIC_ROCK = { language: 'ar', slug: 'granite-rock', reason: 'Already used' };

let server: FakeDraftServer;
const changeLanguage = vi.fn<PublishedLanguageOptions['changeLanguage']>();
const refreshArticle = vi.fn<PublishedLanguageOptions['refreshArticle']>();

function openLanguage(language = ARTICLE.language, account: Account | null = ADA) {
	return new PublishedLanguage({
		article: { ...ARTICLE, language },
		loadCredentials: server.loadCredentials,
		readAccount: () => account,
		changeLanguage,
		refreshArticle
	});
}

beforeEach(() => {
	server = new FakeDraftServer();
	changeLanguage.mockReset().mockResolvedValue({ ok: true });
	refreshArticle.mockReset().mockResolvedValue(undefined);
});

describe('language of a published article', () => {
	it('is changed from the language that was shown and keeps the address', async () => {
		const language = openLanguage();
		expect(await language.change(TO_ARABIC)).toEqual({ kind: 'changed' });
		expect(changeLanguage).toHaveBeenCalledWith('csrf-account-ada', 'article-1', {
			language: 'ar',
			expectedLanguage: 'de'
		});
		expect(language.current).toBe('ar');
		expect(language.slug).toBe('granite');
		expect(refreshArticle).toHaveBeenCalledWith('article-1');
	});

	it('is set for an article without a language', async () => {
		const language = openLanguage('');
		expect(language.current).toBe('und');
		await language.change({ ...TO_ARABIC, language: 'tw' });
		expect(changeLanguage).toHaveBeenCalledWith(expect.anything(), 'article-1', {
			language: 'tw',
			expectedLanguage: 'und'
		});
	});

	it('is changed together with a different address in one request', async () => {
		const language = openLanguage();
		expect(await language.change(TO_ARABIC_ROCK)).toEqual({ kind: 'changed' });
		expect(changeLanguage).toHaveBeenCalledTimes(1);
		expect(changeLanguage).toHaveBeenCalledWith(expect.anything(), 'article-1', {
			language: 'ar',
			expectedLanguage: 'de',
			address: { slug: 'granite-rock', expectedSlug: 'granite', reason: 'Already used' }
		});
		expect(language.current).toBe('ar');
		expect(language.slug).toBe('granite-rock');
	});

	it.each([
		failWith(409, 'slug_taken'),
		failWith(429, 'article_address_limit', undefined, 7200),
		failWith(400, 'invalid_reason')
	])('changes neither language nor address after %j', async (failure) => {
		changeLanguage.mockResolvedValueOnce({ ok: false, failure });
		const language = openLanguage();
		expect((await language.change(TO_ARABIC_ROCK)).kind).not.toBe('changed');
		expect(language.current).toBe('de');
		expect(language.slug).toBe('granite');
		expect(refreshArticle).not.toHaveBeenCalled();
	});

	it('is never replaced when someone else changed it first', async () => {
		changeLanguage.mockResolvedValueOnce({
			ok: false,
			failure: failWith(409, 'language_conflict', { current_language: 'fr' })
		});
		const language = openLanguage();
		expect(await language.change(TO_ARABIC)).toEqual({ kind: 'language-conflict' });
		expect(language.current).toBe('fr');
		expect(changeLanguage).toHaveBeenCalledTimes(1);
		await language.change(TO_ARABIC);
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
		const language = openLanguage();
		expect(await language.change(TO_ARABIC_ROCK)).toEqual({ kind: 'slug-conflict' });
		expect(language.slug).toBe('granit');
		expect(language.current).toBe('de');
		expect(changeLanguage).toHaveBeenCalledTimes(1);
	});

	it('repeats the same request after an interruption', async () => {
		changeLanguage.mockResolvedValueOnce({ ok: false, failure: { kind: 'unreachable' } });
		const language = openLanguage();
		expect(await language.change(TO_ARABIC_ROCK)).toEqual({ kind: 'unconfirmed' });
		expect(language.current).toBe('de');
		expect(language.slug).toBe('granite');
		expect(await language.change(TO_ARABIC_ROCK)).toEqual({ kind: 'changed' });
		expect(changeLanguage.mock.calls[1]).toEqual(changeLanguage.mock.calls[0]);
	});

	it('adopts what the server reports after the change', async () => {
		refreshArticle.mockResolvedValueOnce({ language: 'fr', slug: 'granit' });
		const language = openLanguage();
		await language.change(TO_ARABIC);
		await vi.waitFor(() => expect(language.slug).toBe('granit'));
		expect(language.current).toBe('fr');
	});

	it('ignores a late report about an earlier change', async () => {
		const early = Promise.withResolvers<{ language: string; slug: string }>();
		refreshArticle.mockReturnValueOnce(early.promise);
		const language = openLanguage();
		await language.change(TO_ARABIC);
		await language.change({ ...TO_ARABIC, language: 'fr' });
		early.resolve({ language: 'ar', slug: 'granite' });
		await early.promise;
		await Promise.resolve();
		expect(language.current).toBe('fr');
	});

	it('is not changed by a signed-out or different account', async () => {
		const language = openLanguage();
		server.account = null;
		expect(await language.change(TO_ARABIC)).toMatchObject({
			failure: { code: 'unauthenticated' }
		});
		server.account = BEN;
		expect(await language.change(TO_ARABIC)).toMatchObject({
			failure: { code: 'account_changed' }
		});
		expect(changeLanguage).not.toHaveBeenCalled();
	});

	it('is changed by an account that signed in after opening the article', async () => {
		server.account = BEN;
		expect(await openLanguage('de', null).change(TO_ARABIC)).toEqual({ kind: 'changed' });
	});
});
