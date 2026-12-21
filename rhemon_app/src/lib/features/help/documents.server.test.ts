// SPDX-License-Identifier: AGPL-3.0-only

import { beforeEach, describe, expect, it } from 'vitest';
import type { ArticleDocument } from '#lib/features/documents/types.ts';
import { baseLocale, locales, overwriteGetLocale, type Locale } from '#lib/paraglide/runtime.js';
import { HELP_CATEGORY_SLUGS, LEADING_ENTRIES, POLICIES_CATEGORY } from './categories.ts';
import { findHelpDocument, listHelpTopics, searchHelp } from './documents.server.ts';
import type { HelpEntry } from './types.ts';

interface HelpRecord {
	slug: string;
	related?: string[];
	document: ArticleDocument;
}

const RECORDS = import.meta.glob<HelpRecord>('./content/*/*/*.json', {
	import: 'default',
	eager: true
});
const CATALOGS = import.meta.glob<Record<string, string>>('/messages/*.json', {
	import: 'default',
	eager: true
});

function readRecords(locale: Locale): Map<string, HelpRecord> {
	const directory = `./content/${locale}/`;
	return new Map(
		Object.entries(RECORDS)
			.filter(([path]) => path.startsWith(directory))
			.map(([path, record]) => [path.slice(directory.length), record])
	);
}

async function listEntries(): Promise<HelpEntry[]> {
	return (await listHelpTopics()).flatMap(({ entries }) => entries);
}

function replaceTexts(document: ArticleDocument): unknown {
	return JSON.parse(
		JSON.stringify(document, (key, value: unknown) => (key === 'text' ? '' : value))
	);
}

function listInterfaceLabels(document: ArticleDocument): string[] {
	const labels: string[] = [];
	JSON.stringify(document, (_, value: unknown) => {
		if (isInterfaceLabel(value)) labels.push(value.text);
		return value;
	});
	return labels;
}

function isInterfaceLabel(value: unknown): value is { text: string } {
	if (typeof value !== 'object' || value === null || !('marks' in value)) return false;
	return (value.marks as { type: string }[]).some(({ type }) => type === 'strong');
}

describe.each(locales)('help documents in %s', (locale) => {
	beforeEach(() => overwriteGetLocale(() => locale));

	it('lists every category in catalog order', async () => {
		const topics = await listHelpTopics();

		expect(topics.map(({ category }) => category)).toEqual(HELP_CATEGORY_SLUGS);
	});

	it('starts a category with its leading pages', async () => {
		const topics = await listHelpTopics();

		for (const { category, entries } of topics) {
			const leadingSlugs = LEADING_ENTRIES[category] ?? [];
			expect(entries.slice(0, leadingSlugs.length).map(({ slug }) => slug)).toEqual(leadingSlugs);
		}
	});

	it('derives a title and a complete summary from every document', async () => {
		const entries = await listEntries();

		expect(entries).toHaveLength(readRecords(locale).size);
		for (const { slug, title, summary } of entries) {
			expect(title, slug).not.toBe('');
			expect(summary, slug).toMatch(/[^…]$/);
		}
	});

	it('resolves every document and its related articles', async () => {
		for (const [path, { slug, related = [], document }] of readRecords(locale)) {
			const kind = path.startsWith('policies/') ? 'policy' : 'article';
			const helpDocument = await findHelpDocument(kind, slug);

			expect(path.endsWith(`/${slug}.json`)).toBe(true);
			expect(helpDocument?.document).toEqual(document);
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
		const results = await searchHelp('SMTP');

		expect(results.length).toBeGreaterThan(0);
		for (const entry of [...results, ...(await listEntries())]) {
			expect(Object.keys(entry).sort()).toEqual(
				['category', 'draft', 'kind', 'slug', 'summary', 'title'].sort()
			);
		}
	});

	it('translates every document without changing its structure', () => {
		const records = readRecords(locale);
		const baseRecords = readRecords(baseLocale);

		expect([...records.keys()]).toEqual([...baseRecords.keys()]);
		for (const [path, record] of records) {
			const baseRecord = baseRecords.get(path);
			expect({ ...record, document: undefined }, path).toEqual({
				...baseRecord,
				document: undefined
			});
			expect(replaceTexts(record.document), path).toEqual(
				baseRecord && replaceTexts(baseRecord.document)
			);
		}
	});

	it('names controls exactly as the interface does', () => {
		const catalog = CATALOGS[`/messages/${locale}.json`];
		const baseCatalog = CATALOGS[`/messages/${baseLocale}.json`];
		const baseRecords = readRecords(baseLocale);

		for (const [path, { document }] of readRecords(locale)) {
			const baseLabels = listInterfaceLabels(baseRecords.get(path)?.document ?? document);
			for (const [index, label] of listInterfaceLabels(document).entries()) {
				const translations = Object.keys(baseCatalog)
					.filter((key) => baseCatalog[key] === baseLabels[index])
					.map((key) => catalog[key]);
				expect(translations.length > 0 ? translations : [baseLabels[index]], path).toContain(label);
			}
		}
	});
});

describe('searchHelp', () => {
	it('searches the documents of the current language', async () => {
		overwriteGetLocale(() => 'de');

		expect((await searchHelp('Passwort')).map(({ slug }) => slug)).toContain(
			'password-and-sessions'
		);
		expect(await searchHelp('magnifying glass')).toEqual([]);
	});
});
