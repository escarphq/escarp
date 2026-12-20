// SPDX-License-Identifier: AGPL-3.0-only

import { resolve } from '$app/paths';
import type { ApiFailure } from '#lib/api/client.ts';
import type { DraftApi, DraftMetadata, TranslationSource } from '#lib/features/drafts/api.ts';
import {
	articleKey,
	draftKey,
	PROFILE_KEY,
	readNewArticleKey,
	type LocalDraft,
	type LocalDrafts
} from './local-drafts.ts';

export type DraftLocation =
	| { kind: 'article'; articleId: string }
	| { kind: 'draft'; draftId: string }
	| { kind: 'new'; id: string }
	| { kind: 'profile' };

export interface DraftTranslation {
	source: TranslationSource;
	language: string;
}

export type DraftListing =
	| { kind: 'signed-out' }
	| { kind: 'failed'; failure: ApiFailure }
	| { kind: 'ready'; entries: readonly DraftEntry[] };

export interface DraftEntry {
	key: string;
	title: string;
	location: DraftLocation;
	updatedAt: string;
	unsaved: boolean;
	translation?: DraftTranslation;
}

function describeTranslation(
	source: TranslationSource | null | undefined,
	language: string
): Pick<DraftEntry, 'translation'> {
	return source ? { translation: { source, language } } : {};
}

function describeServerDraft(draft: DraftMetadata): DraftEntry {
	const { id, kind, articleId, title, updatedAt } = draft;
	const shared = {
		title,
		updatedAt,
		unsaved: false,
		...describeTranslation(draft.translationSource, draft.language)
	};
	if (kind === 'profile') return { ...shared, key: PROFILE_KEY, location: { kind } };
	return articleId === null
		? { ...shared, key: draftKey(id), location: { kind: 'draft', draftId: id } }
		: { ...shared, key: articleKey(articleId), location: { kind: 'article', articleId } };
}

function describeLocalDraft(local: LocalDraft): DraftEntry[] {
	const { key, pending } = local;
	if (!pending) return [];
	const { target, draft, title } = pending;
	const newId = readNewArticleKey(key);
	const shared = { key, title, updatedAt: new Date(local.updatedAt).toISOString(), unsaved: true };
	if (target.kind === 'article') {
		return [{ ...shared, location: { kind: 'article', articleId: target.articleId } }];
	}
	if (target.kind === 'profile') return [{ ...shared, location: { kind: 'profile' } }];
	const article = { ...shared, ...describeTranslation(target.translationSource, target.language) };
	if (newId !== undefined) return [{ ...article, location: { kind: 'new', id: newId } }];
	return draft ? [{ ...article, location: { kind: 'draft', draftId: draft.id } }] : [];
}

export function mergeDraftEntries(
	server: readonly DraftMetadata[],
	local: readonly LocalDraft[]
): DraftEntry[] {
	const unsavedTitles = new Map(
		local.flatMap(({ key, pending }) => (pending ? [[key, pending.title] as const] : []))
	);
	const entries = server.map((draft) => {
		const entry = describeServerDraft(draft);
		const unsavedTitle = unsavedTitles.get(entry.key);
		return unsavedTitle === undefined ? entry : { ...entry, title: unsavedTitle, unsaved: true };
	});
	const listed = new Set(entries.map((entry) => entry.key));
	const onlyLocal = local.flatMap(describeLocalDraft).filter((entry) => !listed.has(entry.key));
	return [...entries, ...onlyLocal].sort((a, b) => b.updatedAt.localeCompare(a.updatedAt));
}

export function resolveDraftPath(location: DraftLocation): string {
	switch (location.kind) {
		case 'article':
			return resolve('/studio/[article]', { article: location.articleId });
		case 'draft':
			return resolve('/studio/drafts/[draft]', { draft: location.draftId });
		case 'new':
			return `${resolve('/studio/drafts/new')}?id=${location.id}`;
		case 'profile':
			return resolve('/studio/drafts/profile');
	}
}

async function listLocalDrafts(local: LocalDrafts, accountId: string): Promise<LocalDraft[]> {
	try {
		return await local.listPending(accountId);
	} catch (error) {
		console.warn('Changes stored in this browser could not be listed.', error);
		return [];
	}
}

export async function loadOwnDrafts(api: DraftApi, local: LocalDrafts): Promise<DraftListing> {
	const lookup = await api.loadCredentials();
	if (lookup.kind !== 'signed-in') return lookup;
	const drafts = await api.list();
	if (!drafts.ok) return { kind: 'failed', failure: drafts.failure };
	const pending = await listLocalDrafts(local, lookup.credentials.account.id);
	return { kind: 'ready', entries: mergeDraftEntries(drafts.value, pending) };
}
