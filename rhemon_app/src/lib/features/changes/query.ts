// SPDX-License-Identifier: AGPL-3.0-only

import { CONTENT_LANGUAGES } from '#lib/features/documents/content-languages.ts';
import { readChangeKind, type ChangeKind } from './kinds.ts';

export const CHANGES_PAGE_SIZE = 50;

const MAX_CURSOR_LENGTH = 512;
const CONTROL_CHARACTERS = /\p{Cc}/u;
const EXCLUDE_BOTS = 'exclude';
const QUERY_NAMES = ['kind', 'language', 'bots', 'cursor'] as const;

export type BotFilter = typeof EXCLUDE_BOTS;

export interface ChangeFilter {
	kind: ChangeKind | null;
	language: string | null;
	bots: BotFilter | null;
}

export interface ChangeQuery extends ChangeFilter {
	cursor: string | null;
}

export const NO_FILTER: ChangeFilter = { kind: null, language: null, bots: null };

export function readChangeQuery(params: URLSearchParams): ChangeQuery {
	return {
		kind: readChangeKind(params.get('kind')) ?? null,
		language: readLanguage(params.get('language')),
		bots: params.get('bots') === EXCLUDE_BOTS ? EXCLUDE_BOTS : null,
		cursor: readCursor(params.get('cursor'))
	};
}

export function isCanonicalChangeQuery(params: URLSearchParams, query: ChangeQuery): boolean {
	return (
		params.get('kind') === query.kind &&
		params.get('language') === query.language &&
		params.get('bots') === query.bots &&
		params.get('cursor') === query.cursor &&
		QUERY_NAMES.every((name) => params.getAll(name).length <= 1)
	);
}

export function hasFilter({ kind, language, bots }: ChangeFilter): boolean {
	return kind !== null || language !== null || bots !== null;
}

export function buildChangeSearch(query: ChangeQuery): string {
	return createSearchParams(query).toString();
}

export function buildApiSearch(query: ChangeQuery, limit: number): string {
	const params = createSearchParams(query);
	params.set('limit', String(limit));
	return params.toString();
}

export function appendSearch(path: string, query: ChangeQuery): string {
	const search = buildChangeSearch(query);
	return search === '' ? path : `${path}?${search}`;
}

function createSearchParams({ kind, language, bots, cursor }: ChangeQuery): URLSearchParams {
	const params = new URLSearchParams();
	if (language !== null) params.set('language', language);
	if (kind !== null) params.set('kind', kind);
	if (bots !== null) params.set('bots', bots);
	if (cursor !== null) params.set('cursor', cursor);
	return params;
}

function readLanguage(value: string | null): string | null {
	return value !== null && CONTENT_LANGUAGES.includes(value) ? value : null;
}

function readCursor(value: string | null): string | null {
	if (value === null || value === '' || value.length > MAX_CURSOR_LENGTH) return null;
	return CONTROL_CHARACTERS.test(value) ? null : value;
}
