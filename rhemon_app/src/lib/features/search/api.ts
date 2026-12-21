// SPDX-License-Identifier: AGPL-3.0-only

import { isRecord, loadPublicApiJson, type ApiFailure, type ApiFetch } from '#lib/api/client.ts';
import { readContentLanguage } from '#lib/features/documents/content-language.ts';
import { readTextKind, type TextKind } from '#lib/features/articles/text-kind.ts';
import { readEntries, readNextCursor, readSlug } from '#lib/features/articles/api.ts';

export const MAX_SEARCH_LENGTH = 200;
export const SEARCH_PAGE_SIZE = 20;

const SEARCH_TIMEOUT_MS = 10_000;

export interface ExcerptSegment {
	text: string;
	match: boolean;
}

export interface ArticleSearchResult {
	id: string;
	slug: string;
	language: string;
	title: string;
	updatedAt: string;
	excerpt: ExcerptSegment[];
	textKind?: TextKind;
}

export interface ArticleSearchPage {
	articles: ArticleSearchResult[];
	nextCursor: string | null;
}

export interface ArticleSearchRequest {
	query: string;
	cursor: string | null;
}

export type SearchFailure =
	'invalid-search' | 'invalid-page' | 'busy' | 'not-configured' | 'unavailable';

export type ArticleSearchLoad =
	{ ok: true; page: ArticleSearchPage } | { ok: false; failure: SearchFailure };

const FAILURES_BY_CODE: ReadonlyMap<string, SearchFailure> = new Map([
	['invalid_search', 'invalid-search'],
	['invalid_cursor', 'invalid-page'],
	['service_busy', 'busy'],
	['search_not_configured', 'not-configured']
]);

export async function searchArticles(
	fetch: ApiFetch,
	{ query, cursor }: ArticleSearchRequest
): Promise<ArticleSearchLoad> {
	const parameters = new URLSearchParams({ q: query, limit: String(SEARCH_PAGE_SIZE) });
	if (cursor !== null) parameters.set('cursor', cursor);
	const result = await loadPublicApiJson(
		fetch,
		`/api/v1/search?${parameters.toString()}`,
		AbortSignal.timeout(SEARCH_TIMEOUT_MS)
	);
	if (!result.ok) return { ok: false, failure: classifyFailure(result.failure) };
	const page = readSearchPage(result.body);
	return page === null ? { ok: false, failure: 'unavailable' } : { ok: true, page };
}

export function isSearchOutage(failure: SearchFailure): boolean {
	return failure !== 'invalid-search' && failure !== 'invalid-page';
}

function classifyFailure(failure: ApiFailure): SearchFailure {
	if (failure.kind === 'unreachable') return 'unavailable';
	return FAILURES_BY_CODE.get(failure.code) ?? 'unavailable';
}

function readSearchPage(body: unknown): ArticleSearchPage | null {
	if (!isRecord(body)) return null;
	const articles = readEntries(body.articles, readSearchResult);
	const nextCursor = readNextCursor(body.next_cursor);
	if (articles === null || nextCursor === undefined) return null;
	return { articles, nextCursor };
}

function readSearchResult(value: unknown): ArticleSearchResult | null {
	if (!isRecord(value)) return null;
	const { id, title, updated_at: updatedAt } = value;
	const slug = readSlug(value.slug);
	const excerpt = readEntries(value.excerpt, readExcerptSegment);
	if (typeof id !== 'string' || typeof title !== 'string' || typeof updatedAt !== 'string') {
		return null;
	}
	if (slug === null || excerpt === null) return null;
	return {
		id,
		slug,
		language: readContentLanguage(value.language),
		title,
		updatedAt,
		excerpt,
		textKind: readTextKind(value.text_kind)
	};
}

function readExcerptSegment(value: unknown): ExcerptSegment | null {
	if (!isRecord(value)) return null;
	const { text, match } = value;
	return typeof text === 'string' && typeof match === 'boolean' ? { text, match } : null;
}
