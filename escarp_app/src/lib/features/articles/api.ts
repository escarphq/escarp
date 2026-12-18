// SPDX-License-Identifier: AGPL-3.0-only

import { error } from '@sveltejs/kit';
import { isRecord, loadPublicApiJson, type ApiFetch, type ApiResult } from '#lib/api/client.ts';
import type { ArticleDocument } from '#lib/features/documents/types.ts';

export const REVISION_PAGE_SIZE = 25;

const UUID_PATTERN = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;

export interface RevisionAuthor {
	id: string;
	username: string;
}

export interface RevisionInfo {
	id: string;
	parentId: string | null;
	author: RevisionAuthor;
	summary: string;
	createdAt: string;
}

export interface PublishedArticle {
	id: string;
	slug: string;
	title: string;
	revision: RevisionInfo;
	document: ArticleDocument;
}

export interface RevisionPage {
	revisions: RevisionInfo[];
	nextCursor: string | null;
}

export type ArticleLoadFailure = 'not-found' | 'unavailable';

export type ArticleLoad<T> = { ok: true; value: T } | { ok: false; failure: ArticleLoadFailure };

export function requireLoaded<T>(load: ArticleLoad<T>): T {
	if (load.ok) return load.value;
	if (load.failure === 'not-found') error(404, 'Article not found');
	error(503, 'Article temporarily unavailable');
}

export function isRevisionId(value: string): boolean {
	return UUID_PATTERN.test(value);
}

export function loadArticle(
	fetch: ApiFetch,
	article: string
): Promise<ArticleLoad<PublishedArticle>> {
	return loadResource(fetch, `/api/v1/articles/${encodeURIComponent(article)}`, readArticle);
}

export function loadArticleRevision(
	fetch: ApiFetch,
	article: string,
	revisionId: string
): Promise<ArticleLoad<PublishedArticle>> {
	return loadResource(
		fetch,
		`/api/v1/articles/${encodeURIComponent(article)}/revisions/${encodeURIComponent(revisionId)}`,
		readArticle
	);
}

export function loadRevisionPage(
	fetch: ApiFetch,
	article: string,
	cursor: string | null
): Promise<ArticleLoad<RevisionPage>> {
	const query = new URLSearchParams({ limit: String(REVISION_PAGE_SIZE) });
	if (cursor !== null) query.set('cursor', cursor);
	return loadResource(
		fetch,
		`/api/v1/articles/${encodeURIComponent(article)}/revisions?${query.toString()}`,
		readRevisionPage
	);
}

async function loadResource<T>(
	fetch: ApiFetch,
	path: `/api/v1/${string}`,
	read: (body: unknown) => T | null
): Promise<ArticleLoad<T>> {
	return interpretResult(await loadPublicApiJson(fetch, path), read);
}

function interpretResult<T>(result: ApiResult, read: (body: unknown) => T | null): ArticleLoad<T> {
	if (!result.ok) {
		const notFound = result.failure.kind === 'error' && result.failure.status === 404;
		return { ok: false, failure: notFound ? 'not-found' : 'unavailable' };
	}
	const value = read(result.body);
	return value === null ? { ok: false, failure: 'unavailable' } : { ok: true, value };
}

function readString(value: unknown): string | null {
	return typeof value === 'string' ? value : null;
}

function readAuthor(value: unknown): RevisionAuthor | null {
	if (!isRecord(value)) return null;
	const id = readString(value.id);
	const username = readString(value.username);
	return id === null || username === null ? null : { id, username };
}

function readRevision(value: unknown): RevisionInfo | null {
	if (!isRecord(value)) return null;
	const id = readString(value.id);
	const author = readAuthor(value.author);
	const summary = readString(value.summary);
	const createdAt = readString(value.created_at);
	const parentId = value.parent_id === null ? null : readString(value.parent_id);
	if (id === null || author === null || summary === null || createdAt === null) return null;
	if (parentId === null && value.parent_id !== null) return null;
	return { id, parentId, author, summary, createdAt };
}

function readDocument(value: unknown): ArticleDocument | null {
	if (!isRecord(value)) return null;
	const { schema, root, nodes, sources } = value;
	if (typeof schema !== 'number' || typeof root !== 'string') return null;
	if (!isRecord(nodes) || !isRecord(sources)) return null;
	return value as ArticleDocument;
}

function readArticle(body: unknown): PublishedArticle | null {
	if (!isRecord(body)) return null;
	const id = readString(body.id);
	const slug = readString(body.slug);
	const title = readString(body.title);
	const revision = readRevision(body.revision);
	const document = readDocument(body.document);
	if (id === null || slug === null || title === null || revision === null || document === null) {
		return null;
	}
	return { id, slug, title, revision, document };
}

function readRevisionPage(body: unknown): RevisionPage | null {
	if (!isRecord(body) || !Array.isArray(body.revisions)) return null;
	const revisions: RevisionInfo[] = [];
	for (const entry of body.revisions) {
		const revision = readRevision(entry);
		if (revision === null) return null;
		revisions.push(revision);
	}
	const nextCursor = body.next_cursor === null ? null : readString(body.next_cursor);
	if (nextCursor === null && body.next_cursor !== null) return null;
	return { revisions, nextCursor };
}
