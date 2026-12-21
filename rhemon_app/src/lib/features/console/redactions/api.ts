// SPDX-License-Identifier: AGPL-3.0-only

import {
	getApiJson,
	interpretResult,
	isRecord,
	readAll,
	sendApiJson,
	type ApiFailure,
	type ApiOutcome
} from '#lib/api/client.ts';
import { CSRF_TOKEN_HEADER, loadCsrfToken } from '#lib/features/auth/api.ts';

export type RegisterStatus = 'pending' | 'written';
export type SubjectType = 'article' | 'profile';

export interface OpenCopies {
	articles: string[];
	profiles: string[];
}

export interface DraftEffect {
	drafts: number;
	unparseable: number;
}

export interface RevisionPreview {
	id: string;
	createdAt: string;
	treatment: 'redacted' | 'remapped' | 'unchanged' | null;
	hasSummary: boolean;
	redactsSummary: boolean;
	elements: ElementDigest[];
}

export interface ElementDigest {
	id: string;
	digest: string;
}

export interface RenamedElement {
	revisionId: string;
	elementId: string;
}

export interface TranslationToReview {
	articleId: string;
	sourceRevisionId: string | null;
	sourceRevisionSelected: boolean;
}

export interface ArticleDryRun {
	kind: 'article';
	digest: string;
	revisions: RevisionPreview[];
	headKeepsTarget: boolean;
	drafts: DraftEffect;
	mediaIds: string[];
	impliedSources: string[];
	renamedElements: RenamedElement[];
	openCopies: OpenCopies;
	sameSlugAddresses: string[];
	translationsToReview: TranslationToReview[];
}

export interface ProfileDocumentPreview {
	revisionId: string;
	visibility: 'public' | 'private';
	redacted: boolean;
}

export interface ProfileDryRun {
	kind: 'profile';
	digest: string;
	document: ProfileDocumentPreview | null;
	biography: boolean;
	displayName: boolean;
	withdrawDocument: boolean;
	drafts: DraftEffect;
	mediaIds: string[];
	impliedSources: string[];
	openCopies: OpenCopies;
}

export type RedactionDryRun = ArticleDryRun | ProfileDryRun;

export interface RedactionCounts {
	redactedRevisions: number;
	remappedRevisions: number;
	drafts: number;
	addresses: number;
	addressChangeReasons: number;
}

export interface ArticleRedactionResult {
	kind: 'article';
	id: string;
	affected: RedactionCounts;
	mediaIds: string[];
	removedMediaIds: string[];
	register: RegisterStatus;
	openCopies: OpenCopies;
}

export interface ProfileRedactionResult {
	kind: 'profile';
	id: string;
	affected: {
		documentRedacted: boolean;
		documentWithdrawn: boolean;
		biographyReset: boolean;
		displayNameReset: boolean;
		drafts: number;
	};
	mediaIds: string[];
	register: RegisterStatus;
	openCopies: OpenCopies;
}

export type RedactionResult = ArticleRedactionResult | ProfileRedactionResult;

export interface StoredRedaction {
	id: string;
	actorId: string | null;
	category: string;
	caseReference: string;
	subject: { type: SubjectType; id: string };
	targets: Readonly<Record<string, unknown>>;
	affected: RedactionCounts;
	replayOf: string | null;
	createdAt: string;
	register: RegisterStatus;
}

export interface StoredRedactionPage {
	redactions: StoredRedaction[];
	nextBefore: string | null;
}

export type SendOutcome =
	{ ok: true; body: unknown } | { ok: false; failure: ApiFailure; sent: boolean };

const REDACTIONS_PATH = '/api/v1/redactions';
const PAGE_SIZE = 50;
const SESSION_TIMEOUT_MS = 30_000;
const REDACTION_TIMEOUT_MS = 180_000;
const DIGEST_PATTERN = /^[0-9a-f]{64}$/;

function readText(value: unknown): string | null {
	return typeof value === 'string' ? value : null;
}

function readOptionalText(value: unknown): string | null | undefined {
	return value === null || typeof value === 'string' ? value : undefined;
}

function readCount(value: unknown): number | null {
	return typeof value === 'number' && Number.isInteger(value) && value >= 0 ? value : null;
}

function readFlag(value: unknown): boolean | null {
	return typeof value === 'boolean' ? value : null;
}

function readRegister(value: unknown): RegisterStatus | null {
	return value === 'pending' || value === 'written' ? value : null;
}

function readOpenCopies(value: unknown): OpenCopies | null {
	if (!isRecord(value)) return null;
	const articles = readAll(value.articles, readText);
	const profiles = readAll(value.profiles, readText);
	return articles && profiles ? { articles, profiles } : null;
}

function readDrafts(value: unknown): DraftEffect | null {
	if (!isRecord(value)) return null;
	const drafts = readCount(value.drafts);
	const unparseable = readCount(value.unparseable_drafts);
	return drafts === null || unparseable === null ? null : { drafts, unparseable };
}

function readElementDigest(value: unknown): ElementDigest | null {
	if (!isRecord(value)) return null;
	const { id, digest } = value;
	return typeof id === 'string' && typeof digest === 'string' ? { id, digest } : null;
}

function readTreatment(value: unknown): RevisionPreview['treatment'] | undefined {
	if (value === null) return null;
	return value === 'redacted' || value === 'remapped' || value === 'unchanged' ? value : undefined;
}

function readRevisionPreview(value: unknown): RevisionPreview | null {
	if (!isRecord(value)) return null;
	const { id, created_at: createdAt } = value;
	const treatment = readTreatment(value.treatment);
	const hasSummary = readFlag(value.has_summary);
	const redactsSummary = readFlag(value.redacts_summary);
	const elements = readAll(value.elements, readElementDigest);
	if (typeof id !== 'string' || typeof createdAt !== 'string' || treatment === undefined) {
		return null;
	}
	if (hasSummary === null || redactsSummary === null || elements === null) return null;
	return { id, createdAt, treatment, hasSummary, redactsSummary, elements };
}

function readRenamedElement(value: unknown): RenamedElement | null {
	if (!isRecord(value)) return null;
	const { revision_id: revisionId, element_id: elementId } = value;
	return typeof revisionId === 'string' && typeof elementId === 'string'
		? { revisionId, elementId }
		: null;
}

function readTranslation(value: unknown): TranslationToReview | null {
	if (!isRecord(value)) return null;
	const articleId = readText(value.article_id);
	const sourceRevisionId = readOptionalText(value.source_revision_id);
	const sourceRevisionSelected = readFlag(value.source_revision_selected);
	if (articleId === null || sourceRevisionId === undefined || sourceRevisionSelected === null) {
		return null;
	}
	return { articleId, sourceRevisionId, sourceRevisionSelected };
}

function readDigest(value: unknown): string | null {
	return typeof value === 'string' && DIGEST_PATTERN.test(value) ? value : null;
}

export function readArticleDryRun(body: unknown): ArticleDryRun | null {
	if (!isRecord(body)) return null;
	const digest = readDigest(body.dry_run_digest);
	const revisions = readAll(body.revisions, readRevisionPreview);
	const headKeepsTarget = readFlag(body.head_not_selected_but_holds_target);
	const drafts = readDrafts(body.drafts);
	const mediaIds = readAll(body.media_ids, readText);
	const impliedSources = readAll(body.implied_sources, readText);
	const renamedElements = readAll(body.renamed_elements, readRenamedElement);
	const openCopies = readOpenCopies(body.open_copies);
	const sameSlugAddresses = readAll(body.same_slug_addresses, readText);
	const translationsToReview = readAll(body.translations_to_review, readTranslation);
	if (digest === null || revisions === null || headKeepsTarget === null || drafts === null) {
		return null;
	}
	if (mediaIds === null || impliedSources === null || renamedElements === null) return null;
	if (openCopies === null || sameSlugAddresses === null || translationsToReview === null) {
		return null;
	}
	return {
		kind: 'article',
		digest,
		revisions,
		headKeepsTarget,
		drafts,
		mediaIds,
		impliedSources,
		renamedElements,
		openCopies,
		sameSlugAddresses,
		translationsToReview
	};
}

function readProfileDocumentPreview(value: unknown): ProfileDocumentPreview | null | undefined {
	if (value === null) return null;
	if (!isRecord(value) || typeof value.revision_id !== 'string') return undefined;
	const { visibility, treatment } = value;
	if (visibility !== 'public' && visibility !== 'private') return undefined;
	if (treatment !== null && treatment !== 'redacted') return undefined;
	return { revisionId: value.revision_id, visibility, redacted: treatment === 'redacted' };
}

export function readProfileDryRun(body: unknown): ProfileDryRun | null {
	if (!isRecord(body)) return null;
	const digest = readDigest(body.dry_run_digest);
	const document = readProfileDocumentPreview(body.document);
	const biography = readFlag(body.biography);
	const displayName = readFlag(body.display_name);
	const withdrawDocument = readFlag(body.withdraw_document);
	const drafts = readDrafts(body.drafts);
	const mediaIds = readAll(body.media_ids, readText);
	const impliedSources = readAll(body.implied_sources, readText);
	const openCopies = readOpenCopies(body.open_copies);
	if (digest === null || document === undefined || biography === null || displayName === null) {
		return null;
	}
	if (withdrawDocument === null || drafts === null || mediaIds === null) return null;
	if (impliedSources === null || openCopies === null) return null;
	return {
		kind: 'profile',
		digest,
		document,
		biography,
		displayName,
		withdrawDocument,
		drafts,
		mediaIds,
		impliedSources,
		openCopies
	};
}

function readCounts(value: unknown): RedactionCounts | null {
	if (!isRecord(value)) return null;
	const redactedRevisions = readCount(value.redacted_revisions);
	const remappedRevisions = readCount(value.remapped_revisions);
	const drafts = readCount(value.drafts);
	const addresses = readCount(value.addresses);
	const addressChangeReasons = readCount(value.address_change_reasons);
	if (redactedRevisions === null || remappedRevisions === null || drafts === null) return null;
	if (addresses === null || addressChangeReasons === null) return null;
	return { redactedRevisions, remappedRevisions, drafts, addresses, addressChangeReasons };
}

export function readArticleResult(body: unknown): ArticleRedactionResult | null {
	if (!isRecord(body) || typeof body.id !== 'string') return null;
	const affected = readCounts(body.affected);
	const mediaIds = readAll(body.media_ids, readText);
	const removedMediaIds = readAll(body.removed_media_ids, readText);
	const register = readRegister(body.register);
	const openCopies = readOpenCopies(body.open_copies);
	if (affected === null || mediaIds === null || removedMediaIds === null) return null;
	if (register === null || openCopies === null) return null;
	return {
		kind: 'article',
		id: body.id,
		affected,
		mediaIds,
		removedMediaIds,
		register,
		openCopies
	};
}

function readProfileAffected(value: unknown): ProfileRedactionResult['affected'] | null {
	if (!isRecord(value)) return null;
	const documentRedacted = readFlag(value.document_redacted);
	const documentWithdrawn = readFlag(value.document_withdrawn);
	const biographyReset = readFlag(value.biography_reset);
	const displayNameReset = readFlag(value.display_name_reset);
	const drafts = readCount(value.drafts);
	if (documentRedacted === null || documentWithdrawn === null || biographyReset === null) {
		return null;
	}
	if (displayNameReset === null || drafts === null) return null;
	return { documentRedacted, documentWithdrawn, biographyReset, displayNameReset, drafts };
}

export function readProfileResult(body: unknown): ProfileRedactionResult | null {
	if (!isRecord(body) || typeof body.id !== 'string') return null;
	const affected = readProfileAffected(body.affected);
	const mediaIds = readAll(body.media_ids, readText);
	const register = readRegister(body.register);
	const openCopies = readOpenCopies(body.open_copies);
	if (affected === null || mediaIds === null || register === null || openCopies === null) {
		return null;
	}
	return { kind: 'profile', id: body.id, affected, mediaIds, register, openCopies };
}

function readSubject(value: unknown): StoredRedaction['subject'] | null {
	if (!isRecord(value) || typeof value.id !== 'string') return null;
	const { type, id } = value;
	return type === 'article' || type === 'profile' ? { type, id } : null;
}

function readStoredRedaction(value: unknown): StoredRedaction | null {
	if (!isRecord(value)) return null;
	const { id, category, case_reference: caseReference, created_at: createdAt, targets } = value;
	const actorId = readOptionalText(value.actor_id);
	const replayOf = readOptionalText(value.replay_of);
	const subject = readSubject(value.subject);
	const affected = readCounts(value.affected);
	const register = readRegister(value.register);
	if (typeof id !== 'string' || typeof category !== 'string' || typeof createdAt !== 'string') {
		return null;
	}
	if (typeof caseReference !== 'string' || !isRecord(targets)) return null;
	if (actorId === undefined || replayOf === undefined) return null;
	if (subject === null || affected === null || register === null) return null;
	return {
		id,
		actorId,
		category,
		caseReference,
		subject,
		targets,
		affected,
		replayOf,
		createdAt,
		register
	};
}

export function readStoredRedactionPage(body: unknown): StoredRedactionPage | null {
	if (!isRecord(body)) return null;
	const redactions = readAll(body.redactions, readStoredRedaction);
	const nextBefore = readOptionalText(body.next_before);
	return redactions === null || nextBefore === undefined ? null : { redactions, nextBefore };
}

export async function loadStoredRedactions(
	before: string | null,
	caseReference: string | null
): Promise<ApiOutcome<StoredRedactionPage>> {
	const query = new URLSearchParams({ limit: String(PAGE_SIZE) });
	if (caseReference !== null) query.set('case_reference', caseReference);
	if (before !== null) query.set('before', before);
	return interpretResult(
		await getApiJson(`${REDACTIONS_PATH}?${query.toString()}`),
		readStoredRedactionPage
	);
}

export async function sendRedaction(payload: Record<string, unknown>): Promise<SendOutcome> {
	const token = await loadCsrfToken(AbortSignal.timeout(SESSION_TIMEOUT_MS));
	if (!token.ok) return { ok: false, failure: token.failure, sent: false };
	const result = await sendApiJson(
		'POST',
		REDACTIONS_PATH,
		payload,
		{ [CSRF_TOKEN_HEADER]: token.token },
		AbortSignal.timeout(REDACTION_TIMEOUT_MS)
	);
	return result.ok ? result : { ...result, sent: true };
}
