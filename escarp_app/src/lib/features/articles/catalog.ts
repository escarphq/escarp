// SPDX-License-Identifier: AGPL-3.0-only

import type { ArticleSummary, HomepageCollections, RecentChange, SubjectGroup } from './types.ts';

const RECENT_CHANGES_LIMIT = 8;

interface CatalogEntry extends ArticleSummary {
	featured: boolean;
	changeSummary: string;
}

interface Catalog {
	entries: CatalogEntry[];
	usingFixtures: boolean;
}

export interface HomepageData {
	collections: HomepageCollections;
	usingFixtures: boolean;
}

async function loadCatalog(): Promise<Catalog> {
	if (!import.meta.env.DEV) return { entries: [], usingFixtures: false };
	const { developmentFixtureArticles } = await import('#lib/fixtures/articles.ts');
	return { entries: developmentFixtureArticles, usingFixtures: true };
}

function groupBySubject(entries: CatalogEntry[]): SubjectGroup[] {
	const groups = new Map<string, ArticleSummary[]>();
	for (const entry of entries) {
		const articles = groups.get(entry.subject) ?? [];
		articles.push(entry);
		groups.set(entry.subject, articles);
	}
	return [...groups]
		.map(([subject, articles]) => ({
			subject,
			articles: articles.toSorted((a, b) => a.title.localeCompare(b.title, 'en'))
		}))
		.sort((a, b) => a.subject.localeCompare(b.subject, 'en'));
}

function listRecentChanges(entries: CatalogEntry[]): RecentChange[] {
	return entries
		.toSorted((a, b) => b.updatedAt.localeCompare(a.updatedAt))
		.slice(0, RECENT_CHANGES_LIMIT)
		.map((entry) => ({
			slug: entry.slug,
			title: entry.title,
			subject: entry.subject,
			summary: entry.changeSummary,
			changedAt: entry.updatedAt
		}));
}

export async function loadHomepage(): Promise<HomepageData> {
	const { entries, usingFixtures } = await loadCatalog();
	return {
		collections: {
			articleCount: entries.length,
			subjects: groupBySubject(entries),
			featured: entries.filter((entry) => entry.featured),
			recentChanges: listRecentChanges(entries)
		},
		usingFixtures
	};
}

export async function findArticle(slug: string): Promise<ArticleSummary | undefined> {
	const { entries } = await loadCatalog();
	return entries.find((entry) => entry.slug === slug);
}

export async function pickRandomArticle(): Promise<ArticleSummary | undefined> {
	const { entries } = await loadCatalog();
	return entries[Math.floor(Math.random() * entries.length)];
}
