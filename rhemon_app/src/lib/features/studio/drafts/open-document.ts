// SPDX-License-Identifier: AGPL-3.0-only

import type { ApiFailure } from '#lib/api/client.ts';
import type { PublishedArticle } from '#lib/features/articles/api.ts';
import type { Account } from '#lib/features/auth/api.ts';
import { DEFAULT_TEXT_KIND } from '#lib/features/articles/text-kind.ts';
import { isSupportedSchema } from '#lib/features/documents/schema.ts';
import type { ArticleDocument } from '#lib/features/documents/types.ts';
import { UNDETERMINED_LANGUAGE } from '#lib/features/documents/content-languages.ts';
import {
	readDraftTarget,
	type DraftApi,
	type DraftMetadata,
	type DraftResult,
	type DraftTarget,
	type LoadedDraft
} from '#lib/features/drafts/api.ts';
import type {
	OwnProfileDocument,
	OwnProfileDocumentApi,
	OwnProfileDocumentLoad
} from '#lib/features/profiles/own-document.ts';
import { isSameBinding } from './draft-binding.ts';
import type { DocumentLease } from './document-lease.ts';
import type { SyncPause, SyncStart } from './draft-sync.svelte.ts';
import { ACCOUNT_CHANGED, hasCode, hasStatus, isUnsupported, readDetail } from './failures.ts';
import {
	articleKey,
	draftKey,
	newArticleKey,
	PROFILE_KEY,
	type LocalDraft,
	type LocalDrafts,
	type PendingChanges,
	type SaveAttempt
} from './local-drafts.ts';
import type { DocumentType } from './new-document.ts';
import { isSameDocument } from './same-document.ts';

export interface NewTranslation {
	original: PublishedArticle;
	language: string;
}

export type StudioTarget =
	| { kind: 'article'; article: PublishedArticle }
	| { kind: 'draft'; draftId: string }
	| { kind: 'new'; id: string; translation?: NewTranslation }
	| { kind: 'profile' };

export interface StudioOpening {
	article: PublishedArticle | null;
	profile: OwnProfileDocument | null;
	document: ArticleDocument;
	start: SyncStart;
}

export type OpenResult =
	| { kind: 'ready'; opening: StudioOpening }
	| { kind: 'signed-out' }
	| { kind: 'elsewhere' }
	| { kind: 'moved'; draftId: string }
	| { kind: 'unsupported'; pending: ArticleDocument | null }
	| { kind: 'missing' }
	| { kind: 'belongs-to-article'; articleId: string }
	| { kind: 'belongs-to-profile' }
	| { kind: 'failed'; failure: ApiFailure };

export interface OpenServices {
	api: DraftApi;
	profileDocuments: OwnProfileDocumentApi;
	local: LocalDrafts;
	lease: DocumentLease;
	writer: string;
	createDocument: (type: DocumentType) => ArticleDocument;
}

type Recovery =
	| { kind: 'server' }
	| { kind: 'restore'; draft: DraftMetadata | null; attempt: SaveAttempt | null }
	| { kind: 'conflict'; draft: DraftMetadata };

export function decideRecovery(
	pending: PendingChanges | null,
	server: LoadedDraft | null
): Recovery {
	if (!pending) return { kind: 'server' };
	if (!server) return { kind: 'restore', draft: null, attempt: pending.attempt };
	const { draft, document } = server;
	if (isSameDocument(pending.document, document) && isSameBinding(pending.target, draft)) {
		return { kind: 'server' };
	}
	if (pending.draft?.id === draft.id && pending.draft.version === draft.version) {
		return { kind: 'restore', draft, attempt: pending.attempt };
	}
	const { attempt } = pending;
	const expected = attempt?.draft ?? null;
	const followsAttempt =
		attempt !== null &&
		(expected === null || expected.id === draft.id) &&
		draft.version === (expected?.version ?? 0) + 1 &&
		attempt.documents.some((attempted) => isSameDocument(attempted, document));
	return followsAttempt ? { kind: 'restore', draft, attempt: null } : { kind: 'conflict', draft };
}

function readPendingChanges(record: LocalDraft | null): PendingChanges | null {
	const stored = record?.pending ?? null;
	if (!stored) return null;
	const pending = { ...stored, redactionGeneration: stored.redactionGeneration ?? 0 };
	if (pending.target.kind !== 'new') return pending;
	const { target } = pending;
	return {
		...pending,
		target: {
			...target,
			language: target.language ?? UNDETERMINED_LANGUAGE,
			textKind: target.textKind ?? DEFAULT_TEXT_KIND
		}
	};
}

function documentKey(target: StudioTarget): string {
	switch (target.kind) {
		case 'article':
			return articleKey(target.article.id);
		case 'draft':
			return draftKey(target.draftId);
		case 'new':
			return newArticleKey(target.id);
		case 'profile':
			return PROFILE_KEY;
	}
}

function describeNewArticle(translation?: NewTranslation): DraftTarget {
	if (!translation) {
		return {
			kind: 'new',
			slug: null,
			language: UNDETERMINED_LANGUAGE,
			textKind: DEFAULT_TEXT_KIND
		};
	}
	const { original, language } = translation;
	return {
		kind: 'new',
		slug: null,
		language,
		textKind: original.textKind ?? DEFAULT_TEXT_KIND,
		translationSource: { articleId: original.id, revisionId: original.revision.id }
	};
}

function findPublishedGeneration(target: StudioTarget, profile: OwnProfileDocument | null): number {
	if (target.kind === 'article') return target.article.redactionGeneration ?? 0;
	if (target.kind === 'new') return target.translation?.original.redactionGeneration ?? 0;
	return profile?.redactionGeneration ?? 0;
}

function findPublishedDocument(target: StudioTarget): ArticleDocument | undefined {
	if (target.kind === 'article') return target.article.document;
	return target.kind === 'new' ? target.translation?.original.document : undefined;
}

function initialTarget(target: StudioTarget, profile: OwnProfileDocument | null): DraftTarget {
	switch (target.kind) {
		case 'article':
			return {
				kind: 'article',
				articleId: target.article.id,
				baseRevisionId: target.article.revision.id
			};
		case 'profile':
			return {
				kind: 'profile',
				baseRevisionId: profile?.revisionId ?? null,
				language: profile?.language ?? UNDETERMINED_LANGUAGE
			};
		case 'new':
			return describeNewArticle(target.translation);
		case 'draft':
			return describeNewArticle();
	}
}

async function loadProfileDocument(
	services: OpenServices,
	target: StudioTarget
): Promise<DraftResult<OwnProfileDocumentLoad>> {
	return target.kind === 'profile'
		? services.profileDocuments.load()
		: { ok: true, value: { document: null, licenceConsent: null } };
}

async function loadServerDraft(
	api: DraftApi,
	target: StudioTarget,
	pending: PendingChanges | null
): Promise<DraftResult<LoadedDraft> | null> {
	if (target.kind === 'draft') return api.load(target.draftId);
	if (target.kind === 'article' || target.kind === 'profile') {
		const listed = await api.list(
			target.kind === 'article' ? { articleId: target.article.id } : { kind: 'profile' }
		);
		if (!listed.ok) return listed;
		const [existing] = listed.value;
		if (existing) return api.load(existing.id);
	}
	return pending?.draft ? api.load(pending.draft.id) : null;
}

function describeLostDraft(failure: ApiFailure): SyncPause | undefined {
	if (hasStatus(failure, 404)) return { kind: 'missing' };
	if (!hasCode(failure, 'draft_published')) return undefined;
	return {
		kind: 'published',
		articleId: readDetail(failure, 'article_id'),
		revisionId: readDetail(failure, 'revision_id')
	};
}

async function claimLocalDraft(
	services: OpenServices,
	account: Account,
	key: string
): Promise<{ record: LocalDraft | null; stored: boolean }> {
	try {
		return { record: await services.local.claim(account.id, key, services.writer), stored: true };
	} catch (error) {
		console.warn('Changes cannot be stored in this browser.', error);
		return { record: null, stored: false };
	}
}

async function recordMove(
	services: OpenServices,
	account: Account,
	key: string,
	draftId: string
): Promise<void> {
	const { local, writer } = services;
	const moved = { accountId: account.id, key, writer, updatedAt: Date.now(), pending: null };
	try {
		await local.write({ ...moved, movedTo: draftId });
	} catch (error) {
		console.warn('Changes cannot be stored in this browser.', error);
	}
}

async function openForAccount(
	target: StudioTarget,
	services: OpenServices,
	account: Account,
	key: string,
	takeOver: boolean
): Promise<OpenResult> {
	const { api } = services;
	const { record, stored } = await claimLocalDraft(services, account, key);
	if (target.kind === 'new' && record?.movedTo !== undefined && record.pending === null) {
		return { kind: 'moved', draftId: record.movedTo };
	}
	const pending = readPendingChanges(record);
	const [loaded, published] = await Promise.all([
		loadServerDraft(api, target, pending),
		loadProfileDocument(services, target)
	]);

	const confirmed = await api.loadCredentials();
	if (confirmed.kind === 'failed') return { kind: 'failed', failure: confirmed.failure };
	if (confirmed.kind !== 'signed-in' || confirmed.credentials.account.id !== account.id) {
		return { kind: 'failed', failure: ACCOUNT_CHANGED };
	}

	if (!published.ok) return { kind: 'failed', failure: published.failure };

	const article = target.kind === 'article' ? target.article : null;
	const { document: profile, licenceConsent: profileConsent } = published.value;
	const base = {
		account,
		key,
		stored,
		takeOver,
		diagnostics: [],
		licenceConsent: profileConsent,
		pause: null
	} as const;
	const openPending = (
		changes: PendingChanges,
		draft: DraftMetadata | null,
		attempt: SaveAttempt | null,
		pause: SyncPause | null
	): OpenResult => ({
		kind: 'ready',
		opening: {
			article,
			profile,
			document: changes.document,
			start: {
				...base,
				target: changes.target,
				draft,
				redactionGeneration: changes.redactionGeneration,
				unsaved: true,
				attempt,
				pause
			}
		}
	});

	if (pending && !isSupportedSchema(pending.document)) {
		return { kind: 'unsupported', pending: pending.document };
	}
	if (loaded && !loaded.ok) {
		const { failure } = loaded;
		if (isUnsupported(failure)) {
			return { kind: 'unsupported', pending: pending?.document ?? null };
		}
		const lost = describeLostDraft(failure);
		if (!lost) return { kind: 'failed', failure };
		if (pending) return openPending(pending, null, null, lost);
		if (lost.kind === 'published' && lost.articleId !== undefined) {
			return { kind: 'belongs-to-article', articleId: lost.articleId };
		}
		if (lost.kind === 'published' && target.kind === 'draft') {
			return { kind: 'belongs-to-profile' };
		}
		return { kind: 'missing' };
	}

	const server = loaded?.value ?? null;
	if (server && !isSupportedSchema(server.document)) {
		return { kind: 'unsupported', pending: pending?.document ?? null };
	}
	if (server && target.kind === 'draft' && server.draft.articleId !== null) {
		return { kind: 'belongs-to-article', articleId: server.draft.articleId };
	}
	if (target.kind === 'draft' && server?.draft.kind === 'profile') {
		return { kind: 'belongs-to-profile' };
	}
	if (!server && !pending && profile && !isSupportedSchema(profile.document)) {
		return { kind: 'unsupported', pending: null };
	}
	const recovery = decideRecovery(pending, server);
	if (target.kind === 'new' && server && recovery.kind === 'server') {
		await recordMove(services, account, key, server.draft.id);
		return { kind: 'moved', draftId: server.draft.id };
	}
	if (pending && recovery.kind === 'restore') {
		return openPending(pending, recovery.draft, recovery.attempt, null);
	}
	if (pending && recovery.kind === 'conflict') {
		return openPending(pending, null, null, { kind: 'conflict', draft: recovery.draft });
	}
	return {
		kind: 'ready',
		opening: {
			article,
			profile,
			document:
				server?.document ??
				findPublishedDocument(target) ??
				profile?.document ??
				services.createDocument(target.kind === 'profile' ? 'profile' : 'article'),
			start: {
				...base,
				target: server ? readDraftTarget(server.draft) : initialTarget(target, profile),
				draft: server?.draft ?? null,
				redactionGeneration: server
					? server.redactionGeneration
					: findPublishedGeneration(target, profile),
				diagnostics: server?.diagnostics ?? [],
				licenceConsent: server?.licenceConsent ?? profileConsent,
				unsaved: false,
				attempt: null
			}
		}
	};
}

export async function openDocument(
	target: StudioTarget,
	services: OpenServices,
	takeOver: boolean
): Promise<OpenResult> {
	const published = findPublishedDocument(target);
	if (published && !isSupportedSchema(published)) return { kind: 'unsupported', pending: null };
	const lookup = await services.api.loadCredentials();
	if (lookup.kind === 'failed') return { kind: 'failed', failure: lookup.failure };
	const key = documentKey(target);
	if (lookup.kind === 'signed-out') return { kind: 'signed-out' };
	const { account } = lookup.credentials;
	const leaseName = `${account.id}:${key}`;
	if (takeOver) await services.lease.takeOver(leaseName);
	else if (!(await services.lease.acquire(leaseName))) return { kind: 'elsewhere' };
	return openForAccount(target, services, account, key, takeOver);
}
