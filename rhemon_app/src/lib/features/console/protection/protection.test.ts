// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import {
	findProtectionPhase,
	readArticleProtection,
	readListedProtection,
	readProtectionEntry
} from './api.ts';
import { findArticles } from './find-articles.ts';

const article = {
	id: '0193f1a0-0000-7000-8000-000000000010',
	language: 'en',
	slug: 'granite',
	title: 'Granite',
	title_redacted: false,
	text_kind: 'article'
};
const wire = {
	id: '1',
	reason: 'Edit war',
	internal_note: 'See report',
	created_by: null,
	created_at: '2026-12-01T10:00:00Z',
	expires_at: null,
	ended_by: null,
	ended_at: null,
	end_kind: null
};
const now = new Date('2026-12-21T12:00:00Z');

describe('reading protections', () => {
	it('reads the state with its article', () => {
		expect(readArticleProtection({ article, protection: null, can_edit: true })).toEqual({
			article: { id: article.id, language: 'en', slug: 'granite', title: 'Granite' },
			protection: null,
			canEdit: true
		});
		expect(readArticleProtection({ protection: null, can_edit: true })).toBeNull();
	});

	it('keeps an article without a readable title or address', () => {
		const redacted = { ...article, slug: null, title: null, title_redacted: true };

		expect(readListedProtection({ ...wire, article: redacted })?.article).toMatchObject({
			slug: null,
			title: ''
		});
	});
});

describe('findProtectionPhase', () => {
	function findPhase(changes: Partial<Record<keyof typeof wire, string | null>>) {
		const entry = readProtectionEntry({ ...wire, ...changes });
		if (entry === null) throw new Error('not a protection');
		return findProtectionPhase(entry, now);
	}

	it('distinguishes how a protection ended', () => {
		expect(findPhase({})).toBe('active');
		expect(findPhase({ expires_at: '2026-12-22T00:00:00Z' })).toBe('active');
		expect(findPhase({ expires_at: '2026-12-20T00:00:00Z' })).toBe('expired');
		expect(findPhase({ ended_at: '2026-12-20T00:00:00Z', end_kind: 'lifted' })).toBe('lifted');
		expect(findPhase({ ended_at: '2026-12-20T00:00:00Z', end_kind: 'replaced' })).toBe('replaced');
	});
});

describe('findArticles', () => {
	const document = {
		schema: 1,
		root: 'r',
		nodes: {
			r: { type: 'article', children: ['h'] },
			h: { type: 'heading', content: [{ type: 'text', text: 'Granite' }] }
		},
		sources: {}
	};
	const published = {
		...article,
		document,
		translation_source: null,
		revision: {
			id: '2',
			parent_id: null,
			author: null,
			summary: '',
			created_at: '2026-12-01T10:00:00Z'
		}
	};

	function serve(path: string): Promise<Response> {
		if (path === '/api/v1/articles/granite') return Promise.resolve(Response.json(published));
		const code = path.startsWith('/api/v1/search') ? 'search_not_configured' : 'not_found';
		return Promise.resolve(
			Response.json({ error: { code, message: '' } }, { status: code === 'not_found' ? 404 : 503 })
		);
	}
	const fetch = ((path: string) => serve(path)) as typeof globalThis.fetch;

	it('opens an address while the search is unavailable', async () => {
		expect(await findArticles(fetch, 'granite')).toMatchObject({
			ok: true,
			candidates: [{ id: article.id }]
		});
		expect(await findArticles(fetch, '/articles/granite')).toMatchObject({
			ok: true,
			candidates: [{ id: article.id }]
		});
	});

	it('reports the outage for anything else', async () => {
		expect(await findArticles(fetch, 'granite rocks')).toEqual({ ok: false });
		expect(await findArticles(fetch, 'basalt')).toEqual({ ok: false });
	});
});
