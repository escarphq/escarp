// SPDX-License-Identifier: AGPL-3.0-only

import {
	getApiJson,
	isRecord,
	sendApiJson,
	type ApiFailure,
	type ApiPath,
	type ApiResult
} from '#lib/api/client.ts';
import { readArticle, readDocument, type PublishedArticle } from '#lib/features/articles/api.ts';
import {
	CSRF_TOKEN_HEADER,
	loadAccount,
	loadCsrfToken,
	isUnauthenticated,
	UNEXPECTED_RESPONSE,
	type Account
} from '#lib/features/auth/api.ts';
import type { ArticleDocument } from '#lib/features/documents/types.ts';

export interface DraftMetadata {
	id: string;
	version: number;
	articleId: string | null;
	baseRevisionId: string | null;
	slug: string | null;
	title: string;
	updatedAt: string;
}

export interface DraftDiagnostic {
	code: string;
	location: string | null;
}

export interface SavedDraft {
	draft: DraftMetadata;
	diagnostics: readonly DraftDiagnostic[];
}

export interface LoadedDraft extends SavedDraft {
	document: ArticleDocument;
}

export type DraftTarget =
	| { kind: 'new'; slug: string | null }
	| { kind: 'article'; articleId: string; baseRevisionId: string };

export interface Credentials {
	account: Account;
	csrfToken: string;
}

export type CredentialsLookup =
	| { kind: 'signed-in'; credentials: Credentials }
	| { kind: 'signed-out' }
	| { kind: 'failed'; failure: ApiFailure };

export type DraftResult<T> = { ok: true; value: T } | { ok: false; failure: ApiFailure };

export interface DraftApi {
	loadCredentials: () => Promise<CredentialsLookup>;
	list: (articleId?: string) => Promise<DraftResult<DraftMetadata[]>>;
	load: (id: string) => Promise<DraftResult<LoadedDraft>>;
	create: (
		csrfToken: string,
		target: DraftTarget,
		document: ArticleDocument
	) => Promise<DraftResult<SavedDraft>>;
	save: (
		csrfToken: string,
		draft: Pick<DraftMetadata, 'id' | 'version'>,
		target: DraftTarget,
		document: ArticleDocument
	) => Promise<DraftResult<SavedDraft>>;
	publish: (
		csrfToken: string,
		draft: Pick<DraftMetadata, 'id' | 'version'>,
		summary: string
	) => Promise<DraftResult<PublishedArticle>>;
}

const REQUEST_TIMEOUT_MS = 30_000;

function draftPath(id: string): ApiPath {
	return `/api/v1/drafts/${encodeURIComponent(id)}`;
}

function limitDuration(): AbortSignal {
	return AbortSignal.timeout(REQUEST_TIMEOUT_MS);
}

function readNullableString(value: unknown): string | null | undefined {
	return value === null || typeof value === 'string' ? value : undefined;
}

function readMetadata(value: unknown): DraftMetadata | null {
	if (!isRecord(value)) return null;
	const { id, version, title, updated_at: updatedAt } = value;
	const articleId = readNullableString(value.article_id);
	const baseRevisionId = readNullableString(value.base_revision_id);
	const slug = readNullableString(value.slug);
	if (typeof id !== 'string' || typeof version !== 'number' || typeof title !== 'string') {
		return null;
	}
	if (typeof updatedAt !== 'string') return null;
	if (articleId === undefined || baseRevisionId === undefined || slug === undefined) return null;
	return { id, version, articleId, baseRevisionId, slug, title, updatedAt };
}

function readDiagnostic(value: unknown): DraftDiagnostic | null {
	if (!isRecord(value) || typeof value.code !== 'string') return null;
	const location = typeof value.location === 'string' ? value.location : null;
	return { code: value.code, location };
}

function readAll<T>(value: unknown, read: (entry: unknown) => T | null): T[] | null {
	if (!Array.isArray(value)) return null;
	const entries = value.map(read);
	return entries.includes(null) ? null : (entries as T[]);
}

function readDraftList(body: unknown): DraftMetadata[] | null {
	return isRecord(body) ? readAll(body.drafts, readMetadata) : null;
}

function readSavedDraft(body: unknown): SavedDraft | null {
	if (!isRecord(body)) return null;
	const draft = readMetadata(body.draft);
	const diagnostics = readAll(body.diagnostics, readDiagnostic);
	return draft === null || diagnostics === null ? null : { draft, diagnostics };
}

function readLoadedDraft(body: unknown): LoadedDraft | null {
	const saved = readSavedDraft(body);
	const document = isRecord(body) ? readDocument(body.document) : null;
	return saved === null || document === null ? null : { ...saved, document };
}

function interpret<T>(result: ApiResult, read: (body: unknown) => T | null): DraftResult<T> {
	if (!result.ok) return result;
	const value = read(result.body);
	return value === null ? { ok: false, failure: UNEXPECTED_RESPONSE } : { ok: true, value };
}

async function loadCredentials(): Promise<CredentialsLookup> {
	const csrfToken = await loadCsrfToken();
	if (!csrfToken.ok) {
		return isUnauthenticated(csrfToken.failure)
			? { kind: 'signed-out' }
			: { kind: 'failed', failure: csrfToken.failure };
	}
	const lookup = await loadAccount();
	if (lookup.kind !== 'signed-in') return lookup;
	return {
		kind: 'signed-in',
		credentials: { account: lookup.account, csrfToken: csrfToken.token }
	};
}

export const draftApi: DraftApi = {
	loadCredentials,

	async list(articleId) {
		const query = articleId === undefined ? '' : `?article=${encodeURIComponent(articleId)}`;
		return interpret(await getApiJson(`/api/v1/drafts${query}`, limitDuration()), readDraftList);
	},

	async load(id) {
		return interpret(await getApiJson(draftPath(id), limitDuration()), readLoadedDraft);
	},

	async create(csrfToken, target, document) {
		const binding =
			target.kind === 'article'
				? { article_id: target.articleId, base_revision_id: target.baseRevisionId }
				: { slug: target.slug ?? undefined };
		const result = await sendApiJson(
			'POST',
			'/api/v1/drafts',
			{ kind: 'article', ...binding, document },
			{ [CSRF_TOKEN_HEADER]: csrfToken },
			limitDuration()
		);
		return interpret(result, readSavedDraft);
	},

	async save(csrfToken, draft, target, document) {
		const binding =
			target.kind === 'article'
				? { base_revision_id: target.baseRevisionId }
				: { slug: target.slug ?? undefined };
		const result = await sendApiJson(
			'PUT',
			draftPath(draft.id),
			{ version: draft.version, ...binding, document },
			{ [CSRF_TOKEN_HEADER]: csrfToken },
			limitDuration()
		);
		return interpret(result, readSavedDraft);
	},

	async publish(csrfToken, draft, summary) {
		const result = await sendApiJson(
			'POST',
			`${draftPath(draft.id)}/publish`,
			{ version: draft.version, summary },
			{ [CSRF_TOKEN_HEADER]: csrfToken },
			limitDuration()
		);
		return interpret(result, readArticle);
	}
};
