// SPDX-License-Identifier: AGPL-3.0-only

import type { ApiFailure } from '#lib/api/client.ts';
import type { PublishedArticle } from '#lib/features/articles/api.ts';
import type { Account } from '#lib/features/auth/api.ts';
import { isSupportedSchema } from '#lib/features/documents/schema.ts';
import type { ArticleDocument } from '#lib/features/documents/types.ts';
import type {
	DraftApi,
	DraftMetadata,
	DraftResult,
	DraftTarget,
	LoadedDraft
} from '#lib/features/drafts/api.ts';
import type { DocumentLease } from './document-lease.ts';
import type { SyncPause, SyncStart } from './draft-sync.svelte.ts';
import { hasCode, hasStatus, isUnsupported, readDetail } from './failures.ts';
import {
	articleKey,
	draftKey,
	newArticleKey,
	type LocalDraft,
	type LocalDrafts,
	type PendingChanges,
	type SaveAttempt
} from './local-drafts.ts';
import { isSameDocument } from './same-document.ts';

export type StudioTarget =
	| { kind: 'article'; article: PublishedArticle }
	| { kind: 'draft'; draftId: string }
	| { kind: 'new'; id: string };

export interface StudioOpening {
	article: PublishedArticle | null;
	document: ArticleDocument;
	start: SyncStart;
}

export type OpenResult =
	| { kind: 'ready'; opening: StudioOpening }
	| { kind: 'signed-out' }
	| { kind: 'elsewhere' }
	| { kind: 'unsupported'; pending: ArticleDocument | null }
	| { kind: 'missing' }
	| { kind: 'belongs-to-article'; articleId: string }
	| { kind: 'failed'; failure: ApiFailure };

export interface OpenServices {
	api: DraftApi;
	local: LocalDrafts;
	lease: DocumentLease;
	writer: string;
	createDocument: () => ArticleDocument;
}

type Recovery =
	| { kind: 'server' }
	| { kind: 'restore'; draft: DraftMetadata | null; attempt: SaveAttempt | null }
	| { kind: 'conflict'; draft: DraftMetadata };

const ACCOUNT_CHANGED: ApiFailure = {
	kind: 'error',
	status: 409,
	code: 'account_changed',
	retryAfterSeconds: null
};

export function decideRecovery(
	pending: PendingChanges | null,
	server: LoadedDraft | null
): Recovery {
	if (!pending) return { kind: 'server' };
	if (!server) return { kind: 'restore', draft: null, attempt: pending.attempt };
	const { draft, document } = server;
	if (isSameDocument(pending.document, document) && isSameTarget(pending.target, draft)) {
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

function isSameTarget(target: DraftTarget, draft: DraftMetadata): boolean {
	return target.kind === 'article'
		? target.baseRevisionId === draft.baseRevisionId
		: target.slug === draft.slug;
}

function documentKey(target: StudioTarget): string {
	switch (target.kind) {
		case 'article':
			return articleKey(target.article.id);
		case 'draft':
			return draftKey(target.draftId);
		case 'new':
			return newArticleKey(target.id);
	}
}

function readDraftTarget(draft: DraftMetadata): DraftTarget {
	return draft.articleId !== null && draft.baseRevisionId !== null
		? { kind: 'article', articleId: draft.articleId, baseRevisionId: draft.baseRevisionId }
		: { kind: 'new', slug: draft.slug };
}

function initialTarget(target: StudioTarget): DraftTarget {
	return target.kind === 'article'
		? {
				kind: 'article',
				articleId: target.article.id,
				baseRevisionId: target.article.revision.id
			}
		: { kind: 'new', slug: null };
}

async function loadServerDraft(
	api: DraftApi,
	target: StudioTarget,
	pending: PendingChanges | null
): Promise<DraftResult<LoadedDraft> | null> {
	if (target.kind === 'draft') return api.load(target.draftId);
	if (target.kind === 'article') {
		const listed = await api.list(target.article.id);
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

async function openForAccount(
	target: StudioTarget,
	services: OpenServices,
	account: Account,
	key: string
): Promise<OpenResult> {
	const { api } = services;
	const { record, stored } = await claimLocalDraft(services, account, key);
	const pending = record?.pending ?? null;
	const loaded = await loadServerDraft(api, target, pending);

	const confirmed = await api.loadCredentials();
	if (confirmed.kind === 'failed') return { kind: 'failed', failure: confirmed.failure };
	if (confirmed.kind !== 'signed-in' || confirmed.credentials.account.id !== account.id) {
		return { kind: 'failed', failure: ACCOUNT_CHANGED };
	}

	const article = target.kind === 'article' ? target.article : null;
	const base = { account, key, stored, diagnostics: [], pause: null } as const;
	const openPending = (
		changes: PendingChanges,
		draft: DraftMetadata | null,
		attempt: SaveAttempt | null,
		pause: SyncPause | null
	): OpenResult => ({
		kind: 'ready',
		opening: {
			article,
			document: changes.document,
			start: {
				...base,
				target: changes.target,
				draft,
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
		return { kind: 'missing' };
	}

	const server = loaded?.value ?? null;
	if (server && !isSupportedSchema(server.document)) {
		return { kind: 'unsupported', pending: pending?.document ?? null };
	}
	if (server && target.kind === 'draft' && server.draft.articleId !== null) {
		return { kind: 'belongs-to-article', articleId: server.draft.articleId };
	}
	const recovery = decideRecovery(pending, server);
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
			document: server?.document ?? article?.document ?? services.createDocument(),
			start: {
				...base,
				target: server ? readDraftTarget(server.draft) : initialTarget(target),
				draft: server?.draft ?? null,
				diagnostics: server?.diagnostics ?? [],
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
	if (target.kind === 'article' && !isSupportedSchema(target.article.document)) {
		return { kind: 'unsupported', pending: null };
	}
	const lookup = await services.api.loadCredentials();
	if (lookup.kind === 'failed') return { kind: 'failed', failure: lookup.failure };
	const key = documentKey(target);
	if (lookup.kind === 'signed-out') {
		if (target.kind === 'draft') return { kind: 'signed-out' };
		const article = target.kind === 'article' ? target.article : null;
		return {
			kind: 'ready',
			opening: {
				article,
				document: article?.document ?? services.createDocument(),
				start: {
					account: null,
					key,
					target: initialTarget(target),
					draft: null,
					diagnostics: [],
					unsaved: false,
					attempt: null,
					pause: { kind: 'signed-out' },
					stored: true
				}
			}
		};
	}
	const { account } = lookup.credentials;
	const leaseName = `${account.id}:${key}`;
	if (takeOver) await services.lease.takeOver(leaseName);
	else if (!(await services.lease.acquire(leaseName))) return { kind: 'elsewhere' };
	return openForAccount(target, services, account, key);
}
