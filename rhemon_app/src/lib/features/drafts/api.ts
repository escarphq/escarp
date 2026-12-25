// SPDX-License-Identifier: AGPL-3.0-only

import {
	getApiJson,
	interpretResult,
	isRecord,
	readAll,
	sendApiJson,
	type ApiFailure,
	type ApiOutcome,
	type ApiPath
} from '#lib/api/client.ts';
import {
	DEFAULT_TEXT_KIND,
	readTextKind,
	type TextKind
} from '#lib/features/articles/text-kind.ts';
import {
	readArticle,
	readDocument,
	readRedactionGeneration,
	type PublishedArticle
} from '#lib/features/articles/api.ts';
import {
	CSRF_TOKEN_HEADER,
	loadAccount,
	loadCsrfToken,
	isUnauthenticated,
	type Account
} from '#lib/features/auth/api.ts';
import {
	readLicenceConsentState,
	toLicencePayload,
	type Licence,
	type LicenceConsentState
} from '#lib/features/articles/licence.ts';
import type { ArticleDocument } from '#lib/features/documents/types.ts';
import {
	readOwnProfileDocument,
	type OwnProfileDocument
} from '#lib/features/profiles/own-document.ts';

export type DraftKind = 'article' | 'profile';

export interface TranslationSource {
	articleId: string;
	revisionId: string;
}

export interface DraftMetadata {
	id: string;
	kind: DraftKind;
	version: number;
	articleId: string | null;
	baseRevisionId: string | null;
	slug: string | null;
	language: string;
	textKind?: TextKind | null;
	translationSource: TranslationSource | null;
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
	licenceConsent: LicenceConsentState | null;
}

export interface LoadedDraft extends SavedDraft {
	document: ArticleDocument;
	redactionGeneration: number;
}

export type DraftTarget =
	| {
			kind: 'new';
			slug: string | null;
			language: string;
			textKind?: TextKind;
			translationSource?: TranslationSource;
	  }
	| { kind: 'article'; articleId: string; baseRevisionId: string }
	| { kind: 'profile'; baseRevisionId: string | null; language: string };

export type DraftFilter = { articleId: string } | { kind: DraftKind };

export type PublicationRequest =
	{ kind: 'article'; summary: string; licence?: Licence } | { kind: 'profile'; licence?: Licence };

export type Publication =
	{ kind: 'article'; article: PublishedArticle } | { kind: 'profile'; profile: OwnProfileDocument };

export interface Credentials {
	account: Account;
	csrfToken: string;
}

export type CredentialsLookup =
	| { kind: 'signed-in'; credentials: Credentials }
	| { kind: 'signed-out' }
	| { kind: 'failed'; failure: ApiFailure };

export type DraftResult<T> = ApiOutcome<T>;

export interface DraftApi {
	loadCredentials: () => Promise<CredentialsLookup>;
	list: (filter?: DraftFilter) => Promise<DraftResult<DraftMetadata[]>>;
	load: (id: string) => Promise<DraftResult<LoadedDraft>>;
	create: (
		csrfToken: string,
		target: DraftTarget,
		document: ArticleDocument,
		redactionGeneration: number
	) => Promise<DraftResult<SavedDraft>>;
	save: (
		csrfToken: string,
		draft: Pick<DraftMetadata, 'id' | 'version'>,
		target: DraftTarget,
		document: ArticleDocument,
		redactionGeneration: number
	) => Promise<DraftResult<SavedDraft>>;
	publish: (
		csrfToken: string,
		draft: Pick<DraftMetadata, 'id' | 'version'>,
		request: PublicationRequest
	) => Promise<DraftResult<Publication>>;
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

function readTranslationSource(value: unknown): TranslationSource | null | undefined {
	if (value === null || value === undefined) return null;
	if (!isRecord(value)) return undefined;
	const { article_id: articleId, revision_id: revisionId } = value;
	return typeof articleId === 'string' && typeof revisionId === 'string'
		? { articleId, revisionId }
		: undefined;
}

function readMetadata(value: unknown): DraftMetadata | null {
	if (!isRecord(value)) return null;
	const { id, kind, version, language, title, updated_at: updatedAt } = value;
	const articleId = readNullableString(value.article_id);
	const baseRevisionId = readNullableString(value.base_revision_id);
	const slug = readNullableString(value.slug);
	const translationSource = readTranslationSource(value.translation_source);
	const textKind = readTextKind(value.text_kind) ?? null;
	if (typeof id !== 'string' || typeof version !== 'number' || typeof title !== 'string') {
		return null;
	}
	if (typeof updatedAt !== 'string' || (kind !== 'article' && kind !== 'profile')) return null;
	if (articleId === undefined || baseRevisionId === undefined) return null;
	if (slug === undefined || typeof language !== 'string') return null;
	if (translationSource === undefined) return null;
	return {
		id,
		kind,
		version,
		articleId,
		baseRevisionId,
		slug,
		language,
		textKind,
		translationSource,
		title,
		updatedAt
	};
}

function readDiagnostic(value: unknown): DraftDiagnostic | null {
	if (!isRecord(value) || typeof value.code !== 'string') return null;
	const location = typeof value.location === 'string' ? value.location : null;
	return { code: value.code, location };
}

function readDraftList(body: unknown): DraftMetadata[] | null {
	return isRecord(body) ? readAll(body.drafts, readMetadata) : null;
}

function readSavedDraft(body: unknown): SavedDraft | null {
	if (!isRecord(body)) return null;
	const draft = readMetadata(body.draft);
	const diagnostics = readAll(body.diagnostics, readDiagnostic);
	if (draft === null || diagnostics === null) return null;
	return { draft, diagnostics, licenceConsent: readLicenceConsentState(body.licence_consent) };
}

function readLoadedDraft(body: unknown): LoadedDraft | null {
	const saved = readSavedDraft(body);
	const document = isRecord(body) ? readDocument(body.document) : null;
	if (saved === null || document === null || !isRecord(body)) return null;
	return {
		...saved,
		document,
		redactionGeneration: readRedactionGeneration(body.redaction_generation)
	};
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

export function readDraftTarget(draft: DraftMetadata): DraftTarget {
	const { kind, articleId, baseRevisionId, slug, language, textKind, translationSource } = draft;
	if (kind === 'profile') return { kind, baseRevisionId, language };
	if (articleId !== null && baseRevisionId !== null) {
		return { kind: 'article', articleId, baseRevisionId };
	}
	return {
		kind: 'new',
		slug,
		language,
		textKind: textKind ?? DEFAULT_TEXT_KIND,
		...(translationSource && { translationSource })
	};
}

function describeFilter(filter: DraftFilter | undefined): string {
	if (filter === undefined) return '';
	return 'articleId' in filter
		? `?article=${encodeURIComponent(filter.articleId)}`
		: `?kind=${filter.kind}`;
}

function describeCreation(target: DraftTarget): Record<string, unknown> {
	switch (target.kind) {
		case 'new':
			return {
				kind: 'article',
				...describeBinding(target),
				translation_source_revision_id: target.translationSource?.revisionId
			};
		case 'article':
			return {
				kind: 'article',
				article_id: target.articleId,
				base_revision_id: target.baseRevisionId
			};
		case 'profile':
			return { kind: 'profile', ...describeBinding(target) };
	}
}

function describeBinding(target: DraftTarget): Record<string, unknown> {
	switch (target.kind) {
		case 'new':
			return {
				slug: target.slug ?? undefined,
				language: target.language,
				text_kind: target.textKind
			};
		case 'article':
			return { base_revision_id: target.baseRevisionId };
		case 'profile':
			return {
				base_revision_id: target.baseRevisionId ?? undefined,
				language: target.language
			};
	}
}

function readPublishedArticle(body: unknown): Publication | null {
	const article = readArticle(body);
	return article && { kind: 'article', article };
}

function readPublishedProfile(body: unknown): Publication | null {
	const profile = readOwnProfileDocument(body);
	return profile && { kind: 'profile', profile };
}

export const draftApi: DraftApi = {
	loadCredentials,

	async list(filter) {
		return interpretResult(
			await getApiJson(`/api/v1/drafts${describeFilter(filter)}`, limitDuration()),
			readDraftList
		);
	},

	async load(id) {
		return interpretResult(await getApiJson(draftPath(id), limitDuration()), readLoadedDraft);
	},

	async create(csrfToken, target, document, redactionGeneration) {
		const result = await sendApiJson(
			'POST',
			'/api/v1/drafts',
			{ ...describeCreation(target), document, redaction_generation: redactionGeneration },
			{ [CSRF_TOKEN_HEADER]: csrfToken },
			limitDuration()
		);
		return interpretResult(result, readSavedDraft);
	},

	async save(csrfToken, draft, target, document, redactionGeneration) {
		const result = await sendApiJson(
			'PUT',
			draftPath(draft.id),
			{
				version: draft.version,
				...describeBinding(target),
				document,
				redaction_generation: redactionGeneration
			},
			{ [CSRF_TOKEN_HEADER]: csrfToken },
			limitDuration()
		);
		return interpretResult(result, readSavedDraft);
	},

	async publish(csrfToken, draft, request) {
		const summary = request.kind === 'article' ? request.summary : undefined;
		const result = await sendApiJson(
			'POST',
			`${draftPath(draft.id)}/publish`,
			{
				version: draft.version,
				summary,
				licence: request.licence && toLicencePayload(request.licence)
			},
			{ [CSRF_TOKEN_HEADER]: csrfToken },
			limitDuration()
		);
		return interpretResult(
			result,
			request.kind === 'article' ? readPublishedArticle : readPublishedProfile
		);
	}
};
