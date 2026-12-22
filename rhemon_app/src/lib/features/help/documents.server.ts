// SPDX-License-Identifier: AGPL-3.0-only

import { describeArticle } from '#lib/features/articles/metadata.ts';
import { findArticleTitle } from '#lib/features/documents/headings.ts';
import { buildDocumentTree } from '#lib/features/documents/tree.ts';
import type { ArticleDocument } from '#lib/features/documents/types.ts';
import { renderDocumentFormulas } from '#lib/features/formulas/document-formulas.ts';
import { getLocale, type Locale } from '#lib/paraglide/runtime.js';
import {
	HELP_CATEGORY_SLUGS,
	LEADING_ENTRIES,
	POLICIES_CATEGORY,
	type HelpCategorySlug
} from './categories.ts';
import { findMatchingDocuments } from './search.ts';
import type { HelpDocument, HelpEntry, HelpTopic } from './types.ts';

interface HelpRecord {
	slug: string;
	updated_at: string;
	document: ArticleDocument;
}

interface HelpArticleRecord extends HelpRecord {
	category: HelpCategorySlug;
	related: string[];
}

interface PolicyRecord extends HelpRecord {
	status: 'draft' | 'in-force';
}

type StoredDocument = HelpEntry & {
	updatedAt: string;
	document: ArticleDocument;
	relatedSlugs: string[];
};

const articleModules = import.meta.glob<HelpArticleRecord>('./content/*/articles/*.json', {
	import: 'default'
});
const policyModules = import.meta.glob<PolicyRecord>('./content/*/policies/*.json', {
	import: 'default'
});

export async function listHelpTopics(): Promise<HelpTopic[]> {
	const documents = await loadDocuments();
	return HELP_CATEGORY_SLUGS.map((category) => ({
		category,
		entries: listCategoryDocuments(documents, category).map(toEntry)
	}));
}

export async function findHelpDocument(
	kind: HelpEntry['kind'],
	slug: string
): Promise<HelpDocument | null> {
	const documents = await loadDocuments();
	const found = documents.find((document) => document.kind === kind && document.slug === slug);
	if (!found) return null;
	const related = found.relatedSlugs.flatMap((relatedSlug) =>
		documents.filter((document) => document.kind === 'article' && document.slug === relatedSlug)
	);
	return {
		...toEntry(found),
		updatedAt: found.updatedAt,
		document: found.document,
		formulas: await renderDocumentFormulas(found.document, `help:${kind}:${slug}`),
		related: related.map(toEntry)
	};
}

export async function searchHelp(query: string): Promise<HelpEntry[]> {
	return findMatchingDocuments(await loadDocuments(), query, getLocale()).map(toEntry);
}

function listCategoryDocuments(
	documents: readonly StoredDocument[],
	category: HelpCategorySlug
): StoredDocument[] {
	const leadingSlugs = LEADING_ENTRIES[category] ?? [];
	const matching = documents.filter((document) => document.category === category);
	return [
		...leadingSlugs.flatMap((slug) => matching.filter((document) => document.slug === slug)),
		...matching.filter(({ slug }) => !leadingSlugs.includes(slug))
	];
}

async function loadDocuments(): Promise<StoredDocument[]> {
	const locale = getLocale();
	const [articles, policies] = await Promise.all([
		loadRecords(articleModules, locale),
		loadRecords(policyModules, locale)
	]);
	const documents = [...articles.map(readArticleRecord), ...policies.map(readPolicyRecord)];
	return documents.sort((first, second) => first.title.localeCompare(second.title, locale));
}

function loadRecords<T>(modules: Record<string, () => Promise<T>>, locale: Locale): Promise<T[]> {
	return Promise.all(
		Object.entries(modules)
			.filter(([path]) => path.startsWith(`./content/${locale}/`))
			.map(([, load]) => load())
	);
}

function readArticleRecord(record: HelpArticleRecord): StoredDocument {
	return {
		...readRecord(record),
		kind: 'article',
		category: record.category,
		draft: false,
		relatedSlugs: record.related
	};
}

function readPolicyRecord(record: PolicyRecord): StoredDocument {
	return {
		...readRecord(record),
		kind: 'policy',
		category: POLICIES_CATEGORY,
		draft: record.status === 'draft',
		relatedSlugs: []
	};
}

function readRecord({ slug, updated_at: updatedAt, document }: HelpRecord) {
	return {
		slug,
		updatedAt,
		document,
		title: findArticleTitle(document, buildDocumentTree(document)),
		summary: describeArticle(document)
	};
}

function toEntry({ kind, slug, title, summary, category, draft }: HelpEntry): HelpEntry {
	return { kind, slug, title, summary, category, draft };
}
