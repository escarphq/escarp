// SPDX-License-Identifier: AGPL-3.0-only

import { beforeEach, describe, expect, it, vi } from 'vitest';
import { ADA, failWith, FakeDraftServer } from '../drafts/fake-services.ts';
import { PublishedTextKind, type PublishedTextKindOptions } from './published-text-kind.svelte.ts';

const ARTICLE = { id: 'article-1', title: 'Granite', textKind: 'essay' } as const;

let server: FakeDraftServer;
const changeTextKind = vi.fn<PublishedTextKindOptions['changeTextKind']>();

function openTextKind(article: PublishedTextKindOptions['article'] = ARTICLE) {
	return new PublishedTextKind({
		article,
		loadCredentials: server.loadCredentials,
		readAccount: () => ADA,
		changeTextKind
	});
}

beforeEach(() => {
	server = new FakeDraftServer();
	changeTextKind.mockReset().mockResolvedValue({ ok: true, textKind: 'fiction' });
});

describe('text type of a published article', () => {
	it('starts as an article when the server names none', () => {
		expect(openTextKind({ ...ARTICLE, textKind: undefined }).textKind).toBe('article');
	});

	it('is changed from the text type that was shown', async () => {
		const published = openTextKind();
		expect(await published.change('fiction')).toEqual({ kind: 'changed' });
		expect(changeTextKind).toHaveBeenCalledExactlyOnceWith('csrf-account-ada', 'article-1', {
			textKind: 'fiction',
			expectedKind: 'essay'
		});
		expect(published.textKind).toBe('fiction');
	});

	it('adopts the current text type after a conflict', async () => {
		changeTextKind.mockResolvedValueOnce({
			ok: false,
			failure: failWith(409, 'text_kind_conflict', { current: 'curatorial' })
		});
		const published = openTextKind();
		expect(await published.change('fiction')).toEqual({ kind: 'conflict' });
		expect(published.textKind).toBe('curatorial');
	});

	it('keeps the text type when the outcome is unknown or the request fails', async () => {
		const published = openTextKind();
		changeTextKind.mockResolvedValueOnce({ ok: false, failure: { kind: 'unreachable' } });
		expect(await published.change('fiction')).toEqual({ kind: 'unconfirmed' });
		const failure = failWith(429, 'rate_limited', undefined, 60);
		changeTextKind.mockResolvedValueOnce({ ok: false, failure });
		expect(await published.change('fiction')).toEqual({ kind: 'failed', failure });
		expect(published.textKind).toBe('essay');
	});

	it('does not send when the account changed', async () => {
		server.account = null;
		expect(await openTextKind().change('fiction')).toMatchObject({ kind: 'failed' });
		expect(changeTextKind).not.toHaveBeenCalled();
	});
});
