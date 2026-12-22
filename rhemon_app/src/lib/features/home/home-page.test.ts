// SPDX-License-Identifier: AGPL-3.0-only

import { render } from 'svelte/server';
import { describe, expect, it, vi } from 'vitest';
import type { ApiFetch } from '#lib/api/client.ts';
import { readRenderedMarkup } from '#lib/testing/rendered-text.ts';
import { load } from '../../../routes/+page.server.ts';
import LeadArticle from './LeadArticle.svelte';
import MorePreviews from './MorePreviews.svelte';
import RecentChanges from './RecentChanges.svelte';

vi.mock('$app/navigation', () => ({ invalidateAll: vi.fn() }));

const CHANGE = {
	id: '01a28e00-0000-7000-8000-000000000001',
	kind: 'edited',
	created_at: '2026-12-20T14:12:00Z',
	article: {
		id: '01a28e00-0000-7000-8000-000000000002',
		language: 'de',
		slug: 'granit',
		title: 'Granit',
		title_redacted: false,
		text_kind: 'article'
	},
	actor: { id: '01a28e00-0000-7000-8000-000000000003', username: 'ada' },
	revision: null,
	details: null
};

const fetch: ApiFetch = (input) => {
	const url = input instanceof Request ? input.url : input;
	const { pathname } = new URL(url, 'https://rhemon.test');
	return Promise.resolve(
		pathname === '/api/v1/changes'
			? Response.json({ changes: [CHANGE], next_cursor: null })
			: Response.json({ error: { code: 'service_busy', message: '' } }, { status: 503 })
	);
};

describe('home page', () => {
	it('shows the changes when the articles cannot be loaded', async () => {
		const data = await load({ fetch } as unknown as Parameters<typeof load>[0]);
		const changes = render(RecentChanges, {
			props: {
				changes: data.changes.ok ? data.changes.value.changes : [],
				failed: !data.changes.ok
			}
		});

		expect(data.articles.ok).toBe(false);
		expect(data.previews).toEqual([]);

		expect(changes.body).toMatch(/<a [^>]*href="\/articles\/de\/granit" lang="de"/);
		expect(changes.body).toMatch(/Edited[\s\S]*href="\/@ada"/);
		expect(changes.body).toContain('href="/changes"');
	});

	it('keeps the previews only on the entries it shows', async () => {
		const listEntry = (index: number) => ({
			id: `01a28e00-0000-7000-8000-0000000001${String(index).padStart(2, '0')}`,
			slug: `a${index}`,
			language: 'en',
			title: `A${index}`,
			created_at: '2026-12-20T10:00:00Z',
			updated_at: '2026-12-20T10:00:00Z',
			revision: {
				id: `01a28e00-0000-7000-8000-0000000002${String(index).padStart(2, '0')}`,
				parent_id: null,
				author: null,
				summary: '',
				created_at: '2026-12-20T10:00:00Z'
			},
			preview: { excerpt: `Excerpt ${index}`, excerpt_truncated: false, image: null }
		});
		const listFetch: ApiFetch = (input) => {
			const url = input instanceof Request ? input.url : input;
			const { pathname } = new URL(url, 'https://rhemon.test');
			return pathname === '/api/v1/articles'
				? Promise.resolve(
						Response.json({
							articles: Array.from({ length: 12 }, (_, index) => listEntry(index)),
							next_cursor: null
						})
					)
				: fetch(input);
		};

		const data = await load({ fetch: listFetch } as unknown as Parameters<typeof load>[0]);

		expect(data.previews.map(({ excerpt }) => excerpt)).toEqual(
			Array.from({ length: 8 }, (_, index) => `Excerpt ${index}`)
		);
		expect(data.articles.ok && data.articles.value.articles).toHaveLength(12);
		expect(JSON.stringify(data.articles)).not.toContain('Excerpt');
		expect(JSON.stringify(data.previews.map(({ article }) => article))).not.toContain('Excerpt');
	});

	it('shows the lead image eagerly and further images lazily, without placeholders', () => {
		const revision = { id: 'r', parentId: null, author: null, summary: '', createdAt: '' };
		const article = (id: string, slug: string) => ({
			id,
			slug,
			language: 'de',
			title: slug,
			createdAt: '2026-12-20T10:00:00Z',
			updatedAt: '2026-12-20T10:00:00Z',
			revision
		});
		const media = (name: string) => ({
			src: `/api/v1/media/${name}/variants/medium`,
			width: 1280,
			height: 853,
			credit: { author: 'Ada', license: 'CC0 1.0' },
			sources: [
				{ url: `/api/v1/media/${name}/variants/small`, width: 320 },
				{ url: `/api/v1/media/${name}/variants/medium`, width: 1280 }
			]
		});
		const lead = render(LeadArticle, {
			props: {
				title: 'Recently updated',
				preview: {
					article: article('a', 'granit'),
					excerpt: 'Granit ist ein Tiefengestein.',
					image: { media: media('m1'), alt: 'Ein Steinbruch', fit: 'cover' }
				}
			}
		});
		const more = render(MorePreviews, {
			props: {
				illustrated: [
					{
						article: article('b', 'gneis'),
						excerpt: '',
						image: { media: media('m2'), alt: '', fit: 'cover' }
					}
				],
				plain: [{ article: article('c', 'basalt'), excerpt: 'Basalt ist fein.' }]
			}
		});
		const body = lead.body + more.body;

		expect(body).toMatch(
			/<img[^>]*loading="eager"[^>]*fetchpriority="high"[^>]*alt="Ein Steinbruch"/
		);
		expect(body).toContain(
			'srcset="/api/v1/media/m1/variants/small 320w, /api/v1/media/m1/variants/medium 1280w"'
		);
		expect(more.body).toMatch(/<img[^>]*loading="lazy"[^>]*alt=""/);
		expect(body.match(/<img/g)).toHaveLength(2);
		expect(body).toMatch(/<a href="\/articles\/de\/basalt" lang="de"/);
		expect(more.body).toMatch(/<ol class="plain[^"]*">[\s\S]*Basalt ist fein\./);
		expect(readRenderedMarkup(body).match(/Image: Ada, CC0 1\.0/g)).toHaveLength(2);
		expect(body).toContain('href="/articles"');
	});
});
