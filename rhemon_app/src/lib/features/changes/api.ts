// SPDX-License-Identifier: AGPL-3.0-only

import {
	interpretResult,
	isRecord,
	loadPublicApiJson,
	readAll,
	type ApiFetch,
	type ApiOutcome,
	type ApiPath
} from '#lib/api/client.ts';
import {
	readNextCursor,
	readSlug,
	readString,
	type RevisionAuthor
} from '#lib/features/articles/api.ts';
import { readTextKind, type TextKind } from '#lib/features/articles/text-kind.ts';
import { readContentLanguage } from '#lib/features/documents/content-language.ts';
import { buildApiSearch, type ChangeQuery } from './query.ts';

export type ChangeScope = { kind: 'all' } | { kind: 'account'; username: string };

export interface ChangeArticle {
	id: string;
	language: string;
	slug: string;
	title: string;
	titleRedacted: boolean;
	textKind?: TextKind;
}

export interface ChangeRevision {
	id: string;
	parentId: string | null;
	summary: string;
	summaryRedacted: boolean;
	restoredFromRevisionId: string | null;
	revertedRevisionId: string | null;
	translationSource: { articleId: string; revisionId: string } | null;
}

export interface AddressChangeDetails {
	type: 'address';
	previousLanguage: string;
	language: string;
	previousSlug: string | null;
	slug: string | null;
	reason: string | null;
	reasonRedacted: boolean;
}

export interface TextKindChangeDetails {
	type: 'text_kind';
	previousTextKind: TextKind | undefined;
	textKind: TextKind | undefined;
}

export interface TranslationChangeDetails {
	type: 'translation';
	linkedArticle: ChangeArticle | null;
}

export type ChangeDetails = AddressChangeDetails | TextKindChangeDetails | TranslationChangeDetails;

export interface Change {
	id: string;
	kind: string;
	createdAt: string;
	article: ChangeArticle;
	actor: RevisionAuthor | null;
	revision: ChangeRevision | null;
	details: ChangeDetails | null;
}

export interface ChangePage {
	changes: Change[];
	nextCursor: string | null;
}

export async function loadChangePage(
	fetch: ApiFetch,
	scope: ChangeScope,
	query: ChangeQuery,
	limit: number
): Promise<ApiOutcome<ChangePage>> {
	const path = resolveChangesEndpoint(scope, buildApiSearch(query, limit));
	return interpretResult(await loadPublicApiJson(fetch, path), readChangePage);
}

function resolveChangesEndpoint(scope: ChangeScope, search: string): ApiPath {
	if (scope.kind === 'all') return `/api/v1/changes?${search}`;
	return `/api/v1/users/${encodeURIComponent(scope.username)}/contributions?${search}`;
}

export function readChangePage(body: unknown): ChangePage | null {
	if (!isRecord(body)) return null;
	const changes = readAll(body.changes, readChange);
	const nextCursor = readNextCursor(body.next_cursor);
	if (changes === null || nextCursor === undefined) return null;
	return { changes, nextCursor };
}

function readChange(value: unknown): Change | null {
	if (!isRecord(value)) return null;
	const id = readString(value.id);
	const kind = readString(value.kind);
	const createdAt = readString(value.created_at);
	const article = readChangeArticle(value.article);
	if (id === null || kind === null || createdAt === null || article === null) return null;
	if (Number.isNaN(new Date(createdAt).getTime())) return null;
	return {
		id,
		kind,
		createdAt,
		article,
		actor: readActor(value.actor),
		revision: readChangeRevision(value.revision),
		details: readChangeDetails(kind, value.details)
	};
}

export function readActor(value: unknown): RevisionAuthor | null {
	if (!isRecord(value)) return null;
	const id = readString(value.id);
	const username = readString(value.username)?.trim();
	return id === null || !username ? null : { id, username };
}

export function readChangeArticle(value: unknown): ChangeArticle | null {
	if (!isRecord(value)) return null;
	const id = readString(value.id);
	const title = readString(value.title);
	if (id === null || title === null) return null;
	return {
		id,
		language: readContentLanguage(value.language),
		slug: readSlug(value.slug) ?? id,
		title,
		titleRedacted: value.title_redacted === true,
		textKind: readTextKind(value.text_kind)
	};
}

function readChangeRevision(value: unknown): ChangeRevision | null {
	if (!isRecord(value)) return null;
	const id = readString(value.id);
	if (id === null) return null;
	const source = value.translation_source;
	const sourceArticleId = isRecord(source) ? readString(source.article_id) : null;
	const sourceRevisionId = isRecord(source) ? readString(source.revision_id) : null;
	return {
		id,
		parentId: readString(value.parent_id),
		summary: readString(value.summary) ?? '',
		summaryRedacted: value.summary_redacted === true,
		restoredFromRevisionId: readString(value.restored_from_revision_id),
		revertedRevisionId: readString(value.reverted_revision_id),
		translationSource:
			sourceArticleId === null || sourceRevisionId === null
				? null
				: { articleId: sourceArticleId, revisionId: sourceRevisionId }
	};
}

function readChangeDetails(kind: string, value: unknown): ChangeDetails | null {
	if (!isRecord(value)) return null;
	if (kind === 'language_changed' || kind === 'address_changed') return readAddressDetails(value);
	if (kind === 'text_kind_changed') {
		return {
			type: 'text_kind',
			previousTextKind: readTextKind(value.previous_text_kind),
			textKind: readTextKind(value.text_kind)
		};
	}
	if (kind === 'translation_linked' || kind === 'translation_unlinked') {
		return { type: 'translation', linkedArticle: readChangeArticle(value.linked_article) };
	}
	return null;
}

function readAddressDetails(value: Record<string, unknown>): AddressChangeDetails {
	return {
		type: 'address',
		previousLanguage: readContentLanguage(value.previous_language),
		language: readContentLanguage(value.language),
		previousSlug: readSlug(value.previous_slug),
		slug: readSlug(value.slug),
		reason: readString(value.reason),
		reasonRedacted: value.reason_redacted === true
	};
}
