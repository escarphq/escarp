// SPDX-License-Identifier: AGPL-3.0-only

import { error } from '@sveltejs/kit';
import {
	isRecord,
	loadPrivateApiJson,
	loadPublicApiJson,
	selectReadCredentials,
	type ApiFetch,
	type ApiPath,
	type ApiResult
} from '#lib/api/client.ts';
import { readContentLanguage } from '#lib/features/documents/content-language.ts';
import { resolveImageCrop, resolveImageFit } from '#lib/features/documents/image-crop.ts';
import type { ArticleDocument, ImageCrop, ImageFit } from '#lib/features/documents/types.ts';
import { createResolvedMedia, readCredit, readVariants } from '#lib/features/media/api.ts';
import { readIdentityKind, type IdentityKind } from '#lib/features/profiles/identity-kind.ts';
import type { ResolvedMedia } from '#lib/features/reader/media.ts';
import { readLicence, type Licence } from './licence.ts';
import { readTextKind, type TextKind } from './text-kind.ts';

export const REVISION_PAGE_SIZE = 25;
export const ARTICLE_LIST_PAGE_SIZE = 50;

const ADDRESS_CHANGE_KIND = 'address';
const TEXT_KIND_CHANGE_KIND = 'text_kind';
const VERSION_CHANGE_KINDS: ReadonlySet<string> = new Set(['translated', 'linked', 'unlinked']);

const UUID_PATTERN = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;
const SLUG_PATTERN = /^[a-z0-9]+(-[a-z0-9]+)*$/;

interface ActorReference {
	id: string;
	username: string;
}

export interface RevisionAuthor extends ActorReference {
	kind: IdentityKind;
}

export interface RestoredRevision {
	revisionId: string;
	createdAt: string;
}

export interface RevisionInfo {
	id: string;
	parentId: string | null;
	author: RevisionAuthor | null;
	summary: string;
	createdAt: string;
	restoredFrom?: RestoredRevision;
	revertedRevisionId?: string;
	licence?: Licence;
	redactedAt?: string;
	summaryRedacted?: boolean;
}

export interface TranslationSource {
	articleId: string;
	revisionId: string;
	language: string;
	slug: string;
	title: string;
	createdAt: string;
	addressRemoved?: boolean;
}

export interface PublishedArticle {
	id: string;
	slug: string;
	language: string;
	title: string;
	revision: RevisionInfo;
	document: ArticleDocument;
	redactionGeneration?: number;
	translationSource: TranslationSource | null;
	textKind?: TextKind;
	titleRedacted?: boolean;
}

export interface ArticleHeading {
	slug: string;
	language: string;
	title: string;
}

export interface RevisionPage extends ArticleHeading {
	headRevisionId: string;
	revisions: RevisionInfo[];
	nextCursor: string | null;
	titleRedacted?: boolean;
}

export interface AddressChange {
	id: string;
	kind: 'address';
	previousLanguage: string;
	language: string;
	previousSlug: string | null;
	slug: string | null;
	reason: string | null;
	reasonRedacted?: boolean;
	previousAddressRemoved?: boolean;
	addressRemoved?: boolean;
	changedBy: RevisionAuthor | null;
	createdAt: string;
}

export interface ArticleVersion extends ArticleHeading {
	articleId: string;
	addressRemoved?: boolean;
}

export interface VersionChange {
	id: string;
	kind: 'translated' | 'linked' | 'unlinked';
	article: ArticleVersion;
	linkedArticle: ArticleVersion | null;
	changedBy: RevisionAuthor | null;
	createdAt: string;
}

export interface TextKindChange {
	id: string;
	kind: 'text_kind';
	previousTextKind: TextKind;
	textKind: TextKind;
	changedBy: RevisionAuthor | null;
	createdAt: string;
}

export type LanguageHistoryEntry = AddressChange | VersionChange | TextKindChange;

export interface AddressChangePage {
	changes: LanguageHistoryEntry[];
	nextCursor: string | null;
}

export interface ArticleHead extends ArticleHeading {
	headRevisionId: string;
}

export interface ArticleListImage {
	media: ResolvedMedia;
	alt: string;
	crop?: ImageCrop;
	fit: ImageFit;
}

export interface ArticleListPreview {
	excerpt: string;
	image?: ArticleListImage;
}

export interface ArticleListEntry {
	id: string;
	slug: string;
	language: string;
	title: string;
	createdAt: string;
	updatedAt: string;
	revision: RevisionInfo;
	preview?: ArticleListPreview | null;
	textKind?: TextKind;
	titleRedacted?: boolean;
}

export interface ArticleListPage {
	articles: ArticleListEntry[];
	nextCursor: string | null;
}

export interface ArticleListRequest {
	cursor: string | null;
	limit: number;
	include?: 'preview';
}

export interface ArticleLink {
	id: string;
	slug: string;
	language: string;
}

export type ArticleLoadFailure = 'not-found' | 'unavailable';

export type ArticleLoad<T> = { ok: true; value: T } | { ok: false; failure: ArticleLoadFailure };

export function requireLoaded<T>(load: ArticleLoad<T>): T {
	if (load.ok) return load.value;
	if (load.failure === 'not-found') error(404, 'Article not found');
	error(503, 'Article temporarily unavailable');
}

export function isUuid(value: string): boolean {
	return UUID_PATTERN.test(value);
}

export function loadArticle(
	fetch: ApiFetch,
	article: string,
	signal?: AbortSignal
): Promise<ArticleLoad<PublishedArticle>> {
	return loadResource(fetch, articlePath(article), readArticle, undefined, signal);
}

export function loadCurrentArticle(
	fetch: ApiFetch,
	article: string
): Promise<ArticleLoad<PublishedArticle>> {
	return loadResource(fetch, articlePath(article), readArticle, 'no-cache');
}

export async function loadEditableArticle(
	fetch: ApiFetch,
	article: string
): Promise<ArticleLoad<PublishedArticle>> {
	const generation = await loadRedactionGeneration(fetch, article);
	if (!generation.ok) return generation;
	const loaded = await loadCurrentArticle(fetch, article);
	return withGeneration(loaded, generation.value);
}

export async function loadEditableRevision(
	fetch: ApiFetch,
	article: string,
	revisionId: string,
	cache?: RequestCache
): Promise<ArticleLoad<PublishedArticle>> {
	const generation = await loadRedactionGeneration(fetch, article);
	if (!generation.ok) return generation;
	const loaded = await loadArticleRevision(fetch, article, revisionId, cache);
	return withGeneration(loaded, generation.value);
}

async function loadRedactionGeneration(
	fetch: ApiFetch,
	article: string
): Promise<ArticleLoad<number>> {
	const result = await loadPrivateApiJson(fetch, `${articlePath(article)}/redaction-generation`);
	if (!result.ok && result.failure.kind === 'error' && result.failure.status === 401) {
		return { ok: true, value: 0 };
	}
	return interpretResult(result, (body) =>
		isRecord(body) ? readRedactionGeneration(body.redaction_generation) : null
	);
}

function withGeneration(
	load: ArticleLoad<PublishedArticle>,
	redactionGeneration: number
): ArticleLoad<PublishedArticle> {
	return load.ok ? { ok: true, value: { ...load.value, redactionGeneration } } : load;
}

function articlePath(article: string): ApiPath {
	return `/api/v1/articles/${encodeURIComponent(article)}`;
}

const REFRESH_TIMEOUT_MS = 10_000;

export async function refreshArticleResponses(fetch: ApiFetch, article: string): Promise<void> {
	const signal = AbortSignal.timeout(REFRESH_TIMEOUT_MS);
	const paths = [
		articlePath(article),
		`/api/v1/articles/${encodeURIComponent(article)}/revisions?limit=1`,
		`/api/v1/articles/${encodeURIComponent(article)}/revisions?limit=${REVISION_PAGE_SIZE}`
	];
	await Promise.allSettled(
		paths.map((path) =>
			fetch(path, {
				credentials: selectReadCredentials(),
				cache: 'reload',
				headers: { Accept: 'application/json' },
				signal
			})
		)
	);
}

export function loadArticleRevision(
	fetch: ApiFetch,
	article: string,
	revisionId: string,
	cache?: RequestCache
): Promise<ArticleLoad<PublishedArticle>> {
	return loadResource(
		fetch,
		`/api/v1/articles/${encodeURIComponent(article)}/revisions/${encodeURIComponent(revisionId)}`,
		readArticle,
		cache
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

export async function loadArticleHead(
	fetch: ApiFetch,
	article: string
): Promise<ArticleLoad<ArticleHead>> {
	const page = await loadResource(
		fetch,
		`/api/v1/articles/${encodeURIComponent(article)}/revisions?limit=1`,
		readRevisionPage
	);
	if (!page.ok) return page;
	const { headRevisionId, slug, language, title } = page.value;
	return { ok: true, value: { headRevisionId, slug, language, title } };
}

export function loadAddressChangePage(
	fetch: ApiFetch,
	article: string,
	cursor: string | null
): Promise<ArticleLoad<AddressChangePage>> {
	return loadAddressChanges(fetch, article, REVISION_PAGE_SIZE, cursor);
}

export async function loadLastAddressChange(
	fetch: ApiFetch,
	article: string
): Promise<LanguageHistoryEntry | null> {
	const page = await loadAddressChanges(fetch, article, 1, null);
	return page.ok ? (page.value.changes.at(0) ?? null) : null;
}

function loadAddressChanges(
	fetch: ApiFetch,
	article: string,
	limit: number,
	cursor: string | null
): Promise<ArticleLoad<AddressChangePage>> {
	const query = new URLSearchParams({ limit: String(limit) });
	if (cursor !== null) query.set('cursor', cursor);
	return loadResource(
		fetch,
		`/api/v1/articles/${encodeURIComponent(article)}/language-address-changes?${query.toString()}`,
		readAddressChangePage
	);
}

export function loadArticleList(
	fetch: ApiFetch,
	request: ArticleListRequest
): Promise<ArticleLoad<ArticleListPage>> {
	const query = new URLSearchParams({ limit: String(request.limit) });
	if (request.cursor !== null) query.set('cursor', request.cursor);
	if (request.include !== undefined) query.set('include', request.include);
	return loadResource(fetch, `/api/v1/articles?${query.toString()}`, readArticleListPage);
}

export function loadRandomArticle(fetch: ApiFetch): Promise<ArticleLoad<ArticleLink>> {
	return loadResource(fetch, '/api/v1/articles/random', readRandomArticle);
}

export async function loadResource<T>(
	fetch: ApiFetch,
	path: ApiPath,
	read: (body: unknown) => T | null,
	cache?: RequestCache,
	signal?: AbortSignal
): Promise<ArticleLoad<T>> {
	return interpretResult(await loadPublicApiJson(fetch, path, signal, cache), read);
}

function interpretResult<T>(result: ApiResult, read: (body: unknown) => T | null): ArticleLoad<T> {
	if (!result.ok) {
		const notFound =
			result.failure.kind === 'error' &&
			(result.failure.status === 404 || result.failure.status === 400);
		return { ok: false, failure: notFound ? 'not-found' : 'unavailable' };
	}
	const value = read(result.body);
	return value === null ? { ok: false, failure: 'unavailable' } : { ok: true, value };
}

export function readString(value: unknown): string | null {
	return typeof value === 'string' ? value : null;
}

export function readSlug(value: unknown): string | null {
	return typeof value === 'string' && SLUG_PATTERN.test(value) ? value : null;
}

export function readNextCursor(value: unknown): string | null | undefined {
	if (value === null) return null;
	return typeof value === 'string' ? value : undefined;
}

function readActorReference(value: unknown): ActorReference | null {
	if (!isRecord(value)) return null;
	const id = readString(value.id);
	const username = readString(value.username)?.trim();
	return id === null || !username ? null : { id, username };
}

export function readAuthor(value: unknown): RevisionAuthor | null {
	const actor = readActorReference(value);
	if (actor === null || !isRecord(value)) return null;
	return { ...actor, kind: readIdentityKind(value.kind) };
}

export function readRevision(value: unknown): RevisionInfo | null {
	if (!isRecord(value)) return null;
	const id = readString(value.id);
	const author = readAuthor(value.author);
	const summary = readString(value.summary);
	const createdAt = readString(value.created_at);
	const parentId = value.parent_id === null ? null : readString(value.parent_id);
	const restoredFrom = readRestoredRevision(value.restored_from);
	if (id === null || summary === null || createdAt === null) return null;
	if (parentId === null && value.parent_id !== null) return null;
	if (restoredFrom === undefined) return null;
	const licence = readLicence(value.licence) ?? undefined;
	const redactedAt = readString(value.redacted_at) ?? undefined;
	return {
		id,
		parentId,
		author,
		summary,
		createdAt,
		restoredFrom: restoredFrom ?? undefined,
		revertedRevisionId: readString(value.reverted_revision_id) ?? undefined,
		licence,
		redactedAt,
		summaryRedacted: value.summary_redacted === true ? true : undefined
	};
}

function readRestoredRevision(value: unknown): RestoredRevision | null | undefined {
	if (value === undefined || value === null) return null;
	if (!isRecord(value)) return undefined;
	const revisionId = readString(value.revision_id);
	const createdAt = readString(value.created_at);
	if (revisionId === null || createdAt === null) return undefined;
	return { revisionId, createdAt };
}

export function readDocument(value: unknown): ArticleDocument | null {
	if (!isRecord(value)) return null;
	const { schema, root, nodes, sources } = value;
	if (typeof schema !== 'number' || typeof root !== 'string') return null;
	if (!isRecord(nodes) || !isRecord(sources)) return null;
	return value as ArticleDocument;
}

export function readRedactionGeneration(value: unknown): number {
	return typeof value === 'number' && Number.isSafeInteger(value) && value >= 0 ? value : 0;
}

export function readArticle(body: unknown): PublishedArticle | null {
	if (!isRecord(body)) return null;
	const id = readString(body.id);
	const slug = readString(body.slug);
	const title = readString(body.title);
	const revision = readRevision(body.revision);
	const document = readDocument(body.document);
	if (id === null || slug === null || title === null || revision === null || document === null) {
		return null;
	}
	const translationSource = readTranslationSource(body.translation_source);
	if (translationSource === undefined) return null;
	const language = readContentLanguage(body.language);
	return {
		id,
		slug,
		language,
		title,
		revision,
		document,
		translationSource,
		textKind: readTextKind(body.text_kind),
		titleRedacted: body.title_redacted === true ? true : undefined
	};
}

function readTranslationSource(value: unknown): TranslationSource | null | undefined {
	if (value === null || value === undefined) return null;
	if (!isRecord(value)) return undefined;
	const article = readHistoryArticleVersion(value);
	const revisionId = readString(value.revision_id);
	const createdAt = readString(value.created_at);
	if (article === null || revisionId === null || createdAt === null) return undefined;
	const { articleId, language, slug, title, addressRemoved } = article;
	return { articleId, revisionId, language, slug, title, createdAt, addressRemoved };
}

export function readArticleVersion(value: unknown): ArticleVersion | null {
	if (!isRecord(value)) return null;
	const articleId = readString(value.article_id);
	const slug = readSlug(value.slug);
	const title = readString(value.title);
	if (articleId === null || slug === null || title === null) return null;
	return { articleId, language: readContentLanguage(value.language), slug, title };
}

function readHistoryArticleVersion(value: unknown): ArticleVersion | null {
	if (!isRecord(value)) return null;
	if (value.slug !== null) return readArticleVersion(value);
	const articleId = readString(value.article_id);
	const title = readString(value.title);
	if (articleId === null || title === null) return null;
	return {
		articleId,
		language: readContentLanguage(value.language),
		slug: '',
		title,
		addressRemoved: true
	};
}

export function readEntries<T>(value: unknown, read: (entry: unknown) => T | null): T[] | null {
	if (!Array.isArray(value)) return null;
	const entries: T[] = [];
	for (const entry of value) {
		const item = read(entry);
		if (item === null) return null;
		entries.push(item);
	}
	return entries;
}

function readRevisionPage(body: unknown): RevisionPage | null {
	if (!isRecord(body)) return null;
	const headRevisionId = readString(body.head_revision_id);
	const slug = readSlug(body.slug);
	const title = readString(body.title);
	const revisions = readEntries(body.revisions, readRevision);
	const nextCursor = readNextCursor(body.next_cursor);
	if (headRevisionId === null || slug === null || title === null) return null;
	if (revisions === null || nextCursor === undefined) return null;
	const language = readContentLanguage(body.language);
	const titleRedacted = body.title_redacted === true ? true : undefined;
	return { headRevisionId, slug, language, title, revisions, nextCursor, titleRedacted };
}

function readAddressChange(value: unknown): AddressChange | null {
	if (!isRecord(value)) return null;
	const id = readString(value.id);
	const createdAt = readString(value.created_at);
	if (id === null || createdAt === null) return null;
	const previousSlug = readSlug(value.previous_slug);
	const slug = readSlug(value.slug);
	return {
		id,
		kind: ADDRESS_CHANGE_KIND,
		previousLanguage: readContentLanguage(value.previous_language),
		language: readContentLanguage(value.language),
		previousSlug,
		slug,
		previousAddressRemoved: isRemovedAddress(value.previous_slug, value.previous_address_id),
		addressRemoved: isRemovedAddress(value.slug, value.address_id),
		reason: readString(value.reason),
		reasonRedacted: value.reason_redacted === true ? true : undefined,
		changedBy: readAuthor(value.changed_by),
		createdAt
	};
}

function isRemovedAddress(slug: unknown, addressId: unknown): true | undefined {
	return slug === null && typeof addressId === 'string' ? true : undefined;
}

function readVersionChange(value: unknown): VersionChange | null {
	if (!isRecord(value) || typeof value.kind !== 'string') return null;
	const id = readString(value.id);
	const createdAt = readString(value.created_at);
	const article = readHistoryArticleVersion(value.article);
	const linkedArticle =
		value.linked_article === null ? null : readHistoryArticleVersion(value.linked_article);
	if (id === null || createdAt === null || article === null) return null;
	if (linkedArticle === null && (value.kind !== 'unlinked' || value.linked_article !== null)) {
		return null;
	}
	const kind = value.kind as VersionChange['kind'];
	return {
		id,
		kind,
		article,
		linkedArticle,
		changedBy: readAuthor(value.changed_by),
		createdAt
	};
}

function readHistoryKind(value: unknown): string {
	if (!isRecord(value) || value.kind === undefined || value.kind === null)
		return ADDRESS_CHANGE_KIND;
	return typeof value.kind === 'string' ? value.kind : '';
}

function isKnownHistoryEntry(value: unknown): boolean {
	const kind = readHistoryKind(value);
	if (kind === TEXT_KIND_CHANGE_KIND) return readTextKindChange(value) !== null;
	return kind === ADDRESS_CHANGE_KIND || VERSION_CHANGE_KINDS.has(kind);
}

function readTextKindChange(value: unknown): TextKindChange | null {
	if (!isRecord(value)) return null;
	const id = readString(value.id);
	const createdAt = readString(value.created_at);
	const previousTextKind = readTextKind(value.previous_text_kind);
	const textKind = readTextKind(value.text_kind);
	if (id === null || createdAt === null) return null;
	if (previousTextKind === undefined || textKind === undefined) return null;
	return {
		id,
		kind: TEXT_KIND_CHANGE_KIND,
		previousTextKind,
		textKind,
		changedBy: readAuthor(value.changed_by),
		createdAt
	};
}

function readHistoryEntry(value: unknown): LanguageHistoryEntry | null {
	const kind = readHistoryKind(value);
	if (kind === ADDRESS_CHANGE_KIND) return readAddressChange(value);
	if (kind === TEXT_KIND_CHANGE_KIND) return readTextKindChange(value);
	return readVersionChange(value);
}

function readAddressChangePage(body: unknown): AddressChangePage | null {
	if (!isRecord(body) || !Array.isArray(body.changes)) return null;
	const changes = readEntries(body.changes.filter(isKnownHistoryEntry), readHistoryEntry);
	const nextCursor = readNextCursor(body.next_cursor);
	if (changes === null || nextCursor === undefined) return null;
	return { changes, nextCursor };
}

function readArticleListEntry(value: unknown): ArticleListEntry | null {
	if (!isRecord(value)) return null;
	const id = readString(value.id);
	const slug = readSlug(value.slug);
	const title = readString(value.title);
	const createdAt = readString(value.created_at);
	const updatedAt = readString(value.updated_at);
	const revision = readRevision(value.revision);
	if (id === null || slug === null || title === null || revision === null) return null;
	if (createdAt === null || updatedAt === null) return null;
	const language = readContentLanguage(value.language);
	return {
		id,
		slug,
		language,
		title,
		createdAt,
		updatedAt,
		revision,
		preview: readListPreview(value.preview),
		textKind: readTextKind(value.text_kind),
		titleRedacted: value.title_redacted === true ? true : undefined
	};
}

const EXCERPT_ELLIPSIS = '\u2026';

function readListPreview(value: unknown): ArticleListPreview | null | undefined {
	if (value === undefined) return undefined;
	if (!isRecord(value)) return null;
	const { excerpt, excerpt_truncated: truncated } = value;
	if (excerpt !== null && typeof excerpt !== 'string') return null;
	if (typeof truncated !== 'boolean') return null;
	const text = excerpt?.trim() ?? '';
	const preview: ArticleListPreview = {
		excerpt: text !== '' && truncated ? `${text}${EXCERPT_ELLIPSIS}` : text
	};
	const image = readListImage(value.image);
	return image ? { ...preview, image } : preview;
}

function readListImage(value: unknown): ArticleListImage | undefined {
	if (!isRecord(value) || typeof value.media_id !== 'string' || !isUuid(value.media_id)) {
		return undefined;
	}
	if (typeof value.alt !== 'string') return undefined;
	const credit = readCredit(value.attribution);
	const media = createResolvedMedia(readVariants(value.media_id, value.variants), credit);
	if (!media || !credit) return undefined;
	const crop = resolveImageCrop(value.crop);
	return { media, alt: value.alt, fit: resolveImageFit(value.fit), ...(crop ? { crop } : {}) };
}

function readArticleListPage(body: unknown): ArticleListPage | null {
	if (!isRecord(body)) return null;
	const articles = readEntries(body.articles, readArticleListEntry);
	const nextCursor = readNextCursor(body.next_cursor);
	if (articles === null || nextCursor === undefined) return null;
	return { articles, nextCursor };
}

function readRandomArticle(body: unknown): ArticleLink | null {
	if (!isRecord(body) || !isRecord(body.article)) return null;
	const id = readString(body.article.id);
	const slug = readSlug(body.article.slug);
	const language = readContentLanguage(body.article.language);
	return id === null || slug === null ? null : { id, slug, language };
}
