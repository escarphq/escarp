// SPDX-License-Identifier: AGPL-3.0-only

import type { RedactionCategory } from './categories.ts';

export const MAX_TARGETS = 100;
export const MAX_REVISIONS = 10_000;
export const MAX_CASE_REFERENCE_LENGTH = 100;

const CASE_REFERENCE_PATTERN = /^[A-Za-z0-9._-]{1,100}$/;

export type ElementTargets = 'all' | readonly string[];
export type RevisionTargets = 'all' | readonly string[];

export interface ArticleTargets {
	revisions: RevisionTargets;
	elements: ElementTargets | null;
	summaries: readonly string[];
	addresses: readonly string[];
	addressChangeReasons: readonly string[];
	media: readonly string[];
}

export interface ProfileTargets {
	biography: boolean;
	displayName: boolean;
	elements: ElementTargets | null;
	withdrawDocument: boolean;
}

export interface ArticleRedactionRequest {
	kind: 'article';
	articleId: string;
	category: RedactionCategory;
	caseReference: string;
	targets: ArticleTargets;
}

export interface ProfileRedactionRequest {
	kind: 'profile';
	username: string;
	category: RedactionCategory;
	caseReference: string;
	targets: ProfileTargets;
}

export type RedactionRequest = ArticleRedactionRequest | ProfileRedactionRequest;

type Payload = Record<string, unknown>;

export function isCaseReference(value: string): boolean {
	return CASE_REFERENCE_PATTERN.test(value);
}

export function hasArticleTargets(targets: ArticleTargets): boolean {
	return (
		targets.elements !== null ||
		[targets.summaries, targets.addresses, targets.addressChangeReasons, targets.media].some(
			(ids) => ids.length > 0
		)
	);
}

export function hasProfileTargets(targets: ProfileTargets): boolean {
	return (
		targets.elements !== null ||
		targets.biography ||
		targets.displayName ||
		targets.withdrawDocument
	);
}

export function exceedsArticleLimits(targets: ArticleTargets): boolean {
	return (
		(Array.isArray(targets.elements) && targets.elements.length > MAX_TARGETS) ||
		(Array.isArray(targets.revisions) && targets.revisions.length > MAX_REVISIONS) ||
		targets.summaries.length > MAX_REVISIONS ||
		[targets.addresses, targets.addressChangeReasons, targets.media].some(
			(ids) => ids.length > MAX_TARGETS
		)
	);
}

export function isRevisionSelected(
	targets: ArticleTargets,
	revisionId: string,
	headRevisionId: string
): boolean {
	if (targets.elements === null) return false;
	return targets.revisions === 'all'
		? revisionId !== headRevisionId
		: targets.revisions.includes(revisionId);
}

function buildArticleTargets(targets: ArticleTargets): Payload {
	const payload: Payload = {};
	if (targets.elements !== null) {
		payload.revisions = targets.revisions;
		payload.elements = targets.elements;
	}
	if (targets.summaries.length > 0) payload.summaries = targets.summaries;
	if (targets.addresses.length > 0) payload.addresses = targets.addresses;
	if (targets.addressChangeReasons.length > 0) {
		payload.address_change_reasons = targets.addressChangeReasons;
	}
	if (targets.media.length > 0) payload.media = targets.media;
	return payload;
}

function buildProfileTargets(targets: ProfileTargets): Payload {
	const payload: Payload = {};
	if (targets.biography) payload.biography = true;
	if (targets.displayName) payload.display_name = true;
	if (targets.elements !== null) payload.elements = targets.elements;
	if (targets.withdrawDocument) payload.withdraw_document = true;
	return payload;
}

function buildCommonPayload(request: RedactionRequest, id: string): Payload {
	return {
		id,
		category: request.category,
		case_reference: request.caseReference,
		subject:
			request.kind === 'article'
				? { type: 'article', id: request.articleId }
				: { type: 'profile', username: request.username },
		targets:
			request.kind === 'article'
				? buildArticleTargets(request.targets)
				: buildProfileTargets(request.targets)
	};
}

export function buildDryRunPayload(request: RedactionRequest, id: string): Payload {
	return { ...buildCommonPayload(request, id), dry_run: true };
}

export function buildExecutionPayload(
	request: RedactionRequest,
	id: string,
	dryRunDigest: string
): Payload {
	return {
		...buildCommonPayload(request, id),
		dry_run: false,
		confirm_irreversible: true,
		dry_run_digest: dryRunDigest
	};
}
