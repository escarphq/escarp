// SPDX-License-Identifier: AGPL-3.0-only

import {
	getApiJson,
	interpretResult,
	isRecord,
	readAll,
	type ApiOutcome,
	type ApiPath
} from '#lib/api/client.ts';
import type { RegisterStatus } from './api.ts';

export interface ArticleHit {
	articleId: string;
	revisionId: string;
	elementIds: string[];
}

export interface ProfileHit {
	profileId: string;
	elementId: string;
}

export interface RenamedHit {
	articleId: string;
	revisionId: string;
	elementId: string;
}

export interface TranslationToCheck {
	articleId: string;
	sourceRevisionId: string | null;
}

export interface LeftInPlace {
	redactionId: string;
	revisionId: string;
	treatment: 'unchanged' | 'remapped';
}

export interface RegisterEntry {
	kind: 'redaction' | 'media_removal';
	id: string;
	register: RegisterStatus;
}

export interface RedactionCaseCheck {
	caseReference: string;
	articleHits: ArticleHit[];
	articleHitsTruncated: boolean;
	profileHits: ProfileHit[];
	renamedHits: RenamedHit[];
	translations: TranslationToCheck[];
	leftInPlace: LeftInPlace[];
	registerEntries: RegisterEntry[];
}

export const CASE_CHECK_TIMEOUT_MS = 180_000;

function readText(value: unknown): string | null {
	return typeof value === 'string' ? value : null;
}

function readArticleHit(value: unknown): ArticleHit | null {
	if (!isRecord(value)) return null;
	const elementIds = readAll(value.element_ids, readText);
	if (typeof value.article_id !== 'string' || typeof value.revision_id !== 'string') return null;
	return elementIds
		? { articleId: value.article_id, revisionId: value.revision_id, elementIds }
		: null;
}

function readProfileHit(value: unknown): ProfileHit | null {
	if (!isRecord(value)) return null;
	const { profile_id: profileId, element_id: elementId } = value;
	return typeof profileId === 'string' && typeof elementId === 'string'
		? { profileId, elementId }
		: null;
}

function readRenamedHit(value: unknown): RenamedHit | null {
	if (!isRecord(value)) return null;
	const { article_id: articleId, revision_id: revisionId, element_id: elementId } = value;
	return typeof articleId === 'string' &&
		typeof revisionId === 'string' &&
		typeof elementId === 'string'
		? { articleId, revisionId, elementId }
		: null;
}

function readTranslation(value: unknown): TranslationToCheck | null {
	if (!isRecord(value)) return null;
	const { article_id: articleId, source_revision_id: sourceRevisionId } = value;
	if (typeof articleId !== 'string') return null;
	if (sourceRevisionId !== null && typeof sourceRevisionId !== 'string') return null;
	return { articleId, sourceRevisionId };
}

function readLeftInPlace(value: unknown): LeftInPlace | null {
	if (!isRecord(value)) return null;
	const { redaction_id: redactionId, revision_id: revisionId, treatment } = value;
	if (typeof redactionId !== 'string' || typeof revisionId !== 'string') return null;
	return treatment === 'unchanged' || treatment === 'remapped'
		? { redactionId, revisionId, treatment }
		: null;
}

function readRegisterEntry(value: unknown): RegisterEntry | null {
	if (!isRecord(value)) return null;
	const { kind, id, register } = value;
	if ((kind !== 'redaction' && kind !== 'media_removal') || typeof id !== 'string') return null;
	return register === 'pending' || register === 'written' ? { kind, id, register } : null;
}

export function readRedactionCaseCheck(body: unknown): RedactionCaseCheck | null {
	if (!isRecord(body)) return null;
	const articleHits = readAll(body.article_hits, readArticleHit);
	const profileHits = readAll(body.profile_hits, readProfileHit);
	const renamedHits = readAll(body.renamed_hits, readRenamedHit);
	const translations = readAll(body.translations, readTranslation);
	const leftInPlace = readAll(body.left_in_place, readLeftInPlace);
	const registerEntries = readAll(body.register_entries, readRegisterEntry);
	if (typeof body.case_reference !== 'string') return null;
	if (typeof body.article_hits_truncated !== 'boolean') return null;
	if (!articleHits || !profileHits || !renamedHits) return null;
	if (!translations || !leftInPlace || !registerEntries) return null;
	return {
		caseReference: body.case_reference,
		articleHits,
		articleHitsTruncated: body.article_hits_truncated,
		profileHits,
		renamedHits,
		translations,
		leftInPlace,
		registerEntries
	};
}

export function hasWorkLeft(check: RedactionCaseCheck): boolean {
	return (
		check.articleHits.length > 0 ||
		check.articleHitsTruncated ||
		check.profileHits.length > 0 ||
		check.renamedHits.length > 0 ||
		check.translations.length > 0
	);
}

export function countPendingRegisterEntries(check: RedactionCaseCheck): number {
	return check.registerEntries.filter(({ register }) => register === 'pending').length;
}

export async function checkRedactionCase(
	caseReference: string
): Promise<ApiOutcome<RedactionCaseCheck>> {
	const path: ApiPath = `/api/v1/redactions/cases/${encodeURIComponent(caseReference)}/check`;
	return interpretResult(
		await getApiJson(path, AbortSignal.timeout(CASE_CHECK_TIMEOUT_MS)),
		readRedactionCaseCheck
	);
}
