// SPDX-License-Identifier: AGPL-3.0-only

import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { Account } from '#lib/features/auth/api.ts';
import { ADA, BEN, failWith, FakeDraftServer } from '../drafts/fake-services.ts';
import { PublishedLanguage, type PublishedLanguageOptions } from './published-language.svelte.ts';

const ARTICLE = { id: 'article-1', slug: 'granite', title: 'Granite', language: 'de' };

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
	it('is changed from the language that was shown', async () => {
		const language = openLanguage();
		expect(await language.change('ar')).toEqual({ kind: 'changed' });
		expect(changeLanguage).toHaveBeenCalledWith('csrf-account-ada', 'article-1', {
			language: 'ar',
			expectedLanguage: 'de'
		});
		expect(language.current).toBe('ar');
		expect(refreshArticle).toHaveBeenCalledWith('granite');
	});

	it('is set for an article without a language', async () => {
		const language = openLanguage('');
		expect(language.current).toBe('und');
		await language.change('tw');
		expect(changeLanguage).toHaveBeenCalledWith(expect.anything(), 'article-1', {
			language: 'tw',
			expectedLanguage: 'und'
		});
	});

	it('is never replaced when someone else changed it first', async () => {
		changeLanguage.mockResolvedValueOnce({
			ok: false,
			failure: failWith(409, 'language_conflict', { current_language: 'fr' })
		});
		const language = openLanguage();
		expect(await language.change('ar')).toEqual({ kind: 'conflict' });
		expect(language.current).toBe('fr');
		expect(changeLanguage).toHaveBeenCalledTimes(1);
		await language.change('ar');
		expect(changeLanguage).toHaveBeenLastCalledWith(expect.anything(), 'article-1', {
			language: 'ar',
			expectedLanguage: 'fr'
		});
	});

	it('stays open after an interrupted request', async () => {
		changeLanguage.mockResolvedValueOnce({ ok: false, failure: { kind: 'unreachable' } });
		const language = openLanguage();
		expect(await language.change('ar')).toEqual({ kind: 'unconfirmed' });
		expect(language.current).toBe('de');
		expect(await language.change('ar')).toEqual({ kind: 'changed' });
	});

	it('is not changed by a signed-out or different account', async () => {
		const language = openLanguage();
		server.account = null;
		expect(await language.change('ar')).toMatchObject({ failure: { code: 'unauthenticated' } });
		server.account = BEN;
		expect(await language.change('ar')).toMatchObject({ failure: { code: 'account_changed' } });
		expect(changeLanguage).not.toHaveBeenCalled();
	});

	it('is changed by an account that signed in after opening the article', async () => {
		server.account = BEN;
		expect(await openLanguage('de', null).change('ar')).toEqual({ kind: 'changed' });
	});
});
