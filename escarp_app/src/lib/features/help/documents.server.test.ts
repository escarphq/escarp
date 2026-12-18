// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { HELP_CATEGORY_SLUGS, POLICIES_CATEGORY } from './categories.ts';
import { findHelpDocument, listHelpTopics, searchHelp } from './documents.server.ts';
import type { HelpEntry } from './types.ts';

const articleRecords = import.meta.glob<{ slug: string; related: string[] }>(
	'./content/articles/*.json',
	{ import: 'default', eager: true }
);

async function listEntries(): Promise<HelpEntry[]> {
	return (await listHelpTopics()).flatMap(({ entries }) => entries);
}

describe('help documents', () => {
	it('lists every category in catalog order', async () => {
		const topics = await listHelpTopics();

		expect(topics.map(({ category }) => category)).toEqual(HELP_CATEGORY_SLUGS);
	});

	it('derives a title and a complete summary from every document', async () => {
		for (const { slug, title, summary } of await listEntries()) {
			expect(title, slug).not.toBe('');
			expect(summary, slug).toMatch(/[^…]$/);
		}
	});

	it('resolves every document and its related articles', async () => {
		const records = Object.entries(articleRecords);

		expect(records.length).toBeGreaterThan(0);
		for (const [path, { slug, related }] of records) {
			const helpDocument = await findHelpDocument('article', slug);

			expect(path).toBe(`./content/articles/${slug}.json`);
			expect(helpDocument?.related.map((entry) => entry.slug)).toEqual(related);
			expect(related).not.toContain(slug);
		}
	});

	it('keeps policies apart from help articles', async () => {
		const topics = await listHelpTopics();
		const policies = topics.find(({ category }) => category === POLICIES_CATEGORY)?.entries ?? [];

		expect(policies.every(({ kind }) => kind === 'policy')).toBe(true);
		expect(await findHelpDocument('article', policies[0].slug)).toBeNull();
		expect(await findHelpDocument('policy', 'create-an-account')).toBeNull();
	});

	it('does not expose document contents in listings and search results', async () => {
		const results = await searchHelp('password');

		expect(results.length).toBeGreaterThan(0);
		for (const entry of [...results, ...(await listEntries())]) {
			expect(Object.keys(entry).sort()).toEqual(
				['category', 'draft', 'kind', 'slug', 'summary', 'title'].sort()
			);
		}
	});
});
