// SPDX-License-Identifier: AGPL-3.0-only

import {
	getApiJson,
	interpretResult,
	isRecord,
	readAll,
	type ApiFailure,
	type ApiOutcome,
	type ApiPath
} from '#lib/api/client.ts';
import {
	isUuid,
	readArticle,
	readNextCursor,
	type PublishedArticle
} from '#lib/features/articles/api.ts';
import { createArticleReference } from '#lib/features/articles/address.ts';
import { readArticleReference } from '#lib/features/articles/article-reference.ts';
import { readContentLanguage } from '#lib/features/documents/content-language.ts';
import { searchArticles } from '#lib/features/search/api.ts';

export interface ArticleVersion {
	id: string;
	createdAt: string;
	author: string | null;
	summary: string;
	summaryRemoved: boolean;
	contentRemoved: boolean;
}

export interface EarlierAddress {
	id: string;
	language: string;
	slug: string;
}

export interface AddressReason {
	id: string;
	reason: string;
	createdAt: string;
}

export interface ArticleHistory {
	articleId: string;
	title: string;
	language: string;
	headRevisionId: string;
	versions: readonly ArticleVersion[];
	addresses: readonly EarlierAddress[];
	reasons: readonly AddressReason[];
}

export interface ArticleCandidate {
	id: string;
	title: string;
	language: string;
}

export interface ArticleSearch {
	candidates: ArticleCandidate[];
	searchFailed: boolean;
	failure: ApiFailure | null;
}

interface RevisionPage {
	articleId: string;
	title: string;
	language: string;
	headRevisionId: string;
	versions: ArticleVersion[];
	nextCursor: string | null;
}

interface AddressChange {
	id: string;
	previousAddress: EarlierAddress | null;
	address: EarlierAddress | null;
	reason: string | null;
	createdAt: string;
}

interface AddressPage {
	slug: string;
	language: string;
	changes: AddressChange[];
	nextCursor: string | null;
}

const ADDRESS_MARKERS = /[/:]/;
const PAGE_LIMIT = 100;
const NOT_FOUND = 404;
const INVALID_REQUEST = 400;

function articlePath(reference: string): ApiPath {
	return `/api/v1/articles/${encodeURIComponent(reference)}`;
}

function readVersion(value: unknown): ArticleVersion | null {
	if (!isRecord(value)) return null;
	const { id, created_at: createdAt, summary, author, redacted_at: redactedAt } = value;
	if (typeof id !== 'string' || typeof createdAt !== 'string' || typeof summary !== 'string') {
		return null;
	}
	return {
		id,
		createdAt,
		author: isRecord(author) && typeof author.username === 'string' ? author.username : null,
		summary,
		summaryRemoved: value.summary_redacted === true,
		contentRemoved: typeof redactedAt === 'string'
	};
}

function readRevisionPage(body: unknown): RevisionPage | null {
	if (!isRecord(body)) return null;
	const { id: articleId, title, head_revision_id: headRevisionId } = body;
	const versions = readAll(body.revisions, readVersion);
	const nextCursor = readNextCursor(body.next_cursor);
	if (typeof articleId !== 'string' || typeof title !== 'string') return null;
	if (typeof headRevisionId !== 'string' || versions === null || nextCursor === undefined) {
		return null;
	}
	const language = readContentLanguage(body.language);
	return { articleId, title, language, headRevisionId, versions, nextCursor };
}

function readAddress(id: unknown, language: unknown, slug: unknown): EarlierAddress | null {
	if (typeof id !== 'string' || typeof slug !== 'string') return null;
	return { id, language: readContentLanguage(language), slug };
}

function readAddressChange(value: unknown): AddressChange | null {
	if (!isRecord(value)) return null;
	const { id, created_at: createdAt, reason } = value;
	if (typeof id !== 'string' || typeof createdAt !== 'string') return null;
	return {
		id,
		createdAt,
		reason: typeof reason === 'string' && reason !== '' ? reason : null,
		previousAddress: readAddress(
			value.previous_address_id,
			value.previous_language,
			value.previous_slug
		),
		address: readAddress(value.address_id, value.language, value.slug)
	};
}

function isAddressChange(value: unknown): boolean {
	return isRecord(value) && value.kind === 'address';
}

function readAddressPage(body: unknown): AddressPage | null {
	if (!isRecord(body) || !Array.isArray(body.changes) || typeof body.slug !== 'string') return null;
	const changes = readAll(body.changes.filter(isAddressChange), readAddressChange);
	const nextCursor = readNextCursor(body.next_cursor);
	if (changes === null || nextCursor === undefined) return null;
	return { slug: body.slug, language: readContentLanguage(body.language), changes, nextCursor };
}

async function loadPages<Page extends { nextCursor: string | null }>(
	path: ApiPath,
	read: (body: unknown) => Page | null
): Promise<ApiOutcome<[Page, ...Page[]]>> {
	const first = await loadPage(path, read, null);
	if (!first.ok) return first;
	const pages: [Page, ...Page[]] = [first.value];
	for (let cursor = first.value.nextCursor; cursor !== null;) {
		const next = await loadPage(path, read, cursor);
		if (!next.ok) return next;
		pages.push(next.value);
		cursor = next.value.nextCursor;
	}
	return { ok: true, value: pages };
}

async function loadPage<Page>(
	path: ApiPath,
	read: (body: unknown) => Page | null,
	cursor: string | null
): Promise<ApiOutcome<Page>> {
	const query = new URLSearchParams({ limit: String(PAGE_LIMIT) });
	if (cursor !== null) query.set('cursor', cursor);
	return interpretResult(await getApiJson(`${path}?${query.toString()}`), read);
}

function listEarlierAddresses(pages: readonly AddressPage[]): EarlierAddress[] {
	const [{ slug, language }] = pages;
	const addresses = new Map<string, EarlierAddress>();
	for (const { address, previousAddress } of pages.flatMap((page) => page.changes)) {
		for (const candidate of [address, previousAddress]) {
			if (candidate === null) continue;
			if (candidate.slug === slug && candidate.language === language) continue;
			addresses.set(candidate.id, candidate);
		}
	}
	return [...addresses.values()];
}

export async function loadArticleHistory(articleId: string): Promise<ApiOutcome<ArticleHistory>> {
	const path = articlePath(articleId);
	const [revisions, changes] = await Promise.all([
		loadPages(`${path}/revisions`, readRevisionPage),
		loadPages(`${path}/language-address-changes`, readAddressPage)
	]);
	if (!revisions.ok) return revisions;
	if (!changes.ok) return changes;
	const [{ title, language, headRevisionId }] = revisions.value;
	const reasons = changes.value
		.flatMap((page) => page.changes)
		.flatMap(({ id, reason, createdAt }) => (reason === null ? [] : [{ id, reason, createdAt }]));
	return {
		ok: true,
		value: {
			articleId,
			title,
			language,
			headRevisionId,
			versions: revisions.value.flatMap((page) => page.versions),
			addresses: listEarlierAddresses(changes.value),
			reasons
		}
	};
}

export async function loadArticleVersion(
	articleId: string,
	revisionId: string
): Promise<ApiOutcome<PublishedArticle>> {
	return interpretResult(
		await getApiJson(`${articlePath(articleId)}/revisions/${encodeURIComponent(revisionId)}`),
		readArticle
	);
}

function readReference(query: string, isAddress: boolean): string | undefined {
	const reference = readArticleReference(query);
	if (reference === undefined || isAddress) return reference;
	return createArticleReference({ slug: reference });
}

export async function findArticleCandidates(input: string): Promise<ArticleSearch> {
	const query = input.trim();
	const isAddress = ADDRESS_MARKERS.test(query) || isUuid(query);
	const reference = readReference(query, isAddress);
	const [direct, search] = await Promise.all([
		reference === undefined ? null : getApiJson(articlePath(reference)),
		isAddress && reference !== undefined ? null : searchArticles(fetch, { query, cursor: null })
	]);
	const article = direct === null ? null : interpretResult(direct, readArticle);
	const candidates: ArticleCandidate[] = [];
	if (article?.ok) candidates.push(article.value);
	if (search?.ok) {
		candidates.push(...search.page.articles.filter(({ id }) => id !== candidates.at(0)?.id));
	}
	return {
		candidates: candidates.map(({ id, title, language }) => ({ id, title, language })),
		searchFailed: search !== null && !search.ok && search.failure !== 'invalid-search',
		failure: article !== null && !article.ok && !isMissing(article.failure) ? article.failure : null
	};
}

function isMissing(failure: ApiFailure): boolean {
	return (
		failure.kind === 'error' && (failure.status === NOT_FOUND || failure.status === INVALID_REQUEST)
	);
}
